// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use axum::{
    extract::Extension,
    routing::{get, post},
    Router,
};
use deadpool_postgres::Pool;

pub fn process_designer_router(pool: Pool) -> Router {
    Router::new()
        .route(
            "/process/application/list/summary",
            get(super::application_list_summary),
        )
        .route(
            "/process/designer/route/{id}",
            get(super::designer_get_route),
        )
        .route(
            "/process/designer/application/list",
            get(super::application_list),
        )
        .route(
            "/process/designer/application/{id}",
            get(super::application_get),
        )
        .route(
            "/process/designer/application/create",
            post(super::application_create),
        )
        .route(
            "/process/designer/application/update",
            post(super::application_update),
        )
        .route(
            "/process/designer/application/remove",
            post(super::application_remove),
        )
        .layer(Extension(pool))
}
