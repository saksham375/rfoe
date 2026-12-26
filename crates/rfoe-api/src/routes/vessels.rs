use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use crate::models::{CreateVessel, Vessel};
use crate::state::AppState;
use crate::store::postgres;
use uuid::Uuid;

/// GET /v1/vessels — list all known vessels.
#[utoipa::path(
    get,
    path = "/v1/vessels",
    responses(
        (status = 200, description = "List of vessels"),
    )
)]
pub async fn list_vessels(State(state): State<AppState>) -> Result<Json<Vec<Vessel>>, StatusCode> {
    let vessels = postgres::list_vessels(&state.db)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(vessels))
}

/// POST /v1/vessels — register a vessel profile.
#[utoipa::path(
    post,
    path = "/v1/vessels",
    request_body = CreateVessel,
    responses(
        (status = 201, description = "Vessel created", body = Vessel),
        (status = 400, description = "Invalid input"),
    )
)]
pub async fn create_vessel(
    State(state): State<AppState>,
    Json(input): Json<CreateVessel>,
) -> Result<(StatusCode, Json<Vessel>), StatusCode> {
    let vessel = postgres::create_vessel(
        &state.db,
        &input.vessel_type,
        input.base_burn_rate,
        input.max_deadweight,
        input.current_load,
    )
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok((StatusCode::CREATED, Json(vessel)))
}

/// GET /v1/vessels/{vessel_id} — get a single vessel.
#[utoipa::path(
    get,
    path = "/v1/vessels/{vessel_id}",
    params(
        ("vessel_id" = String, Path, description = "Vessel UUID")
    ),
    responses(
        (status = 200, description = "Vessel found", body = Vessel),
        (status = 404, description = "Vessel not found"),
    )
)]
pub async fn get_vessel(
    State(state): State<AppState>,
    Path(vessel_id): Path<Uuid>,
) -> Result<Json<Vessel>, StatusCode> {
    match postgres::get_vessel(&state.db, vessel_id).await {
        Ok(Some(v)) => Ok(Json(v)),
        Ok(None) => Err(StatusCode::NOT_FOUND),
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}
