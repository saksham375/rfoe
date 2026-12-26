use axum::{extract::State, Json};
use crate::models::Health;
use crate::state::AppState;

/// GET /healthz — liveness/readiness probe.
#[utoipa::path(
    get,
    path = "/healthz",
    responses(
        (status = 200, description = "Service is healthy", body = Health)
    )
)]
pub async fn health(State(_state): State<AppState>) -> Json<Health> {
    Json(Health {
        status: "ok".into(),
        service: "rfoe".into(),
    })
}
