/// Vessel persistence on PostgreSQL.
///
/// The PRD keeps vessel profiles in Postgres so the optimizer can look up
/// base burn rate, deadweight and current load for any `vessel_id`.
///
/// `VesselRow` is the sqlx-mapped row (id is `uuid::Uuid`). `models::Vessel`
/// is the API-facing contract (id is `String`).

use crate::models::Vessel;
use sqlx::FromRow;
use sqlx::PgPool;
use uuid::Uuid;

#[derive(Debug, FromRow)]
pub struct VesselRow {
    pub vessel_id: Uuid,
    pub vessel_type: String,
    pub base_burn_rate: f64,
    pub max_deadweight: f64,
    pub current_load: f64,
}

impl VesselRow {
    pub fn into_api(self) -> Vessel {
        Vessel {
            vessel_id: self.vessel_id.to_string(),
            vessel_type: self.vessel_type,
            base_burn_rate: self.base_burn_rate,
            max_deadweight: self.max_deadweight,
            current_load: self.current_load,
        }
    }
}

pub async fn create_vessel(
    pool: &PgPool,
    vessel_type: &str,
    base_burn_rate: f64,
    max_deadweight: f64,
    current_load: f64,
) -> Result<Vessel, sqlx::Error> {
    let vessel_id = Uuid::new_v4();
    let row = sqlx::query_as::<_, VesselRow>(
        r#"
        INSERT INTO vessels (vessel_id, vessel_type, base_burn_rate, max_deadweight, current_load)
        VALUES ($1, $2, $3, $4, $5)
        RETURNING vessel_id, vessel_type, base_burn_rate, max_deadweight, current_load
        "#,
    )
    .bind(vessel_id)
    .bind(vessel_type)
    .bind(base_burn_rate)
    .bind(max_deadweight)
    .bind(current_load)
    .fetch_one(pool)
    .await?;
    Ok(row.into_api())
}

pub async fn get_vessel(
    pool: &PgPool,
    vessel_id: Uuid,
) -> Result<Option<Vessel>, sqlx::Error> {
    let row = sqlx::query_as::<_, VesselRow>(
        r#"
        SELECT vessel_id, vessel_type, base_burn_rate, max_deadweight, current_load
        FROM vessels WHERE vessel_id = $1
        "#,
    )
    .bind(vessel_id)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(|r| r.into_api()))
}

pub async fn list_vessels(pool: &PgPool) -> Result<Vec<Vessel>, sqlx::Error> {
    let rows = sqlx::query_as::<_, VesselRow>(
        r#"
        SELECT vessel_id, vessel_type, base_burn_rate, max_deadweight, current_load
        FROM vessels ORDER BY vessel_id
        "#,
    )
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(|r| r.into_api()).collect())
}

pub async fn ensure_schema(pool: &PgPool) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS vessels (
            vessel_id UUID PRIMARY KEY,
            vessel_type TEXT NOT NULL,
            base_burn_rate DOUBLE PRECISION NOT NULL,
            max_deadweight DOUBLE PRECISION NOT NULL,
            current_load DOUBLE PRECISION NOT NULL,
            created_at TIMESTAMPTZ NOT NULL DEFAULT now()
        )
        "#,
    )
    .execute(pool)
    .await?;
    Ok(())
}

/// Seed a small fleet of default vessels when the table is empty.
///
/// Powers the "Golden Path" demo: a fresh clone shows the Oslo → NYC route
/// with a real vessel already selected, so a recruiter sees results without
/// typing any coordinates or creating a vessel first.
pub async fn seed_default_vessels(pool: &PgPool) -> Result<(), sqlx::Error> {
    let count: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM vessels")
        .fetch_one(pool)
        .await?;
    if count.0 > 0 {
        return Ok(());
    }

    let defaults = [
        ("container_ship", 45.0, 180000.0, 90000.0),
        ("bulk_carrier", 38.0, 210000.0, 50000.0),
        ("tanker", 52.0, 150000.0, 120000.0),
        ("ro_ro", 41.0, 95000.0, 35000.0),
    ];

    for (vessel_type, base_burn_rate, max_deadweight, current_load) in defaults {
        create_vessel(pool, vessel_type, base_burn_rate, max_deadweight, current_load).await?;
    }

    Ok(())
}
