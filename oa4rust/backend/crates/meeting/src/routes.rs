// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use axum::{
    routing::{get, post},
    Router,
};
use deadpool_postgres::Pool;

use crate::{
    add_participant, building_list, create_meeting, get_meeting, list_meetings, list_participants,
    list_schedule, openmeeting_list_room, room_list,
};

pub fn meeting_router(pool: Pool) -> Router {
    Router::new()
        .route("/meeting/room/list", get(room_list))
        .route("/meeting/building/list", get(building_list))
        .route(
            "/meeting/openmeeting/list/room",
            get(openmeeting_list_room),
        )
        .route("/meeting/create", post(create_meeting))
        .route("/meeting/{id}", get(get_meeting))
        .route("/meeting/list", get(list_meetings))
        .route("/meeting/schedule/days/{days}", get(list_schedule))
        .route(
            "/meeting/{meetingId}/participant/add",
            post(add_participant),
        )
        .route(
            "/meeting/{meetingId}/participant/list",
            get(list_participants),
        )
        .layer(axum::Extension(pool))
}
