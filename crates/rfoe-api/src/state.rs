/// Shared application state wired into every Axum handler.

use axum::extract::FromRef;
use redis::Client as RedisClient;
use sqlx::PgPool;
use std::sync::Arc;

#[derive(Clone, FromRef)]
pub struct AppState {
    pub db: PgPool,
    pub redis: RedisClient,
    pub engine: Arc<crate::weather_ingest::WeatherService>,
}

impl AppState {
    pub fn new(db: PgPool, redis: RedisClient, engine: crate::weather_ingest::WeatherService) -> Self {
        Self {
            db,
            redis,
            engine: Arc::new(engine),
        }
    }
}
