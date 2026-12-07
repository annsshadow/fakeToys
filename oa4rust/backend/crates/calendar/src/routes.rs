// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use axum::{
    extract::Extension,
    routing::{get, post},
    Router,
};
use deadpool_postgres::Pool;

use crate::{
    calendar_create, calendar_get, calendar_list_my, calendar_list_public, calendar_remove,
    calendar_update, event_create, event_list, event_remove, event_update,
};

pub fn calendar_router(pool: Pool) -> Router {
    Router::new()
        .route(
            "/calendar/calendar/list/public",
            get(calendar_list_public),
        )
        .route("/calendar/calendar/list/my", get(calendar_list_my))
        .route("/calendar/calendar/{id}", get(calendar_get))
        .route("/calendar/calendar/create", post(calendar_create))
        .route("/calendar/calendar/update", post(calendar_update))
        .route("/calendar/calendar/remove", post(calendar_remove))
        .route("/calendar/event/create", post(event_create))
        .route("/calendar/event/update", post(event_update))
        .route("/calendar/event/remove", post(event_remove))
        .route("/calendar/event/list/{calendarId}", get(event_list))
        .layer(Extension(pool))
}
