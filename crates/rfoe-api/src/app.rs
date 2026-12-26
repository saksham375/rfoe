/// Builds the Axum application: routes + OpenAPI documentation.
///
/// OpenAPI JSON is served at `/api-docs/openapi.json` and a Swagger UI page
/// (loaded from CDN) is served at `/swagger-ui`. This avoids pinning the
/// `utoipa-swagger-ui` crate to a compatible `utoipa` version.

use axum::{
    response::Html,
    routing::{get, post},
    Router, Json,
};
use crate::models::{
    CreateVessel, GeoPoint, Health, OptimizeRouteRequest, OptimizeRouteResponse, Vessel, Waypoint,
};
use crate::routes::{health, optimize, vessels};
use crate::state::AppState;
use tower_http::cors::CorsLayer;
use utoipa::OpenApi;

#[derive(OpenApi)]
#[openapi(
    paths(
        health::health,
        vessels::list_vessels,
        vessels::create_vessel,
        vessels::get_vessel,
        optimize::optimize_route
    ),
    components(schemas(
        Health,
        Vessel,
        CreateVessel,
        GeoPoint,
        OptimizeRouteRequest,
        OptimizeRouteResponse,
        Waypoint
    )),
    tags(
        (name = "health", description = "Service health"),
        (name = "vessels", description = "Vessel registry"),
        (name = "optimize", description = "Route & fuel optimization")
    )
)]
pub struct ApiDoc;

/// Serve the generated OpenAPI document as JSON.
async fn openapi_spec() -> Json<utoipa::openapi::OpenApi> {
    Json(ApiDoc::openapi())
}

/// Swagger UI HTML page that consumes `/api-docs/openapi.json`.
async fn swagger_ui() -> Html<&'static str> {
    Html(
        r##"<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8"/>
  <meta name="viewport" content="width=device-width, initial-scale=1"/>
  <title>RFOE - Route &amp; Fuel Optimization Engine</title>
  <link rel="stylesheet" href="https://unpkg.com/swagger-ui-dist@5/swagger-ui.css"/>
</head>
<body>
  <div id="swagger-ui"></div>
  <script src="https://unpkg.com/swagger-ui-dist@5/swagger-ui-bundle.js"></script>
  <script>
    window.onload = () => {
      window.ui = SwaggerUIBundle({
        url: "/api-docs/openapi.json",
        dom_id: "#swagger-ui",
        presets: [SwaggerUIBundle.presets.apis],
        layout: "StandaloneLayout"
      });
    };
  </script>
</body>
</html>"##,
    )
}

pub fn app(state: AppState) -> Router {
    Router::new()
        // OpenAPI documentation
        .route("/api-docs/openapi.json", get(openapi_spec))
        .route("/swagger-ui", get(swagger_ui))
        // API routes
        .route("/healthz", get(health::health))
        .route("/v1/vessels", get(vessels::list_vessels).post(vessels::create_vessel))
        .route("/v1/vessels/{vessel_id}", get(vessels::get_vessel))
        .route("/v1/optimize/route", post(optimize::optimize_route))
        .with_state(state)
        .layer(CorsLayer::permissive())
}
