// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use axum::{
    extract::Extension,
    routing::{get, post},
    Json, Router,
};
use deadpool_postgres::Pool;
use serde_json::Value;
use shared::{error::AppError, response::ActionResult};

pub const API_BASE: &str = "/";

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn cache_post(
    _pool: Extension<Pool>,
    Json(_req): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    Ok(Json(ActionResult::success(
        serde_json::json!({"status": "ok"}),
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn cache_config_flush(
    _pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    Ok(Json(ActionResult::success(
        serde_json::json!({"status": "flushed"}),
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn cache_commonscript_flush(
    _pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    Ok(Json(ActionResult::success(
        serde_json::json!({"status": "flushed"}),
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn cache_detail(_pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    Ok(Json(ActionResult::success(
        serde_json::json!({"detail": "cache info"}),
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn echo(_pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    Ok(Json(ActionResult::success(
        serde_json::json!({"message": "pong"}),
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn fireschedule_classname(
    _pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    Ok(Json(ActionResult::success(
        serde_json::json!({"class": "test"}),
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn openapi(_pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    Ok(Json(ActionResult::success(
        serde_json::json!({"openapi": "3.0"}),
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn sysresource_filepath(
    _pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    Ok(Json(ActionResult::success(
        serde_json::json!({"path": "/"}),
    )))
}

pub fn base_core_project_router() -> Router {
    Router::new()
        .route("/cache", post(cache_post))
        // 前端（packages/apis index.ts:392-393）以 POST 触发刷新；o2server 侧
        // 同一能力 GET/POST 均可。保留 GET 兼容既有调用方，补 POST 消除方法不一致。
        .route(
            "/cache/config/flush",
            get(cache_config_flush).post(cache_config_flush),
        )
        .route(
            "/cache/commonscript/flush",
            get(cache_commonscript_flush).post(cache_commonscript_flush),
        )
        .route("/cache/detail", get(cache_detail))
        .route("/echo", get(echo))
        .route(
            "/fireschedule/classname/{className}",
            get(fireschedule_classname),
        )
        .route("/openapi", get(openapi))
        .route(
            "/sysresource/filePath/{filePath}",
            get(sysresource_filepath),
        )
}

pub fn router(pool: Pool) -> Router {
    base_core_project_router().layer(Extension(pool))
}

#[cfg(test)]
#[allow(clippy::module_inception)]
mod tests;
#[cfg(test)]
mod tests_generated;
