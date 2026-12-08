pub mod db;
pub mod ingest;
pub mod read_model;

use sqlx::SqlitePool;

use crate::settings::Settings;

/// Shared application state injected into Laravel Rust handlers & middleware.
#[derive(Clone)]
pub struct AppState {
    pub pool: SqlitePool,
    pub settings: Settings,
}
