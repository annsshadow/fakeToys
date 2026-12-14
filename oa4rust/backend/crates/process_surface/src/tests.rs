// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::str::FromStr;

use axum::{extract::Extension, http::StatusCode, response::IntoResponse};
use shared::{AppError, response::ActionResult};

#[test]
fn test_action_result_success() {
    let result: ActionResult<String> = ActionResult::success("test".to_string());
    assert_eq!(result.r#type, Some("success".to_string()));
    assert_eq!(result.data, Some("test".to_string()));
    // 成功信封 message 恒为空串（2026-08-25 行为对比结论）
    assert_eq!(result.message, Some(String::new()));
}

#[test]
fn test_action_result_error() {
    let result: ActionResult<String> = ActionResult::error("test error");
    assert_eq!(result.r#type, Some("error".to_string()));
    assert_eq!(result.message, Some("test error".to_string()));
}

#[test]
fn test_list_ids_handler_mock() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let result: ActionResult<serde_json::Value> = ActionResult::success(serde_json::json!({
            "count": 0,
            "data": []
        }));
        assert_eq!(result.r#type, Some("success".to_string()));
        assert!(result.data.is_some());
        let data = result.data.unwrap();
        assert_eq!(data["count"], 0);
    });
}

#[test]
fn test_get_by_flag_handler_mock() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let flag = "test_flag";
        let result: ActionResult<serde_json::Value> = ActionResult::success(serde_json::json!({
            "flag": flag,
            "name": "mock_process",
            "description": "mock_description"
        }));
        assert_eq!(result.r#type, Some("success".to_string()));
        assert!(result.data.is_some());
        let data = result.data.unwrap();
        assert_eq!(data["flag"], flag);
    });
}

/// C5 fail-loud（`lib.rs:21`）：池获取失败必须返回 `Err(InternalWithSource)`，
/// 不得再降级为 `Ok(200 空数组)`。无 DB 依赖、确定性：`failing_pool` 指向
/// 127.0.0.1:1，`get()` 立即 `Err`（见 shared/src/testing.rs:282-294）。
#[tokio::test]
async fn test_list_ids_pool_failure_fails_loud() {
    let pool = shared::testing::failing_pool();
    let result = super::list_ids(Extension(pool)).await;
    assert!(
        matches!(&result, Err(AppError::InternalWithSource { .. })),
        "池获取失败必须返回 Err(InternalWithSource)，而非 Ok(200 空数组)"
    );
    let response = result.into_response();
    assert_eq!(
        response.status(),
        StatusCode::INTERNAL_SERVER_ERROR,
        "错误必须映射为 5xx，而非 200"
    );
}

/// C5 fail-loud（`lib.rs:34`）：SQL 查询失败必须返回 `Err(InternalWithSource)`。
/// 用真库守卫；把连接的 `search_path` 指向不存在的 schema，令固定 SQL 中的
/// `oa_process` 表"找不到"，从而在不改业务 SQL 的前提下命中 `:34` 的错误臂。
#[tokio::test]
async fn test_list_ids_query_failure_fails_loud() {
    if !shared::testing::is_db_available().await {
        eprintln!("[skip] test_list_ids_query_failure_fails_loud: 无可用数据库");
        return;
    }
    let url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://oa4rust:password@localhost:5432/oa4rust".to_string());
    let mut cfg = deadpool_postgres::tokio_postgres::Config::from_str(&url).unwrap();
    cfg.options("-c search_path=__oa4rust_missing_schema_fail_loud__");
    let mgr = deadpool_postgres::Manager::new(cfg, deadpool_postgres::tokio_postgres::NoTls);
    let pool = deadpool_postgres::Pool::builder(mgr)
        .max_size(1)
        .build()
        .unwrap();

    let result = super::list_ids(Extension(pool)).await;
    assert!(
        matches!(&result, Err(AppError::InternalWithSource { .. })),
        "SQL 查询失败必须返回 Err(InternalWithSource)，而非 Ok(200 空数组)"
    );
    let response = result.into_response();
    assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
}
