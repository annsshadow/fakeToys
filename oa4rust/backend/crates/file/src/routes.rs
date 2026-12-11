// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use axum::{
    extract::Extension,
    routing::{get, post},
    Router,
};
use deadpool_postgres::Pool;

use crate::{
    file_download, file_upload, folder_create, folder_list_with_folder, folder_remove,
    folder_update, permission_get, permission_set,
};

pub fn router(pool: Pool) -> Router {
    Router::new()
        .route("/file/folder/list/{id}", get(folder_list_with_folder))
        .route("/file/upload", post(file_upload))
        .route("/file/download/{id}", get(file_download))
        .route("/file/folder/create", post(folder_create))
        .route("/file/folder/update", post(folder_update))
        .route("/file/folder/remove", post(folder_remove))
        .route("/file/permission/set", post(permission_set))
        .route("/file/permission/get", get(permission_get))
        .layer(Extension(pool))
}
