/// Entry point for the RFOE API service.
///
/// Reads DATABASE_URL and REDIS_URL from the environment (or .env), connects
/// to Postgres + Redis, ensures the schema, initializes OpenTelemetry
/// tracing, and serves both the Axum REST API (port 8080) and the tonic
/// gRPC API (port 50051) concurrently.

use anyhow::Result;
use opentelemetry_otlp::SpanExporter;
use opentelemetry_otlp::WithExportConfig;
use opentelemetry_sdk::trace::SdkTracerProvider;
use rfoe_api::{app::app, grpc::service::RouteService, state::AppState, weather_ingest::WeatherService};
use sqlx::PgPool;
use std::net::SocketAddr;
use std::time::Duration;
use tokio::net::TcpListener;
use tracing::info;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

const GRPC_PORT: u16 = 50051;

/// HTTP port — Render sets PORT automatically; falls back to 8080 locally.
fn http_port() -> u16 {
    std::env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(8080)
}

/// Initialize OpenTelemetry tracing with an OTLP/gRPC exporter.
///
/// Traces are exported via OTLP/gRPC to `OTEL_EXPORTER_OTLP_ENDPOINT`
/// (default `http://localhost:4317`), e.g. an OpenTelemetry Collector or
/// Jaeger. Falls back to stdout logging if the collector is unreachable —
/// the service never blocks on observability, matching the weather
/// fallback philosophy.
///
/// Returns the `SdkTracerProvider` so callers can create tracers for manual
/// span instrumentation in route handlers.
fn init_tracing() -> Option<SdkTracerProvider> {
    let env_filter = tracing_subscriber::EnvFilter::from_default_env();

    match SpanExporter::builder()
        .with_tonic()
        .with_endpoint("http://localhost:4317")
        .with_timeout(Duration::from_secs(5))
        .build()
    {
        Ok(exporter) => {
            info!("OpenTelemetry OTLP tracing enabled");
            let provider = SdkTracerProvider::builder()
                .with_batch_exporter(exporter)
                .build();
            tracing_subscriber::registry()
                .with(env_filter)
                .with(tracing_subscriber::fmt::layer())
                .init();
            Some(provider)
        }
        Err(e) => {
            info!("OpenTelemetry OTLP unavailable ({e}); running with stdout logging only");
            tracing_subscriber::registry()
                .with(env_filter)
                .with(tracing_subscriber::fmt::layer())
                .init();
            None
        }
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    let _provider = init_tracing();

    dotenvy::dotenv().ok();

    let database_url = std::env::var("DATABASE_URL").unwrap_or_else(|_| "postgres://rfoe:rfoe@localhost:5432/rfoe".into());
    let redis_url = std::env::var("REDIS_URL").unwrap_or_else(|_| "redis://localhost:6379".into());

    info!("Connecting to Postgres at {}", database_url);
    let db = PgPool::connect(&database_url).await?;
    info!("Connected to Postgres");

    info!("Connecting to Redis at {}", redis_url);
    let redis_client = redis::Client::open(redis_url)?;
    info!("Connected to Redis");

    // Ensure schema exists.
    rfoe_api::store::postgres::ensure_schema(&db).await?;
    info!("Schema ensured");

    // Seed default vessels for the Golden Path demo (no-op if already seeded).
    rfoe_api::store::postgres::seed_default_vessels(&db).await?;
    info!("Default vessels seeded");

    let weather_service = WeatherService::new(redis_client.clone());
    let state = AppState::new(db, redis_client, weather_service);

    // ---- gRPC server (optional; disabled on single-port platforms like Render free tier) ----
    let enable_grpc = std::env::var("ENABLE_GRPC")
        .ok()
        .and_then(|v| v.parse::<bool>().ok())
        .unwrap_or(false);

    // ---- Axum REST server ----
    let http_port = http_port();
    let http_state = state.clone();
    let http_addr: SocketAddr = format!("0.0.0.0:{http_port}").parse()?;
    let listener = TcpListener::bind(http_addr).await?;
    info!("RFOE REST listening on http://0.0.0.0:{http_port}");
    info!("Swagger UI at http://0.0.0.0:{http_port}/swagger-ui");
    info!("OpenAPI at http://0.0.0.0:{http_port}/api-docs/openapi.json");

    let http_future = async move {
        axum::serve(listener, app(http_state))
            .await
            .map_err(|e| anyhow::anyhow!("HTTP server error: {e}"))
    };

    // Run both servers concurrently when gRPC is enabled, otherwise just HTTP.
    if enable_grpc {
        let grpc_state = state.clone();
        let grpc_addr: SocketAddr = format!("0.0.0.0:{GRPC_PORT}").parse()?;
        let grpc_service = RouteService::new(grpc_state);
        let grpc_future = async move {
            tonic::transport::Server::builder()
                .add_service(
                    rfoe_api::route_optimization_server::RouteOptimizationServer::new(grpc_service)
                )
                .serve(grpc_addr)
                .await
                .map_err(|e| anyhow::anyhow!("gRPC server error: {e}"))
        };
        info!("RFOE gRPC listening on http://0.0.0.0:{GRPC_PORT}");
        
        tokio::select! {
            res = grpc_future => res?,
            res = http_future => res?,
        }
    } else {
        info!("gRPC disabled (ENABLE_GRPC not set)");
        http_future.await.map_err(|e| anyhow::anyhow!("HTTP server error: {e}"))?;
    }

    Ok(())
}
