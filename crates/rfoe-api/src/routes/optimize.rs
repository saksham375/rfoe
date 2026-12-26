/// POST /v1/optimize/route — the core optimization endpoint.
///
/// Looks up the vessel profile, prices each H3 cell with live (or synthetic)
/// weather, and runs A* to return the lowest-fuel route.

use axum::{
    extract::State,
    http::StatusCode,
    Json,
};
use crate::models::{OptimizeRouteRequest, OptimizeRouteResponse, Waypoint};
use crate::state::AppState;
use crate::store::postgres;
use crate::store::redis::RedisWeatherSource;
use rfoe_engine::astar::Router;
use rfoe_engine::cost::CostModel;
use rfoe_engine::grid::{cell_to_lat_lng, lat_lng_to_cell};
use rfoe_engine::weather::{SyntheticWeather, WeatherSource};
use uuid::Uuid;

/// 1 liter of diesel ≈ 2.68 kg CO2.
const CO2_PER_LITER: f64 = 2.68;

#[utoipa::path(
    post,
    path = "/v1/optimize/route",
    request_body = OptimizeRouteRequest,
    responses(
        (status = 200, description = "Optimized route", body = OptimizeRouteResponse),
        (status = 404, description = "Vessel not found"),
        (status = 500, description = "Routing failed"),
    )
)]
pub async fn optimize_route(
    State(state): State<AppState>,
    Json(req): Json<OptimizeRouteRequest>,
) -> Result<Json<OptimizeRouteResponse>, StatusCode> {
    let vessel_uuid = Uuid::parse_str(&req.vessel_id)
        .map_err(|_| StatusCode::BAD_REQUEST)?;
    let vessel = postgres::get_vessel(&state.db, vessel_uuid)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .ok_or(StatusCode::NOT_FOUND)?;

    let origin = lat_lng_to_cell(req.origin.lat, req.origin.lon)
        .ok_or(StatusCode::INTERNAL_SERVER_ERROR)?;
    let destination = lat_lng_to_cell(req.destination.lat, req.destination.lon)
        .ok_or(StatusCode::INTERNAL_SERVER_ERROR)?;

    let cost_model = CostModel::new(
        vessel.base_burn_rate,
        req.current_load.unwrap_or(vessel.current_load),
        vessel.max_deadweight,
    );
    let weather = RedisWeatherSource {
        client: state.redis.clone(),
        fallback: SyntheticWeather,
    };
    // Clone both for the Router (which owns them); keep originals so we can
    // re-price cells along the returned path for true per-segment intensity.
    let cost_model_router = cost_model.clone();
    let weather_router = weather.clone();
    let router = Router::new(cost_model_router, weather_router);

    let start = std::time::Instant::now();
    let result = router
        .calculate(origin, destination)
        .ok_or(StatusCode::INTERNAL_SERVER_ERROR)?;
    let elapsed = start.elapsed();

    // True per-segment intensity from actual cell cost (fuel + weather resistance).
    // Re-price every cell along the path using the cost model + weather source,
    // then normalize to [0,1] so the frontend heatmap encodes real cost, not position.
    let mut cell_costs: Vec<f64> = Vec::with_capacity(result.path.len());
    for cell in &result.path {
        let obs = weather.weather_at(*cell);
        let cell_cost = cost_model.price_cell(*cell, &obs);
        cell_costs.push(cell_cost.cost);
    }
    let max_cost: f64 = cell_costs.iter().cloned().fold(0.0, f64::max);
    let intensity_of = |cost: f64| -> f64 {
        if max_cost <= 0.0 {
            0.0
        } else {
            (cost / max_cost).clamp(0.0, 1.0)
        }
    };

    let waypoints: Vec<Waypoint> = result
        .path
        .iter()
        .zip(cell_costs.iter())
        .map(|(cell, &cost)| {
            let (lat, lon) = cell_to_lat_lng(*cell).unwrap_or((0.0, 0.0));
            Waypoint {
                lat,
                lon,
                intensity: intensity_of(cost),
            }
        })
        .collect();

    let response = OptimizeRouteResponse {
        route_id: Uuid::new_v4().to_string(),
        total_fuel_estimate: result.total_fuel_liters,
        total_co2_estimate: result.total_fuel_liters * CO2_PER_LITER,
        waypoints,
        execution_time_ms: elapsed.as_millis(),
    };

    Ok(Json(response))
}
