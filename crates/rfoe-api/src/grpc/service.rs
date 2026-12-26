//! gRPC service implementation for RFOE.
//!
//! Exposes the same route/vessel/health capabilities as the Axum REST API
//! over a low-latency binary protocol (tonic). The service delegates to the
//! existing Postgres store, Redis weather source, and rfoe-engine A* router,
//! so REST and gRPC are always consistent.
//!
//! Proto-generated types live at the crate root (via `include!` in lib.rs);
//! API model types live in `crate::models`. Conversion functions bridge the
//! two at the service boundary.

use crate::models::{GeoPoint as ModelGeoPoint, OptimizeRouteRequest as ModelOptimizeRequest, Vessel as ModelVessel};
use crate::state::AppState;
use crate::store::postgres;
use crate::store::redis::RedisWeatherSource;
use rfoe_engine::astar::Router;
use rfoe_engine::cost::CostModel;
use rfoe_engine::grid::{cell_to_lat_lng, lat_lng_to_cell};
use rfoe_engine::weather::{SyntheticWeather, WeatherSource};
use tonic::{Request, Response, Status};
use tracing::instrument;
use uuid::Uuid;

use crate::{
    route_optimization_server::RouteOptimization,
    CreateVesselRequest, GeoPoint, GetVesselRequest, HealthRequest,
    HealthResponse, ListVesselsRequest, ListVesselsResponse, OptimizeRouteRequest,
    OptimizeRouteResponse, Vessel, Waypoint,
};

/// 1 liter of diesel ≈ 2.68 kg CO2.
const CO2_PER_LITER: f64 = 2.68;

/// gRPC service backed by the same AppState as the REST API.
#[derive(Clone)]
pub struct RouteService {
    state: AppState,
}

impl RouteService {
    pub fn new(state: AppState) -> Self {
        Self { state }
    }
}

// ---------------------------------------------------------------------------
// Conversion helpers: proto <-> API models
// ---------------------------------------------------------------------------

fn model_geo_to_proto(p: &ModelGeoPoint) -> GeoPoint {
    GeoPoint { lat: p.lat, lon: p.lon }
}

fn proto_geo_to_model(p: &Option<GeoPoint>) -> ModelGeoPoint {
    let p = p.as_ref().expect("GeoPoint is required");
    ModelGeoPoint { lat: p.lat, lon: p.lon }
}

fn model_vessel_to_proto(v: &ModelVessel) -> Vessel {
    Vessel {
        vessel_id: v.vessel_id.clone(),
        vessel_type: v.vessel_type.clone(),
        base_burn_rate: v.base_burn_rate,
        max_deadweight: v.max_deadweight,
        current_load: v.current_load,
    }
}

fn model_waypoint_to_proto(w: &crate::models::Waypoint) -> Waypoint {
    Waypoint { lat: w.lat, lon: w.lon, intensity: w.intensity }
}

fn model_optimize_response_to_proto(r: &crate::models::OptimizeRouteResponse) -> OptimizeRouteResponse {
    OptimizeRouteResponse {
        route_id: r.route_id.clone(),
        total_fuel_estimate: r.total_fuel_estimate,
        total_co2_estimate: r.total_co2_estimate,
        waypoints: r.waypoints.iter().map(model_waypoint_to_proto).collect(),
        execution_time_ms: r.execution_time_ms as u64,
    }
}

fn model_health_to_proto(h: &crate::models::Health) -> HealthResponse {
    HealthResponse { status: h.status.clone(), service: h.service.clone() }
}

/// Convert a proto GeoPoint to an H3 cell index.
fn geo_point_to_cell(pt: &Option<GeoPoint>) -> Result<h3o::CellIndex, Status> {
    let pt = pt.ok_or_else(|| Status::invalid_argument("missing GeoPoint"))?;
    lat_lng_to_cell(pt.lat, pt.lon).ok_or_else(|| {
        Status::invalid_argument(format!("invalid coordinates: {}, {}", pt.lat, pt.lon))
    })
}

/// Run the core optimization logic and return an API model response.
#[instrument(name = "rfoe.optimize_model", skip_all, fields(vessel_id, route_ms))]
async fn optimize_model(
    db: &sqlx::PgPool,
    redis: &redis::Client,
    vessel_id: &str,
    origin: &ModelGeoPoint,
    destination: &ModelGeoPoint,
    current_load: Option<f64>,
    _target_speed: f64,
) -> Result<crate::models::OptimizeRouteResponse, Status> {
    let vessel_uuid = Uuid::parse_str(vessel_id)
        .map_err(|_| Status::invalid_argument("invalid vessel_id UUID"))?;

    let vessel = postgres::get_vessel(db, vessel_uuid)
        .await
        .map_err(|_| Status::internal("database error"))?
        .ok_or_else(|| Status::not_found("vessel not found"))?;

    let origin_cell = lat_lng_to_cell(origin.lat, origin.lon)
        .ok_or_else(|| Status::invalid_argument("invalid origin coordinates"))?;
    let dest_cell = lat_lng_to_cell(destination.lat, destination.lon)
        .ok_or_else(|| Status::invalid_argument("invalid destination coordinates"))?;

    let cost_model = CostModel::new(
        vessel.base_burn_rate,
        current_load.unwrap_or(vessel.current_load),
        vessel.max_deadweight,
    );
    let weather = RedisWeatherSource {
        client: redis.clone(),
        fallback: SyntheticWeather,
    };
    let cost_model_router = cost_model.clone();
    let weather_router = weather.clone();
    let router = Router::new(cost_model_router, weather_router);

    let start = std::time::Instant::now();
    let result = router
        .calculate(origin_cell, dest_cell)
        .ok_or_else(|| Status::internal("routing failed"))?;
    let elapsed = start.elapsed();

    // True per-segment intensity from actual cell cost.
    let mut cell_costs: Vec<f64> = Vec::with_capacity(result.path.len());
    for cell in &result.path {
        let obs = weather.weather_at(*cell);
        let cell_cost = cost_model.price_cell(*cell, &obs);
        cell_costs.push(cell_cost.cost);
    }
    let max_cost: f64 = cell_costs.iter().cloned().fold(0.0, f64::max);
    let normalize = |cost: f64| -> f64 {
        if max_cost <= 0.0 {
            0.0
        } else {
            (cost / max_cost).clamp(0.0, 1.0)
        }
    };

    let waypoints: Vec<crate::models::Waypoint> = result
        .path
        .iter()
        .zip(cell_costs.iter())
        .map(|(cell, &cost)| {
            let (lat, lon) = cell_to_lat_lng(*cell).unwrap_or((0.0, 0.0));
            crate::models::Waypoint {
                lat,
                lon,
                intensity: normalize(cost),
            }
        })
        .collect();

    Ok(crate::models::OptimizeRouteResponse {
        route_id: Uuid::new_v4().to_string(),
        total_fuel_estimate: result.total_fuel_liters,
        total_co2_estimate: result.total_fuel_liters * CO2_PER_LITER,
        waypoints,
        execution_time_ms: elapsed.as_millis(),
    })
}

#[tonic::async_trait]
impl RouteOptimization for RouteService {
    #[instrument(name = "rfoe.optimize_route", skip_all, fields(vessel_id))]
    async fn optimize_route(
        &self,
        request: Request<OptimizeRouteRequest>,
    ) -> Result<Response<OptimizeRouteResponse>, Status> {
        let req = request.into_inner();

        let model_req = ModelOptimizeRequest {
            vessel_id: req.vessel_id,
            origin: proto_geo_to_model(&req.origin),
            destination: proto_geo_to_model(&req.destination),
            target_speed: req.target_speed,
            current_load: Some(req.current_load),
        };

        let response = optimize_model(
            &self.state.db,
            &self.state.redis,
            &model_req.vessel_id,
            &model_req.origin,
            &model_req.destination,
            model_req.current_load,
            model_req.target_speed,
        )
        .await?;

        Ok(Response::new(model_optimize_response_to_proto(&response)))
    }

    #[instrument(name = "rfoe.get_vessel", skip_all)]
    async fn get_vessel(
        &self,
        request: Request<GetVesselRequest>,
    ) -> Result<Response<Vessel>, Status> {
        let req = request.into_inner();
        let vessel_uuid = Uuid::parse_str(&req.vessel_id)
            .map_err(|_| Status::invalid_argument("invalid vessel_id UUID"))?;

        let vessel = postgres::get_vessel(&self.state.db, vessel_uuid)
            .await
            .map_err(|_| Status::internal("database error"))?
            .ok_or_else(|| Status::not_found("vessel not found"))?;

        Ok(Response::new(model_vessel_to_proto(&vessel)))
    }

    #[instrument(name = "rfoe.list_vessels", skip_all)]
    async fn list_vessels(
        &self,
        _request: Request<ListVesselsRequest>,
    ) -> Result<Response<ListVesselsResponse>, Status> {
        let vessels = postgres::list_vessels(&self.state.db)
            .await
            .map_err(|_| Status::internal("database error"))?;

        let proto_vessels: Vec<Vessel> = vessels.iter().map(model_vessel_to_proto).collect();
        Ok(Response::new(ListVesselsResponse { vessels: proto_vessels }))
    }

    #[instrument(name = "rfoe.create_vessel", skip_all)]
    async fn create_vessel(
        &self,
        request: Request<CreateVesselRequest>,
    ) -> Result<Response<Vessel>, Status> {
        let req = request.into_inner();

        let vessel = postgres::create_vessel(
            &self.state.db,
            &req.vessel_type,
            req.base_burn_rate,
            req.max_deadweight,
            req.current_load,
        )
        .await
        .map_err(|_| Status::internal("database error"))?;

        Ok(Response::new(model_vessel_to_proto(&vessel)))
    }

    #[instrument(name = "rfoe.health", skip_all)]
    async fn health(
        &self,
        _request: Request<HealthRequest>,
    ) -> Result<Response<HealthResponse>, Status> {
        let h = crate::models::Health {
            status: "ok".into(),
            service: "rfoe".into(),
        };
        Ok(Response::new(model_health_to_proto(&h)))
    }
}
