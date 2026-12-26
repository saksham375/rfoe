/// API request/response models for the Route & Fuel Optimization Engine (RFOE).
///
/// All JSON shapes match the PRD exactly so the contract is stable for the
/// frontend (Phase 2) and for any external caller.
///
/// IDs are `String` in the API contract (a UUID serialises to its string form),
/// which keeps OpenAPI schema generation simple without external-type impls.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// A maritime vessel.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema, sqlx::FromRow)]
pub struct Vessel {
    pub vessel_id: String,
    pub vessel_type: String,
    pub base_burn_rate: f64,
    pub max_deadweight: f64,
    pub current_load: f64,
}

/// Payload for creating a vessel (server assigns the id).
#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateVessel {
    pub vessel_type: String,
    pub base_burn_rate: f64,
    pub max_deadweight: f64,
    pub current_load: f64,
}

/// A geographic point.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct GeoPoint {
    pub lat: f64,
    pub lon: f64,
}

/// POST /v1/optimize/route request (matches the PRD).
#[derive(Debug, Deserialize, ToSchema)]
pub struct OptimizeRouteRequest {
    pub vessel_id: String,
    pub origin: GeoPoint,
    pub destination: GeoPoint,
    /// Optional load override (tonnes). When set, overrides the vessel's
    /// stored `current_load` for this calculation — this is what lets the
    /// frontend load slider genuinely re-optimize the route.
    #[serde(default)]
    #[schema(minimum = 0.0)]
    pub current_load: Option<f64>,
    #[schema(minimum = 5.0, maximum = 25.0)]
    pub target_speed: f64,
}

/// One waypoint in the returned route.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct Waypoint {
    pub lat: f64,
    pub lon: f64,
    /// Relative fuel-consumption intensity for this segment (0.0 .. 1.0).
    pub intensity: f64,
}

/// POST /v1/optimize/route response (matches the PRD).
#[derive(Debug, Serialize, ToSchema)]
pub struct OptimizeRouteResponse {
    pub route_id: String,
    pub total_fuel_estimate: f64,
    pub total_co2_estimate: f64,
    pub waypoints: Vec<Waypoint>,
    pub execution_time_ms: u128,
}

/// GET /healthz response.
#[derive(Debug, Serialize, ToSchema)]
pub struct Health {
    pub status: String,
    pub service: String,
}
