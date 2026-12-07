// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use axum::{
    extract::Extension,
    routing::{get, post},
    Router,
};
use deadpool_postgres::Pool;

use crate::{
    delete_page, dict_list, get_page, list_portal_category, portal_id, portal_list, save_page,
};

pub fn router(pool: Pool) -> Router {
    Router::new()
        .route("/portal/{id}", get(portal_id))
        .route("/portal/list", get(portal_list))
        .route("/portalcategory/list", get(list_portal_category))
        .route("/portal/page/{id}", get(get_page))
        .route("/portal/page/save/{id}", post(save_page))
        .route("/portal/page/delete/{id}", post(delete_page))
        .route("/portal/dict/list", get(dict_list))
        .layer(Extension(pool))
}
