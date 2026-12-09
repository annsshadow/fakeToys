// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use axum::{
    extract::Extension,
    routing::{get, post},
    Router,
};
use deadpool_postgres::Pool;

use crate::{
    express_group_list, express_identity_list, express_person_list, express_person_with_identity,
    express_person_with_unit, express_role_list, express_unit_list, get_express_info,
    list_express_companies, list_express_subscribes, subscribe_express,
};

pub fn router(pool: Pool) -> Router {
    Router::new()
        .route("/express/query", get(get_express_info))
        .route("/express/companies", get(list_express_companies))
        .route("/express/subscribe", post(subscribe_express))
        .route("/express/subscribe/list", get(list_express_subscribes))
        // Batch query endpoints (R17-R24, no authentication required)
        .route("/express/person/list", post(express_person_list))
        .route("/express/unit/list", post(express_unit_list))
        .route("/express/identity/list", post(express_identity_list))
        .route("/express/group/list", post(express_group_list))
        .route("/express/role/list", post(express_role_list))
        .route(
            "/express/person/with/unit",
            post(express_person_with_unit),
        )
        .route(
            "/express/person/with/identity",
            post(express_person_with_identity),
        )
        .layer(Extension(pool))
}
