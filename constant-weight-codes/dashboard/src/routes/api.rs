use laravel::prelude::*;

use crate::http::handlers::api;

/// Read-only JSON API, mounted under `/api`.
pub fn routes(route: &mut Router) {
    route.get("/runs", api::runs);
    route.get("/host", api::host);
    route.get("/runs/{run_id}/snapshot", api::snapshot);
    route.get("/runs/{run_id}/diff", api::diff);
    route.get("/runs/{run_id}/spectrum", api::spectrum);
    route.get("/runs/{run_id}/events", api::events);
}
