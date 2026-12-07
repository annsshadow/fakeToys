// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use axum::{
    extract::Extension,
    routing::{delete, get, post, put},
    Router,
};
use deadpool_postgres::Pool;

use crate::{
    clear_cache, config_create, config_delete, config_update, execute_command, get_logs,
    get_metric, get_status, get_system_info, send_message, server_deploy_create,
    server_deploy_delete, server_deploy_list, server_deploy_save,
};

pub fn router(pool: Pool) -> Router {
    Router::new()
        .route("/console/status", get(get_status))
        .route("/console/logs/{type}", get(get_logs))
        .route("/console/send/message", post(send_message))
        .route("/console/cache/clear/{type}", post(clear_cache))
        .route("/console/metric/{name}", get(get_metric))
        .route("/console/command/execute", post(execute_command))
        .route("/console/system/info", get(get_system_info))
        // ── config/server-deploy 斜杠路径家族（补齐 KNOWN_BACKEND_GAPS）──
        .route("/config/create", post(config_create))
        .route("/config/update/{id}", put(config_update))
        .route("/config/delete/{id}", delete(config_delete))
        .route("/server/deploy/list", get(server_deploy_list))
        .route("/server/deploy/create", post(server_deploy_create))
        .route("/server/deploy/save/{id}", put(server_deploy_save))
        .route("/server/deploy/save/{id}", post(server_deploy_save))
        .route(
            "/server/deploy/delete/{id}",
            delete(server_deploy_delete),
        )
        .route("/server/deploy/delete/{id}", post(server_deploy_delete))
        .layer(Extension(pool))
}
