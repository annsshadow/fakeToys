// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use axum::{
    extract::Extension,
    routing::{get, post},
    Router,
};
use deadpool_postgres::Pool;

use crate::{consume_list, custom_create, mark_read, unread_count, update_single};

pub fn router(pool: Pool) -> Router {
    Router::new()
        .route(
            "/message/consume/list/{consume}/count/{count}",
            get(consume_list),
        )
        .route("/message/consume/{id}/type/{type}", post(update_single))
        .route("/message/custom/create", post(custom_create))
        .route("/message/mark_read/{id}", post(mark_read))
        .route("/message/unread/count/{consume}", get(unread_count))
        .layer(Extension(pool))
}
