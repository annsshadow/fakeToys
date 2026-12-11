// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use axum::Router;
use deadpool_postgres::Pool;

pub fn hotpic_router(_pool: Pool) -> Router {
    Router::new()
}
