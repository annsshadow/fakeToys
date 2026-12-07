// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use axum::{
    routing::{get, post},
    Router,
};
use deadpool_postgres::Pool;

pub fn attendance_router(pool: Pool) -> Router {
    Router::new()
        .route("/attendance/admin/list/all", get(crate::list_admins))
        .route(
            "/attendance/employee/config/list/all",
            get(crate::list_employee_configs),
        )
        .route(
            "/attendance/statistical/cycle/list/all",
            get(crate::list_statistical_cycles),
        )
        .route(
            "/attendance/record/list",
            get(crate::list_check_in_records),
        )
        .route("/attendance/rule/list", get(crate::list_schedule_rules))
        .route(
            "/attendance/appeal/list",
            get(crate::list_appeal_records),
        )
        .route("/attendance/appeal/submit", post(crate::submit_appeal))
        .route("/attendance/appeal/audit", post(crate::audit_appeal))
        .route(
            "/attendance/appeal/archive/{id}",
            post(crate::archive_appeal),
        )
        .layer(axum::Extension(pool))
}
