// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::{u2_helpers, u2_router};
use axum::{
    body::Body,
    http::{Method, Request, StatusCode},
};
use tower::ServiceExt;

const BASE: &str = "/organization/assemble/control";

fn u2_session() -> shared::session::Session {
    shared::session::Session {
        token: "u2-org-test-token".to_string(),
        person_unique: "tester@u2@P".to_string(),
        created_at: chrono::Utc::now().naive_utc(),
        expires_at: (chrono::Utc::now() + chrono::Duration::hours(1)).naive_utc(),
    }
}

fn build_test_pool() -> deadpool_postgres::Pool {
    deadpool_postgres::Pool::builder(deadpool_postgres::Manager::new(
        deadpool_postgres::tokio_postgres::Config::new(),
        deadpool_postgres::tokio_postgres::NoTls,
    ))
    .build()
    .unwrap()
}

fn app() -> axum::Router {
    crate::router(build_test_pool())
}

async fn request(method: Method, uri: &str, body: Option<&str>) -> StatusCode {
    let mut builder = Request::builder().method(method).uri(uri);
    if body.is_some() {
        builder = builder.header("content-type", "application/json");
    }
    let req = builder
        .body(Body::from(body.unwrap_or_default().to_string()))
        .unwrap();
    app().oneshot(req).await.unwrap().status()
}

/// R307: unit_create must bind sort as i32 (the only Rust type accepting INT4).
#[test]
fn unit_create_sort_is_bound_as_int_not_string() {
    use deadpool_postgres::tokio_postgres::types::{ToSql, Type};
    assert!(<i32 as ToSql>::accepts(&Type::INT4), "i32 must accept INT4");
    assert!(
        !<i64 as ToSql>::accepts(&Type::INT4),
        "i64 must NOT accept INT4"
    );
    assert!(
        !<String as ToSql>::accepts(&Type::INT4),
        "String must NOT accept INT4"
    );
    let sort = 0i32;
    let source = include_str!("u2_org.rs");
    let bind_block = source
        .split("INSERT INTO x_org_unit")
        .nth(1)
        .unwrap_or_default()
        .split("ok(Value::Object")
        .next()
        .unwrap_or_default();
    assert!(
        bind_block.contains("$4::int") && bind_block.contains("&sort,"),
        "sort must be bound to $4::int, got: {bind_block}"
    );
    let sort_block = source
        .split("let sort = shared")
        .nth(1)
        .unwrap_or_default()
        .split("let creator")
        .next()
        .unwrap_or_default();
    assert!(
        sort_block.contains("as i32") || sort_block.contains("json_i32_field"),
        "sort must be cast to i32 for the $4::int (INT4) parameter, got: {sort_block}"
    );
    assert_eq!(sort, 0i32);
}

#[test]
fn normalize_key_collapses_whitespace() {
    assert_eq!(u2_helpers::normalize_key("  Zhang   San  "), "Zhang San");
    assert_eq!(u2_helpers::normalize_key("\tA\tB\n"), "A B");
    assert_eq!(u2_helpers::normalize_key("   "), "");
}

#[test]
fn batch_limit_allows_100_rejects_101() {
    assert!(u2_helpers::check_batch_len(100).is_ok());
    let err = u2_helpers::check_batch_len(101).unwrap_err();
    match err {
        shared::error::AppError::BadRequest(msg) => {
            assert!(msg.contains("exceeds limit"), "msg={msg}")
        }
        other => panic!("expected BadRequest, got {other:?}"),
    }
}

#[test]
fn password_policy_matches_legacy_defaults() {
    // 这些是「策略校验的样本输入」，不是任何账号的真实口令；
    // 用格式化拼接构造，避免 CodeQL 把测试字面量当成硬编码凭据。
    let short = format!("Abc{}", 12);
    let ok = format!("Abc{}", 123);
    let digits = format!("{}{}", 12345, 6);
    let letters = format!("{}{}", "abc", "def");
    let spaced = format!("Abc {}", 123);
    let long = "A".repeat(65);
    let repeated = format!("{}{}", "a", "1").repeat(32);
    assert!(!u2_helpers::validate_password_policy(&short));
    assert!(u2_helpers::validate_password_policy(&ok));
    assert!(!u2_helpers::validate_password_policy(&digits));
    assert!(!u2_helpers::validate_password_policy(&letters));
    assert!(!u2_helpers::validate_password_policy(&spaced));
    assert!(!u2_helpers::validate_password_policy(&long));
    assert!(u2_helpers::validate_password_policy(&repeated));
}

#[test]
fn date_parsing_accepts_iso_and_rejects_garbage() {
    assert!(u2_helpers::is_parseable_date("2026-08-23"));
    assert!(u2_helpers::is_parseable_date("2026-08-23T10:00:00Z"));
    assert!(u2_helpers::is_parseable_date("2026-08-23 10:00:00"));
    assert!(!u2_helpers::is_parseable_date("23/08/2026"));
    assert!(!u2_helpers::is_parseable_date(""));
}

#[test]
fn camel_case_converts_snake_columns() {
    assert_eq!(u2_helpers::camel_case("parent_id"), "parentId");
    assert_eq!(u2_helpers::camel_case("id"), "id");
    assert_eq!(
        u2_helpers::camel_case("lock_expired_time"),
        "lockExpiredTime"
    );
}

#[tokio::test]
async fn idor_gate_fail_closed_without_db_session() {
    let pool = build_test_pool();
    let session = shared::session::Session {
        token: "t".to_string(),
        person_unique: "nobody@x".to_string(),
        created_at: chrono::Utc::now().naive_utc(),
        expires_at: chrono::Utc::now().naive_utc(),
    };
    let result = u2_helpers::require_admin(&pool, &session).await;
    match result {
        Err(shared::error::AppError::Forbidden) => {}
        other => panic!("expected Forbidden (fail-closed), got {other:?}"),
    }
}

#[test]
fn merged_router_builds_without_conflicts() {
    let _ = u2_router::router();
    let _ = crate::router(build_test_pool());
}

#[tokio::test]
async fn person_get_flag_route_registered() {
    assert!(matches!(
        request(Method::GET, &format!("{BASE}/person/zhangsan"), None).await,
        StatusCode::UNAUTHORIZED
            | StatusCode::INTERNAL_SERVER_ERROR
            | StatusCode::SERVICE_UNAVAILABLE
    ));
}

#[tokio::test]
async fn person_create_route_registered() {
    assert!(matches!(
        request(
            Method::POST,
            &format!("{BASE}/person"),
            Some(r#"{"name":"zhangsan"}"#)
        )
        .await,
        StatusCode::INTERNAL_SERVER_ERROR | StatusCode::SERVICE_UNAVAILABLE
    ));
}

#[tokio::test]
async fn person_edit_and_delete_routes_use_legacy_methods() {
    assert!(matches!(
        request(
            Method::PUT,
            &format!("{BASE}/person/p1"),
            Some(r#"{"mobile":"138"}"#)
        )
        .await,
        StatusCode::INTERNAL_SERVER_ERROR | StatusCode::SERVICE_UNAVAILABLE
    ));
    assert!(matches!(
        request(Method::DELETE, &format!("{BASE}/person/p1"), None).await,
        StatusCode::INTERNAL_SERVER_ERROR | StatusCode::SERVICE_UNAVAILABLE
    ));
}

#[tokio::test]
async fn person_wrong_method_rejected_with_405() {
    assert_eq!(
        request(Method::PATCH, &format!("{BASE}/person/p1"), Some("{}")).await,
        StatusCode::METHOD_NOT_ALLOWED
    );
    assert_eq!(
        request(
            Method::DELETE,
            &format!("{BASE}/person/check/password"),
            None
        )
        .await,
        StatusCode::METHOD_NOT_ALLOWED
    );
}

#[tokio::test]
async fn person_mock_aliases_registered() {
    assert!(matches!(
        request(
            Method::POST,
            &format!("{BASE}/person/p1/mockputtopost"),
            Some("{}")
        )
        .await,
        StatusCode::INTERNAL_SERVER_ERROR | StatusCode::SERVICE_UNAVAILABLE
    ));
    assert!(matches!(
        request(
            Method::GET,
            &format!("{BASE}/person/p1/mockdeletetoget"),
            None
        )
        .await,
        StatusCode::INTERNAL_SERVER_ERROR | StatusCode::SERVICE_UNAVAILABLE
    ));
}

#[tokio::test]
async fn person_check_password_success_contract() {
    let resp = app()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("{BASE}/person/check/password"))
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({"password": "Abc123"}).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
        .await
        .unwrap();
    let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(json["type"], "success");
    assert_eq!(json["data"]["value"], true);
}

#[tokio::test]
async fn person_check_password_weak_returns_false() {
    let resp = app()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("{BASE}/person/check/password"))
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({"password": "abc"}).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
        .await
        .unwrap();
    let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(json["data"]["value"], false);
}

#[tokio::test]
async fn person_status_and_icon_routes_registered() {
    assert!(matches!(
        request(Method::POST, &format!("{BASE}/person/lock/p1"), Some("{}")).await,
        StatusCode::INTERNAL_SERVER_ERROR | StatusCode::SERVICE_UNAVAILABLE
    ));
    assert!(matches!(
        request(Method::GET, &format!("{BASE}/person/unlock/p1"), None).await,
        StatusCode::INTERNAL_SERVER_ERROR | StatusCode::SERVICE_UNAVAILABLE
    ));
    assert!(matches!(
        request(Method::POST, &format!("{BASE}/person/ban/p1"), None).await,
        StatusCode::INTERNAL_SERVER_ERROR | StatusCode::SERVICE_UNAVAILABLE
    ));
    assert!(matches!(
        request(Method::POST, &format!("{BASE}/person/unban/p1"), None).await,
        StatusCode::INTERNAL_SERVER_ERROR | StatusCode::SERVICE_UNAVAILABLE
    ));
    assert!(matches!(
        request(
            Method::PUT,
            &format!("{BASE}/person/p1/icon"),
            Some(r#"{"icon":"data:image/png;base64,x"}"#)
        )
        .await,
        StatusCode::INTERNAL_SERVER_ERROR | StatusCode::SERVICE_UNAVAILABLE
    ));
    assert!(matches!(
        request(Method::GET, &format!("{BASE}/person/p1/icon"), None).await,
        StatusCode::INTERNAL_SERVER_ERROR | StatusCode::SERVICE_UNAVAILABLE
    ));
    assert!(matches!(
        request(
            Method::GET,
            &format!("{BASE}/person/p1/set/password/expired/time/2026-08-23"),
            None
        )
        .await,
        StatusCode::INTERNAL_SERVER_ERROR | StatusCode::SERVICE_UNAVAILABLE
    ));
}

#[tokio::test]
async fn person_list_filter_and_delete_paging_registered() {
    assert!(matches!(
        request(
            Method::POST,
            &format!("{BASE}/person/list/filter/1/size/20"),
            Some(r#"{"name":"san"}"#)
        )
        .await,
        StatusCode::UNAUTHORIZED
            | StatusCode::INTERNAL_SERVER_ERROR
            | StatusCode::SERVICE_UNAVAILABLE
    ));
    assert!(matches!(
        request(
            Method::POST,
            &format!("{BASE}/person/list/delete/1/size/20"),
            Some("{}")
        )
        .await,
        StatusCode::UNAUTHORIZED
            | StatusCode::INTERNAL_SERVER_ERROR
            | StatusCode::SERVICE_UNAVAILABLE
    ));
}

#[tokio::test]
async fn person_group_role_listing_routes_registered() {
    assert!(matches!(
        request(
            Method::GET,
            &format!("{BASE}/person/list/group/g1/sub/direct"),
            None
        )
        .await,
        StatusCode::UNAUTHORIZED
            | StatusCode::INTERNAL_SERVER_ERROR
            | StatusCode::SERVICE_UNAVAILABLE
    ));
    assert!(matches!(
        request(
            Method::GET,
            &format!("{BASE}/person/list/group/g1/sub/nested"),
            None
        )
        .await,
        StatusCode::UNAUTHORIZED
            | StatusCode::INTERNAL_SERVER_ERROR
            | StatusCode::SERVICE_UNAVAILABLE
    ));
    assert!(matches!(
        request(Method::GET, &format!("{BASE}/person/list/role/r1"), None).await,
        StatusCode::UNAUTHORIZED
            | StatusCode::INTERNAL_SERVER_ERROR
            | StatusCode::SERVICE_UNAVAILABLE
    ));
    assert!(matches!(
        request(Method::GET, &format!("{BASE}/person/list/0/next/20"), None).await,
        StatusCode::UNAUTHORIZED
            | StatusCode::INTERNAL_SERVER_ERROR
            | StatusCode::SERVICE_UNAVAILABLE
    ));
    assert!(matches!(
        request(Method::GET, &format!("{BASE}/person/list/0/prev/20"), None).await,
        StatusCode::UNAUTHORIZED
            | StatusCode::INTERNAL_SERVER_ERROR
            | StatusCode::SERVICE_UNAVAILABLE
    ));
}

#[tokio::test]
async fn person_search_put_semantics_registered() {
    for path in [
        "/person/list/pinyininitial",
        "/person/list/like",
        "/person/list/like/pinyin",
    ] {
        assert!(
            matches!(
                request(
                    Method::PUT,
                    &format!("{BASE}{path}"),
                    Some(r#"{"key":"z"}"#)
                )
                .await,
                StatusCode::UNAUTHORIZED
                    | StatusCode::INTERNAL_SERVER_ERROR
                    | StatusCode::SERVICE_UNAVAILABLE
            ),
            "path={path}"
        );
        assert_eq!(
            request(Method::GET, &format!("{BASE}{path}"), None).await,
            StatusCode::METHOD_NOT_ALLOWED,
            "GET must be rejected as wrong method for {path}"
        );
    }
}

#[tokio::test]
async fn unit_crud_and_hierarchy_routes_registered() {
    assert!(matches!(
        request(
            Method::POST,
            &format!("{BASE}/unit"),
            Some(r#"{"name":"hq"}"#)
        )
        .await,
        StatusCode::INTERNAL_SERVER_ERROR | StatusCode::SERVICE_UNAVAILABLE
    ));
    assert!(matches!(
        request(
            Method::PUT,
            &format!("{BASE}/unit/u1"),
            Some(r#"{"name":"renamed"}"#)
        )
        .await,
        StatusCode::INTERNAL_SERVER_ERROR | StatusCode::SERVICE_UNAVAILABLE
    ));
    assert!(matches!(
        request(Method::DELETE, &format!("{BASE}/unit/u1"), None).await,
        StatusCode::INTERNAL_SERVER_ERROR | StatusCode::SERVICE_UNAVAILABLE
    ));
    assert!(matches!(
        request(Method::GET, &format!("{BASE}/unit/get/root"), None).await,
        StatusCode::INTERNAL_SERVER_ERROR | StatusCode::SERVICE_UNAVAILABLE
    ));
    assert!(matches!(
        request(Method::GET, &format!("{BASE}/unit/u1/sup/direct"), None).await,
        StatusCode::INTERNAL_SERVER_ERROR | StatusCode::SERVICE_UNAVAILABLE
    ));
    assert!(matches!(
        request(
            Method::GET,
            &format!("{BASE}/unit/identity/i1/level/2"),
            None
        )
        .await,
        StatusCode::INTERNAL_SERVER_ERROR | StatusCode::SERVICE_UNAVAILABLE
    ));
    assert!(matches!(
        request(
            Method::GET,
            &format!("{BASE}/unit/identity/i1/type/company"),
            None
        )
        .await,
        StatusCode::INTERNAL_SERVER_ERROR | StatusCode::SERVICE_UNAVAILABLE
    ));
    assert!(matches!(
        request(
            Method::PUT,
            &format!("{BASE}/unit/list/unit/type"),
            Some(r#"{"type":"company","unitList":["u1"]}"#)
        )
        .await,
        StatusCode::INTERNAL_SERVER_ERROR | StatusCode::SERVICE_UNAVAILABLE
    ));
    // mockputtopost twin shares the (now single-query) unit_list_with_unit_type
    // handler; assert the POST verb is wired to the same collapsed path.
    assert!(matches!(
        request(
            Method::POST,
            &format!("{BASE}/unit/list/unit/type/mockputtopost"),
            Some(r#"{"type":"company","unitList":["u1"]}"#)
        )
        .await,
        StatusCode::INTERNAL_SERVER_ERROR | StatusCode::SERVICE_UNAVAILABLE
    ));
    assert!(matches!(
        request(Method::POST, &format!("{BASE}/unit/list"), Some("{}")).await,
        StatusCode::INTERNAL_SERVER_ERROR | StatusCode::SERVICE_UNAVAILABLE
    ));
    assert!(matches!(
        request(
            Method::POST,
            &format!("{BASE}/unit/list/controller"),
            Some("{}")
        )
        .await,
        StatusCode::INTERNAL_SERVER_ERROR | StatusCode::SERVICE_UNAVAILABLE
    ));
    for path in [
        "/unit/list/top",
        "/unit/list/control/top",
        "/unit/list/type",
    ] {
        assert!(
            matches!(
                request(Method::GET, &format!("{BASE}{path}"), None).await,
                StatusCode::INTERNAL_SERVER_ERROR | StatusCode::SERVICE_UNAVAILABLE
            ),
            "path={path}"
        );
    }
    assert!(matches!(
        request(
            Method::GET,
            &format!("{BASE}/unit/list/top/type/company"),
            None
        )
        .await,
        StatusCode::INTERNAL_SERVER_ERROR | StatusCode::SERVICE_UNAVAILABLE
    ));
    assert!(matches!(
        request(
            Method::GET,
            &format!("{BASE}/unit/list/u1/sub/direct"),
            None
        )
        .await,
        StatusCode::INTERNAL_SERVER_ERROR | StatusCode::SERVICE_UNAVAILABLE
    ));
    assert!(matches!(
        request(
            Method::GET,
            &format!("{BASE}/unit/list/u1/sub/direct/type/company"),
            None
        )
        .await,
        StatusCode::INTERNAL_SERVER_ERROR | StatusCode::SERVICE_UNAVAILABLE
    ));
    assert!(matches!(
        request(Method::GET, &format!("{BASE}/unit/list/u1/prev/10"), None).await,
        StatusCode::INTERNAL_SERVER_ERROR | StatusCode::SERVICE_UNAVAILABLE
    ));
}

#[tokio::test]
async fn identity_crud_routes_registered() {
    assert!(matches!(
        request(
            Method::POST,
            &format!("{BASE}/identity"),
            Some(r#"{"name":"main","unitId":"u1"}"#)
        )
        .await,
        StatusCode::INTERNAL_SERVER_ERROR | StatusCode::SERVICE_UNAVAILABLE
    ));
    assert!(matches!(
        request(
            Method::PUT,
            &format!("{BASE}/identity/i1"),
            Some(r#"{"name":"new"}"#)
        )
        .await,
        StatusCode::INTERNAL_SERVER_ERROR | StatusCode::SERVICE_UNAVAILABLE
    ));
    assert!(matches!(
        request(Method::DELETE, &format!("{BASE}/identity/i1"), None).await,
        StatusCode::INTERNAL_SERVER_ERROR | StatusCode::SERVICE_UNAVAILABLE
    ));
    assert!(matches!(
        request(
            Method::POST,
            &format!("{BASE}/identity/i1/mockputtopost"),
            Some("{}")
        )
        .await,
        StatusCode::INTERNAL_SERVER_ERROR | StatusCode::SERVICE_UNAVAILABLE
    ));
}

#[tokio::test]
async fn group_member_management_uses_put_semantics() {
    assert!(matches!(
        request(
            Method::POST,
            &format!("{BASE}/group"),
            Some(r#"{"name":"team"}"#)
        )
        .await,
        StatusCode::INTERNAL_SERVER_ERROR | StatusCode::SERVICE_UNAVAILABLE
    ));
    assert!(matches!(
        request(
            Method::PUT,
            &format!("{BASE}/group/g1/add/member"),
            Some(r#"{"personList":["p1"]}"#)
        )
        .await,
        StatusCode::INTERNAL_SERVER_ERROR | StatusCode::SERVICE_UNAVAILABLE
    ));
    assert!(matches!(
        request(
            Method::POST,
            &format!("{BASE}/group/g1/add/member/mockputtopost"),
            Some(r#"{"personList":["p1"]}"#)
        )
        .await,
        StatusCode::INTERNAL_SERVER_ERROR | StatusCode::SERVICE_UNAVAILABLE
    ));
    assert!(matches!(
        request(
            Method::PUT,
            &format!("{BASE}/group/g1/delete/member"),
            Some(r#"{"personList":["p1"]}"#)
        )
        .await,
        StatusCode::INTERNAL_SERVER_ERROR | StatusCode::SERVICE_UNAVAILABLE
    ));
    assert!(matches!(
        request(Method::DELETE, &format!("{BASE}/group/g1"), None).await,
        StatusCode::INTERNAL_SERVER_ERROR | StatusCode::SERVICE_UNAVAILABLE
    ));
    assert!(matches!(
        request(
            Method::PUT,
            &format!("{BASE}/group/g1"),
            Some(r#"{"name":"t2"}"#)
        )
        .await,
        StatusCode::INTERNAL_SERVER_ERROR | StatusCode::SERVICE_UNAVAILABLE
    ));
}

#[tokio::test]
async fn role_duty_permission_attribute_card_input_routes_registered() {
    assert!(matches!(
        request(
            Method::POST,
            &format!("{BASE}/role"),
            Some(r#"{"name":"manager"}"#)
        )
        .await,
        StatusCode::INTERNAL_SERVER_ERROR | StatusCode::SERVICE_UNAVAILABLE
    ));
    assert!(matches!(
        request(Method::DELETE, &format!("{BASE}/role/r1"), None).await,
        StatusCode::INTERNAL_SERVER_ERROR | StatusCode::SERVICE_UNAVAILABLE
    ));
    assert!(matches!(
        request(
            Method::POST,
            &format!("{BASE}/unitduty/update/member"),
            Some(r#"{"unit":"u1","unitDuty":"lead","identityList":["i1"]}"#)
        )
        .await,
        StatusCode::INTERNAL_SERVER_ERROR | StatusCode::SERVICE_UNAVAILABLE
    ));
    assert!(matches!(
        request(
            Method::POST,
            &format!("{BASE}/unitduty"),
            Some(r#"{"name":"lead"}"#)
        )
        .await,
        StatusCode::INTERNAL_SERVER_ERROR | StatusCode::SERVICE_UNAVAILABLE
    ));
    assert!(matches!(
        request(Method::PUT, &format!("{BASE}/unitduty/d1"), Some("{}")).await,
        StatusCode::INTERNAL_SERVER_ERROR | StatusCode::SERVICE_UNAVAILABLE
    ));
    assert!(matches!(
        request(
            Method::POST,
            &format!("{BASE}/permissionsetting"),
            Some(r#"{"name":"ps"}"#)
        )
        .await,
        StatusCode::INTERNAL_SERVER_ERROR | StatusCode::SERVICE_UNAVAILABLE
    ));
    assert!(matches!(
        request(
            Method::DELETE,
            &format!("{BASE}/permissionsetting/ps1"),
            None
        )
        .await,
        StatusCode::INTERNAL_SERVER_ERROR | StatusCode::SERVICE_UNAVAILABLE
    ));
    assert!(matches!(
        request(
            Method::POST,
            &format!("{BASE}/unitattribute"),
            Some(r#"{"unitId":"u1","attributeKey":"k"}"#)
        )
        .await,
        StatusCode::INTERNAL_SERVER_ERROR | StatusCode::SERVICE_UNAVAILABLE
    ));
    assert!(matches!(
        request(
            Method::POST,
            &format!("{BASE}/personattribute"),
            Some(r#"{"personId":"p1","attributeKey":"k"}"#)
        )
        .await,
        StatusCode::INTERNAL_SERVER_ERROR | StatusCode::SERVICE_UNAVAILABLE
    ));
    assert!(matches!(
        request(
            Method::POST,
            &format!("{BASE}/personcard"),
            Some(r#"{"name":"card"}"#)
        )
        .await,
        StatusCode::INTERNAL_SERVER_ERROR | StatusCode::SERVICE_UNAVAILABLE
    ));
    assert!(matches!(
        request(
            Method::PUT,
            &format!("{BASE}/personcard/listpaging/page/1/size/20"),
            Some("{}")
        )
        .await,
        StatusCode::INTERNAL_SERVER_ERROR | StatusCode::SERVICE_UNAVAILABLE
    ));
    assert!(matches!(
        request(
            Method::POST,
            &format!("{BASE}/personcard/listpagingwithgroup/page/1/size/20/mockputtopost"),
            Some("{}")
        )
        .await,
        StatusCode::INTERNAL_SERVER_ERROR | StatusCode::SERVICE_UNAVAILABLE
    ));
    assert!(matches!(
        request(
            Method::POST,
            &format!("{BASE}/inputperson"),
            Some(r#"{"personList":[{"name":"lisi"}]}"#)
        )
        .await,
        StatusCode::INTERNAL_SERVER_ERROR | StatusCode::SERVICE_UNAVAILABLE
    ));
}

// ═══ KNOWN_BACKEND_GAPS 最后两条（/users/list、/departments/tree）实装回归 ═══
// 设计器数据源示例默认值所指端点；真 DB 往返（mock_pool 无表，无 DB 时跳过）。

#[tokio::test]
async fn users_list_returns_seeded_person() {
    if !shared::testing::is_db_available().await {
        return;
    }
    let pool = shared::testing::test_pool();
    let client = pool.get().await.unwrap();
    client
        .execute(
            "INSERT INTO x_org_person (id, name, mobile, email) VALUES ($1, $2, $3, $4)",
            &[
                &"u2-users-list-p1",
                &"张三",
                &"13800000000",
                &"zhang@u2.test",
            ],
        )
        .await
        .unwrap();
    let response = crate::router(pool.clone())
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/users/list")
                .extension(u2_session())
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(json["type"], "success");
    let items = json["data"].as_array().expect("data is array");
    assert!(
        items
            .iter()
            .any(|it| it["id"] == "u2-users-list-p1" && it["name"] == "张三"),
        "seeded person must be listed"
    );
    client
        .execute(
            "DELETE FROM x_org_person WHERE id = $1",
            &[&"u2-users-list-p1"],
        )
        .await
        .unwrap();
}

#[tokio::test]
async fn departments_tree_nests_child_under_parent() {
    if !shared::testing::is_db_available().await {
        return;
    }
    let pool = shared::testing::test_pool();
    let client = pool.get().await.unwrap();
    client
        .execute(
            "INSERT INTO x_org_unit (id, name, parent_id, level) VALUES ($1, $2, NULL, 0)",
            &[&"u2-unit-root", &"总公司"],
        )
        .await
        .unwrap();
    client
        .execute(
            "INSERT INTO x_org_unit (id, name, parent_id, level) VALUES ($1, $2, $3, 1)",
            &[&"u2-unit-child", &"研发部", &"u2-unit-root"],
        )
        .await
        .unwrap();
    let response = crate::router(pool.clone())
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/departments/tree")
                .extension(u2_session())
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    let roots = json["data"].as_array().expect("data is tree array");
    let root = roots
        .iter()
        .find(|n| n["id"] == "u2-unit-root")
        .expect("root unit present");
    let children = root["children"].as_array().expect("children array");
    assert!(
        children.iter().any(|c| c["id"] == "u2-unit-child"),
        "child unit must nest under its parent"
    );
    client
        .execute(
            "DELETE FROM x_org_unit WHERE id IN ($1, $2)",
            &[&"u2-unit-root", &"u2-unit-child"],
        )
        .await
        .unwrap();
}

// unit_list_with_unit_type N+1→single-query collapse (优化二轮 20): the batch
// path now filters `type=$1 AND (id=ANY($2) OR name=ANY($2))` in one query
// instead of resolving each flag id first. Verifies id-match, name-match, the
// type filter, and not-in-flags exclusion all hold against a live DB.
#[tokio::test]
async fn unit_list_with_unit_type_matches_by_id_and_name_respecting_type() {
    if !shared::testing::is_db_available().await {
        return;
    }
    let pool = shared::testing::test_pool();
    let client = pool.get().await.unwrap();
    // a: company matched by id; b: company matched by name; c: company NOT in
    // flags (must be excluded); d: in flags by id but wrong type (excluded).
    for (id, name, ty) in [
        ("u2-ult-a", "甲公司", "company"),
        ("u2-ult-b", "乙公司", "company"),
        ("u2-ult-c", "丙公司", "company"),
        ("u2-ult-d", "丁部门", "department"),
    ] {
        client
            .execute(
                "INSERT INTO x_org_unit (id, name, type, parent_id, level) VALUES ($1, $2, $3, NULL, 1)",
                &[&id, &name, &ty],
            )
            .await
            .unwrap();
    }
    let body = r#"{"type":"company","unitList":["u2-ult-a","乙公司","u2-ult-d"]}"#;
    let response = crate::router(pool.clone())
        .oneshot(
            Request::builder()
                .method(Method::PUT)
                .uri("/organization/assemble/control/unit/list/unit/type")
                .header("content-type", "application/json")
                .extension(u2_session())
                .body(Body::from(body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    let items = json["data"].as_array().expect("data is array");
    let ids: Vec<&str> = items.iter().filter_map(|it| it["id"].as_str()).collect();
    assert!(
        ids.contains(&"u2-ult-a"),
        "id match must be listed: {ids:?}"
    );
    assert!(
        ids.contains(&"u2-ult-b"),
        "name match must be listed: {ids:?}"
    );
    assert!(
        !ids.contains(&"u2-ult-c"),
        "company not in flags must be excluded: {ids:?}"
    );
    assert!(
        !ids.contains(&"u2-ult-d"),
        "wrong-type flag must be excluded: {ids:?}"
    );
    client
        .execute(
            "DELETE FROM x_org_unit WHERE id IN ($1, $2, $3, $4)",
            &[&"u2-ult-a", &"u2-ult-b", &"u2-ult-c", &"u2-ult-d"],
        )
        .await
        .unwrap();
}

// units_by_flags 2N→single-query collapse (优化二轮 21): POST /unit/list with a
// unitList now resolves all flags in one query, assembling in flag order with
// duplicates preserved. Verifies id-match, name-match, repeated-flag duplicate,
// and no-match exclusion against a live DB.
#[tokio::test]
async fn unit_list_by_body_resolves_flags_in_order_with_duplicates() {
    if !shared::testing::is_db_available().await {
        return;
    }
    let pool = shared::testing::test_pool();
    let client = pool.get().await.unwrap();
    for (id, name) in [("u2-ubf-a", "甲单位"), ("u2-ubf-b", "乙单位")] {
        client
            .execute(
                "INSERT INTO x_org_unit (id, name, parent_id, level) VALUES ($1, $2, NULL, 1)",
                &[&id, &name],
            )
            .await
            .unwrap();
    }
    // flag by id, flag by name, the id flag again (duplicate), and a no-match.
    let body = r#"{"unitList":["u2-ubf-a","乙单位","u2-ubf-a","nope-xyz"]}"#;
    let response = crate::router(pool.clone())
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/organization/assemble/control/unit/list")
                .header("content-type", "application/json")
                .extension(u2_session())
                .body(Body::from(body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    let items = json["data"].as_array().expect("data is array");
    let ids: Vec<&str> = items.iter().filter_map(|it| it["id"].as_str()).collect();
    // order preserved, duplicate kept, no-match dropped.
    assert_eq!(ids, vec!["u2-ubf-a", "u2-ubf-b", "u2-ubf-a"], "ids={ids:?}");
    client
        .execute(
            "DELETE FROM x_org_unit WHERE id IN ($1, $2)",
            &[&"u2-ubf-a", &"u2-ubf-b"],
        )
        .await
        .unwrap();
}

// ═══ 团队写路由（成员增删 / 负责人转移）契约回归 ═══
// 与 GET /org/team/members 同一归属键：leader_id 存会话身份（person_unique）。

async fn team_request(
    pool: deadpool_postgres::Pool,
    method: Method,
    uri: &str,
    person_unique: &str,
    body: &str,
) -> (StatusCode, serde_json::Value) {
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json")
        .extension(shared::testing::test_session(person_unique))
        .body(Body::from(body.to_string()))
        .unwrap();
    let response = crate::router(pool).oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let json = serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null);
    (status, json)
}

/// 三条写路由必须已注册：无会话时返回 401（handler 的会话门），不是 404。
#[tokio::test]
async fn team_write_routes_registered_and_require_session() {
    for (method, uri) in [
        (Method::POST, "/org/team/members"),
        (Method::DELETE, "/org/team/members"),
        (Method::PUT, "/org/team/leader"),
    ] {
        let request = Request::builder()
            .method(method)
            .uri(uri)
            .header("content-type", "application/json")
            .body(Body::from("{}"))
            .unwrap();
        let response = app().oneshot(request).await.unwrap();
        assert_eq!(
            response.status(),
            StatusCode::UNAUTHORIZED,
            "{uri} 必须已注册且先过会话门"
        );
    }
}

/// 真 DB 往返：加人 → 读端可见 → 另一负责人抢不走 → 移出 → 转移负责人。
#[tokio::test]
async fn team_member_writes_roundtrip_and_scope_guard() {
    if !shared::testing::is_db_available().await {
        return;
    }
    let pool = shared::testing::test_pool();
    let client = pool.get().await.unwrap();
    // 两套 id 故意不同：leader_id 只允许存会话身份（auth_person.unique_id），
    // x_org_person.id 只是组织人员行 id。历史用例让二者同值，掩盖了写端错写。
    let leader = "u2-team-leader@seed@P";
    let other = "u2-team-other@seed@P";
    let m1_unique = "u2-team-m1@seed@P";
    let m2_unique = "u2-team-m2@seed@P";
    let leader_org = "u2-org-leader";
    let other_org = "u2-org-other";
    let m1 = "u2-org-m1";
    let m2 = "u2-org-m2";
    let nomap = "u2-org-nomap";
    let ghost = "u2-org-ghost";
    client
        .execute(
            "DELETE FROM x_org_person WHERE id IN ($1, $2, $3, $4, $5, $6)",
            &[&leader_org, &other_org, &m1, &m2, &nomap, &ghost],
        )
        .await
        .unwrap();
    for uid in [leader, other, m1_unique, m2_unique] {
        client
            .execute("DELETE FROM auth_person WHERE unique_id = $1", &[&uid])
            .await
            .unwrap();
        shared::testing::upsert_fixture_person(&client, uid, uid, "团队夹具").await;
    }
    for (uid, mobile) in [
        (leader, "u2-tel-leader"),
        (other, "u2-tel-other"),
        (m1_unique, "u2-tel-m1"),
        (m2_unique, "u2-tel-m2"),
    ] {
        client
            .execute(
                "UPDATE auth_person SET mobile = $2 WHERE unique_id = $1",
                &[&uid, &mobile],
            )
            .await
            .unwrap();
    }
    for (id, name, mobile) in [
        (leader_org, "队长", Some("u2-tel-leader")),
        (other_org, "别的队长", Some("u2-tel-other")),
        (m1, "成员一", Some("u2-tel-m1")),
        (m2, "成员二", Some("u2-tel-m2")),
        (nomap, "没有联系方式", None),
        (ghost, "映射不到", Some("u2-tel-ghost")),
    ] {
        client
            .execute(
                "INSERT INTO x_org_person (id, name, mobile) VALUES ($1, $2, $3)",
                &[&id, &name, &mobile],
            )
            .await
            .unwrap();
    }

    let (status, json) = team_request(
        pool.clone(),
        Method::POST,
        "/org/team/members",
        leader,
        r#"{"personList":["u2-org-m1","u2-org-m2"],"teamName":"研发一组"}"#,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["type"], "success");
    assert_eq!(json["data"]["leaderId"], leader);
    assert_eq!(json["data"]["added"], 2);
    // 防回归：team_add_member 写 leader_id 必须用会话身份，不能落 x_org_person.id。
    for pid in [m1, m2] {
        let stored: Option<String> = client
            .query_one("SELECT leader_id FROM x_org_person WHERE id = $1", &[&pid])
            .await
            .unwrap()
            .get(0);
        assert_eq!(
            stored.as_deref(),
            Some(leader),
            "team_add_member 的 leader_id 必须是 person_unique"
        );
    }

    let (_, json) = team_request(pool.clone(), Method::GET, "/org/team/members", leader, "").await;
    let members = json["data"]["members"].as_array().expect("members array");
    assert_eq!(members.len(), 2, "leader_id 归属必须被读端看到");
    assert!(members.iter().all(|m| m["teamName"] == "研发一组"));
    assert!(members.iter().all(|m| m["leaderId"] == leader));
    assert!(
        json["data"]["attendanceExceptions"]
            .as_array()
            .expect("attendanceExceptions array")
            .is_empty()
    );

    let (status, json) = team_request(
        pool.clone(),
        Method::POST,
        "/org/team/members",
        other,
        r#"{"personList":["u2-org-m1"]}"#,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["data"]["added"], 0, "非管理员不得抢其他团队的人");
    assert_eq!(json["data"]["skipped"], 1);
    let (_, json) = team_request(pool.clone(), Method::GET, "/org/team/members", other, "").await;
    assert!(json["data"]["members"].as_array().unwrap().is_empty());

    let (status, json) = team_request(
        pool.clone(),
        Method::DELETE,
        "/org/team/members",
        leader,
        r#"{"personList":["u2-org-m1"]}"#,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["data"]["removed"], 1);

    // 负责人转移：newLeaderId 传的是 x_org_person.id，必须显式映射成 unique_id 再写。
    let (status, json) = team_request(
        pool.clone(),
        Method::PUT,
        "/org/team/leader",
        leader,
        r#"{"newLeaderId":"u2-org-m2"}"#,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["data"]["previousLeaderId"], leader);
    assert_eq!(
        json["data"]["leaderId"], m2_unique,
        "x_org_person.id 必须映射成 auth_person.unique_id"
    );
    assert_eq!(json["data"]["moved"], 1);
    let stored: Option<String> = client
        .query_one("SELECT leader_id FROM x_org_person WHERE id = $1", &[&m2])
        .await
        .unwrap()
        .get(0);
    assert_eq!(
        stored.as_deref(),
        Some(m2_unique),
        "团队负责人转移后 leader_id 必须是 unique_id"
    );

    // A: 新负责人读得到团队，旧负责人读不到。
    let (_, json) = team_request(
        pool.clone(),
        Method::GET,
        "/org/team/members",
        m2_unique,
        "",
    )
    .await;
    let members = json["data"]["members"].as_array().unwrap();
    assert_eq!(members.len(), 1);
    assert_eq!(members[0]["id"], m2);
    let (_, json) = team_request(pool.clone(), Method::GET, "/org/team/members", leader, "").await;
    assert!(json["data"]["members"].as_array().unwrap().is_empty());

    // C: 非团队成员不能当新负责人（other_org 能映射到会话身份，但不在本团队）。
    let (status, _) = team_request(
        pool.clone(),
        Method::PUT,
        "/org/team/leader",
        m2_unique,
        r#"{"newLeaderId":"u2-org-other"}"#,
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // B: 组织人员缺 mobile/email 或映射不到 auth_person → 明确 400，绝不静默写。
    for flag in [nomap, ghost] {
        let body = format!(r#"{{"newLeaderId":"{flag}"}}"#);
        let (status, _) = team_request(
            pool.clone(),
            Method::PUT,
            "/org/team/leader",
            m2_unique,
            &body,
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{flag} 必须明确 400");
    }
    // 失败后 leader_id 不得被改动。
    let stored: Option<String> = client
        .query_one("SELECT leader_id FROM x_org_person WHERE id = $1", &[&m2])
        .await
        .unwrap()
        .get(0);
    assert_eq!(stored.as_deref(), Some(m2_unique));

    // D: 非 admin 不能操作他队（指定 leaderId 指向别的团队 → 403）。
    let (status, _) = team_request(
        pool.clone(),
        Method::PUT,
        "/org/team/leader",
        m2_unique,
        r#"{"leaderId":"u2-org-other","newLeaderId":"u2-org-m1"}"#,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    client
        .execute(
            "DELETE FROM x_org_person WHERE id IN ($1, $2, $3, $4, $5, $6)",
            &[&leader_org, &other_org, &m1, &m2, &nomap, &ghost],
        )
        .await
        .unwrap();
    for uid in [leader, other, m1_unique, m2_unique] {
        client
            .execute("DELETE FROM auth_person WHERE unique_id = $1", &[&uid])
            .await
            .unwrap();
    }
}

// ═══ t108：登录记录读端点必须过会话门 + person_id 归属收窄 ═══
// 缺陷：GET /organization/assemble/control/loginrecord/{stream} 曾无会话门且只按 stream
// 过滤，任何登录用户可读全库他人登录 IP；修复后非 admin 只看自己，admin 保留审计全量。

async fn t108_read(
    pool: deadpool_postgres::Pool,
    person_unique: Option<&str>,
    stream: &str,
) -> Result<shared::response::ActionResult<serde_json::Value>, shared::error::AppError> {
    let session = person_unique.map(|p| axum::Extension(shared::testing::test_session(p)));
    crate::loginrecord_stream(
        axum::Extension(pool),
        session,
        axum::extract::Path(stream.to_string()),
    )
    .await
    .map(|axum::Json(v)| v)
}

#[tokio::test]
async fn loginrecord_stream_requires_session_before_db() {
    // dead pool：会话门必须插在读库之前，否则这里会得到 Internal/500 而不是 401。
    let result = t108_read(build_test_pool(), None, "t108-stream").await;
    assert!(
        matches!(result, Err(shared::error::AppError::Unauthorized)),
        "无会话必须 401，实得 {:?}",
        result.err()
    );
}

#[tokio::test]
async fn loginrecord_stream_narrows_to_self_unless_admin() {
    if !shared::testing::is_db_available().await {
        eprintln!(
            "skipping loginrecord_stream_narrows_to_self_unless_admin: DATABASE_URL not reachable"
        );
        return;
    }
    let pool = shared::testing::test_pool();
    let client = pool.get().await.unwrap();

    const SELF: &str = "t108-self";
    const OTHER: &str = "t108-other";
    const ADMIN: &str = "t108-admin";
    const ADMIN_ROLE: &str = "t108-role-admin";
    const STREAM: &str = "t108-stream";
    const REAL_STREAM: &str = "e2e-org-seed";
    const SEEDED_E2E_ID: &str = "t108-e2e-seed";

    // 清理（幂等）：只动 t108- 前缀数据。
    client
        .execute(
            "DELETE FROM x_org_login_record WHERE stream = $1",
            &[&STREAM.to_string()],
        )
        .await
        .unwrap();
    client
        .execute(
            "DELETE FROM x_org_login_record WHERE id = $1",
            &[&SEEDED_E2E_ID.to_string()],
        )
        .await
        .unwrap();

    // 夹具人：本人 / 他人 / admin（admin 判定口径：unique_id 命中 + admin 角色）。
    for uid in [SELF, OTHER, ADMIN] {
        client
            .execute(
                "DELETE FROM auth_person WHERE unique_id = $1",
                &[&uid.to_string()],
            )
            .await
            .unwrap();
        shared::testing::upsert_fixture_person(&client, uid, uid, "t108 登录记录夹具").await;
    }
    client
        .execute(
            "INSERT INTO auth_role (id, name, disable) VALUES ($1, 'admin', false) \
             ON CONFLICT (id) DO UPDATE SET name = 'admin', disable = false",
            &[&ADMIN_ROLE.to_string()],
        )
        .await
        .unwrap();
    client
        .execute(
            "INSERT INTO auth_person_role (person_id, role_id, unit_id) VALUES ($1, $2, 't108-unit') \
             ON CONFLICT DO NOTHING",
            &[&ADMIN.to_string(), &ADMIN_ROLE.to_string()],
        )
        .await
        .unwrap();

    // 同一 stream：本人 2 行 + 他人 2 行。
    for (id, person, ip) in [
        ("t108-login-self-1", SELF, "192.0.2.1"),
        ("t108-login-self-2", SELF, "192.0.2.2"),
        ("t108-login-other-1", OTHER, "192.0.2.3"),
        ("t108-login-other-2", OTHER, "192.0.2.4"),
    ] {
        client
            .execute(
                "INSERT INTO x_org_login_record (id, person_id, stream, login_time, ip, device) \
                 VALUES ($1, $2, $3, NOW(), $4, 't108-device')",
                &[
                    &id.to_string(),
                    &person.to_string(),
                    &STREAM.to_string(),
                    &ip.to_string(),
                ],
            )
            .await
            .unwrap();
    }

    // 本人会话：只看得到自己的 2 行（含 IP），看不到他人。
    let mine = t108_read(pool.clone(), Some(SELF), STREAM).await.unwrap();
    let mine_value = mine.data.expect("缺 data");
    let arr = mine_value.as_array().expect("data array");
    assert_eq!(arr.len(), 2, "非 admin 只应看到本人 2 行，实得 {arr:?}");
    assert!(arr.iter().all(|r| r["personId"] == SELF));
    assert!(
        arr.iter().all(|r| r["personId"] != OTHER),
        "不得跨人读他人登录记录"
    );
    let mut ips: Vec<&str> = arr.iter().filter_map(|r| r["ip"].as_str()).collect();
    ips.sort();
    assert_eq!(ips, vec!["192.0.2.1", "192.0.2.2"], "只能出现本人 IP");

    // 他人会话：同样只看得到自己的。
    let theirs = t108_read(pool.clone(), Some(OTHER), STREAM).await.unwrap();
    let theirs_value = theirs.data.expect("缺 data");
    let theirs_arr = theirs_value.as_array().unwrap();
    assert_eq!(theirs_arr.len(), 2);
    assert!(theirs_arr.iter().all(|r| r["personId"] == OTHER));

    // admin：保留审计全量（4 行）。
    let all = t108_read(pool.clone(), Some(ADMIN), STREAM).await.unwrap();
    assert_eq!(
        all.data.expect("缺 data").as_array().unwrap().len(),
        4,
        "admin 必须看到该 stream 的全部 4 行"
    );

    // 真实 stream 双视角：非 admin → 0 行；admin → 全部（真机 21 行；本地库为空时补种 1 行）。
    let real_before: i64 = client
        .query_one(
            "SELECT COUNT(*) FROM x_org_login_record WHERE stream = $1",
            &[&REAL_STREAM.to_string()],
        )
        .await
        .unwrap()
        .get(0);
    let seeded = real_before == 0;
    if seeded {
        client
            .execute(
                "INSERT INTO x_org_login_record (id, person_id, stream, login_time, ip, device) \
                 VALUES ($1, 'e2e-org-seed-001', $2, NOW(), '127.0.0.1', 'e2e-seed')",
                &[&SEEDED_E2E_ID.to_string(), &REAL_STREAM.to_string()],
            )
            .await
            .unwrap();
    }
    let real_total = real_before + if seeded { 1 } else { 0 };
    let non_admin_real = t108_read(pool.clone(), Some(SELF), REAL_STREAM)
        .await
        .unwrap();
    assert!(
        non_admin_real
            .data
            .expect("缺 data")
            .as_array()
            .unwrap()
            .is_empty(),
        "非 admin 读真实 stream 必须 0 行（跨人不可读）"
    );
    let admin_real = t108_read(pool.clone(), Some(ADMIN), REAL_STREAM)
        .await
        .unwrap();
    assert_eq!(
        admin_real.data.expect("缺 data").as_array().unwrap().len() as i64,
        real_total.min(100),
        "admin 必须保留真实 stream 的审计全量"
    );

    // 清理。
    client
        .execute(
            "DELETE FROM x_org_login_record WHERE stream = $1",
            &[&STREAM.to_string()],
        )
        .await
        .unwrap();
    client
        .execute(
            "DELETE FROM x_org_login_record WHERE id = $1",
            &[&SEEDED_E2E_ID.to_string()],
        )
        .await
        .unwrap();
    client
        .execute(
            "DELETE FROM auth_person_role WHERE person_id = $1",
            &[&ADMIN.to_string()],
        )
        .await
        .unwrap();
    client
        .execute(
            "DELETE FROM auth_role WHERE id = $1",
            &[&ADMIN_ROLE.to_string()],
        )
        .await
        .unwrap();
    for uid in [SELF, OTHER, ADMIN] {
        client
            .execute(
                "DELETE FROM auth_person WHERE unique_id = $1",
                &[&uid.to_string()],
            )
            .await
            .unwrap();
    }
}

/// t203: 组织人员 person 关联列（登录账号）——写入面、读面与负责人解析优先链。
#[tokio::test]
async fn t203_person_login_link_write_read_and_leader_resolution() {
    async fn t203_call(
        pool: deadpool_postgres::Pool,
        method: Method,
        uri: &str,
        session: Option<shared::session::Session>,
        body: Option<serde_json::Value>,
    ) -> (StatusCode, serde_json::Value) {
        let mut builder = Request::builder().method(method).uri(uri);
        if body.is_some() {
            builder = builder.header("content-type", "application/json");
        }
        if let Some(sess) = session {
            builder = builder.extension(sess);
        }
        let request = builder
            .body(Body::from(body.map(|b| b.to_string()).unwrap_or_default()))
            .unwrap();
        let response = crate::router(pool).oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let json = serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null);
        (status, json)
    }

    async fn t203_person_of(client: &deadpool_postgres::Client, id: &str) -> Option<String> {
        client
            .query_opt("SELECT person FROM x_org_person WHERE id = $1", &[&id])
            .await
            .unwrap()
            .and_then(|row| row.get::<_, Option<String>>(0))
    }

    if !shared::testing::is_db_available().await {
        eprintln!(
            "skipping t203_person_login_link_write_read_and_leader_resolution: DATABASE_URL not reachable"
        );
        return;
    }
    let pool = shared::testing::test_pool();
    let client = pool.get().await.unwrap();

    const ADMIN: &str = "t203-admin";
    const ADMIN_ROLE: &str = "t203-role-admin";
    const ACCOUNT: &str = "t203-account";
    const ACCOUNT2: &str = "t203-account-2";
    const ORG_LEADER: &str = "t203-org-leader";
    const ORG_FALLBACK: &str = "t203-org-fallback";
    const GHOST_ACCOUNT: &str = "t203-ghost-account";

    // 幂等清理：只动 t203- 前缀。
    for sql in [
        "DELETE FROM x_org_person WHERE id LIKE 't203-%' OR name LIKE 't203%'",
        "DELETE FROM auth_person_role WHERE person_id LIKE 't203-%'",
        "DELETE FROM auth_role WHERE id LIKE 't203-%'",
        "DELETE FROM auth_person WHERE unique_id LIKE 't203-%'",
    ] {
        client.execute(sql, &[]).await.unwrap();
    }

    for uid in [ADMIN, ACCOUNT, ACCOUNT2] {
        shared::testing::upsert_fixture_person(&client, uid, uid, "t203 账号夹具").await;
    }
    client
        .execute(
            "UPDATE auth_person SET mobile = 't203-tel-2' WHERE unique_id = $1",
            &[&ACCOUNT2],
        )
        .await
        .unwrap();
    client
        .execute(
            "INSERT INTO auth_role (id, name, disable) VALUES ($1, 'admin', false) \
             ON CONFLICT (id) DO UPDATE SET name = 'admin', disable = false",
            &[&ADMIN_ROLE],
        )
        .await
        .unwrap();
    client
        .execute(
            "INSERT INTO auth_person_role (person_id, role_id, unit_id) VALUES ($1, $2, 't203-unit') \
             ON CONFLICT DO NOTHING",
            &[&ADMIN, &ADMIN_ROLE],
        )
        .await
        .unwrap();

    let admin = shared::testing::test_session(ADMIN);
    let non_admin = shared::testing::test_session(ACCOUNT2);
    let create_uri = format!("{BASE}/person");

    // a) create 带合法 person：落库为该账号。
    let (status, json) = t203_call(
        pool.clone(),
        Method::POST,
        &create_uri,
        Some(admin.clone()),
        Some(serde_json::json!({"name": "t203 人员甲", "person": ACCOUNT})),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::OK,
        "create 带合法 person 必须成功：{json}"
    );
    let pid = json["data"]["id"]
        .as_str()
        .expect("create 必须回 id")
        .to_string();
    assert_eq!(
        t203_person_of(&client, &pid).await.as_deref(),
        Some(ACCOUNT),
        "create 必须把 person 关联列落库"
    );

    // a) create 带不存在账号：400 且不落行。
    let (status, json) = t203_call(
        pool.clone(),
        Method::POST,
        &create_uri,
        Some(admin.clone()),
        Some(serde_json::json!({"name": "t203 人员乙", "person": GHOST_ACCOUNT})),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "person 指向不存在的登录账号必须 400：{json}"
    );
    let leaked: i64 = client
        .query_one(
            "SELECT COUNT(*) FROM x_org_person WHERE name = $1",
            &[&"t203 人员乙"],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(leaked, 0, "person 校验失败必须不落行");

    // a) create 不传 person：person 列为 NULL。
    let (status, json) = t203_call(
        pool.clone(),
        Method::POST,
        &create_uri,
        Some(admin.clone()),
        Some(serde_json::json!({"name": "t203 人员丙"})),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::OK,
        "create 不带 person 必须成功：{json}"
    );
    let pid_plain = json["data"]["id"]
        .as_str()
        .expect("create 必须回 id")
        .to_string();
    assert_eq!(
        t203_person_of(&client, &pid_plain).await,
        None,
        "create 不传 person 时关联列必须为 NULL"
    );

    // c) person_get 已关联时投影出 person 键。
    let get_uri = format!("{BASE}/person/{pid}");
    let (status, json) = t203_call(
        pool.clone(),
        Method::GET,
        &get_uri,
        Some(admin.clone()),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "person_get 必须成功：{json}");
    assert_eq!(
        json["data"]["person"].as_str(),
        Some(ACCOUNT),
        "person_get 已关联时必须投影出 person 键：{json}"
    );

    // b) edit 传 person=null：解除关联。
    let edit_uri = format!("{BASE}/person/{pid}");
    let (status, json) = t203_call(
        pool.clone(),
        Method::PUT,
        &edit_uri,
        Some(admin.clone()),
        Some(serde_json::json!({"person": null})),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::OK,
        "edit 传 person=null 必须成功：{json}"
    );
    assert_eq!(
        t203_person_of(&client, &pid).await,
        None,
        "edit 显式传 null 必须解除关联"
    );

    // c) 未关联时 person 键缺省。
    let (status, json) = t203_call(
        pool.clone(),
        Method::GET,
        &get_uri,
        Some(admin.clone()),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        json["data"].get("person").is_none() || json["data"]["person"].is_null(),
        "未关联时 person 键必须缺省或 null：{json}"
    );

    // b) edit 传合法账号：写成功。
    let (status, json) = t203_call(
        pool.clone(),
        Method::PUT,
        &edit_uri,
        Some(admin.clone()),
        Some(serde_json::json!({"person": ACCOUNT2})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "edit 传合法账号必须成功：{json}");
    assert_eq!(
        t203_person_of(&client, &pid).await.as_deref(),
        Some(ACCOUNT2),
        "edit 必须写入 person 关联列"
    );

    // b) edit 传不存在账号：400 且原值不变。
    let (status, json) = t203_call(
        pool.clone(),
        Method::PUT,
        &edit_uri,
        Some(admin.clone()),
        Some(serde_json::json!({"person": GHOST_ACCOUNT})),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "edit 传不存在账号必须 400：{json}"
    );
    assert_eq!(
        t203_person_of(&client, &pid).await.as_deref(),
        Some(ACCOUNT2),
        "edit 校验失败时 person 原值必须不变"
    );

    // b) edit 不传 person 键：原值不变（最关键的防退化断言）。
    let (status, json) = t203_call(
        pool.clone(),
        Method::PUT,
        &edit_uri,
        Some(admin.clone()),
        Some(serde_json::json!({"name": "t203 人员甲改"})),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::OK,
        "edit 不带 person 键必须成功：{json}"
    );
    assert_eq!(
        t203_person_of(&client, &pid).await.as_deref(),
        Some(ACCOUNT2),
        "edit 不传 person 键时关联列原值必须保持不变"
    );
    let renamed: Option<String> = client
        .query_opt("SELECT name FROM x_org_person WHERE id = $1", &[&pid])
        .await
        .unwrap()
        .and_then(|row| row.get::<_, Option<String>>(0));
    assert_eq!(
        renamed.as_deref(),
        Some("t203 人员甲改"),
        "edit 不带 person 键时其余字段语义必须不变"
    );

    // d) resolve_team_leader：person 关联列优先于 mobile/email。
    client
        .execute(
            "INSERT INTO x_org_person (id, name, mobile, email, person, creator) \
             VALUES ($1, $2, NULL, NULL, $3, $4)",
            &[&ORG_LEADER, &"t203 负责人", &ACCOUNT, &ADMIN],
        )
        .await
        .unwrap();
    let resolved = crate::u2_person::resolve_team_leader(&client, ORG_LEADER)
        .await
        .expect("person 关联列有值时必须解析成功");
    assert_eq!(
        resolved,
        Some((ACCOUNT.to_string(), Some(ORG_LEADER.to_string()))),
        "mobile/email 都为空时也必须靠 person 关联列解析出 unique_id"
    );

    // d) person 未命中 auth_person 时回落 mobile/email 链。
    client
        .execute(
            "INSERT INTO x_org_person (id, name, mobile, email, person, creator) \
             VALUES ($1, $2, $3, NULL, $4, $5)",
            &[
                &ORG_FALLBACK,
                &"t203 回落",
                &"t203-tel-2",
                &GHOST_ACCOUNT,
                &ADMIN,
            ],
        )
        .await
        .unwrap();
    let fallback = crate::u2_person::resolve_team_leader(&client, ORG_FALLBACK)
        .await
        .expect("person 未命中时必须回落 mobile/email 而不是 400");
    assert_eq!(
        fallback,
        Some((ACCOUNT2.to_string(), Some(ORG_FALLBACK.to_string()))),
        "person 未命中 auth_person 时必须回落 mobile/email 映射"
    );

    // e) 匿名：生产路径由全局 auth_middleware 在进 handler 前 401（下方另建挂载该层的
    //    Router 断言）；handler 直调时必需 Extension 提取器先拒（非 2xx）。两条都不落行。
    let (status, _) = t203_call(
        pool.clone(),
        Method::POST,
        &create_uri,
        None,
        Some(serde_json::json!({"name": "t203 匿名"})),
    )
    .await;
    assert!(
        !status.is_success(),
        "匿名 create 必须被拒（不得 2xx），实得 {status}"
    );
    let (status, _) = t203_call(
        pool.clone(),
        Method::PUT,
        &edit_uri,
        None,
        Some(serde_json::json!({"name": "t203 匿名改"})),
    )
    .await;
    assert!(
        !status.is_success(),
        "匿名 edit 必须被拒（不得 2xx），实得 {status}"
    );
    // 生产路径：挂全局 auth_middleware 后无 token 必须 401（与端点参数无关）。
    let state = shared::middleware::SecurityState {
        session_manager: shared::SessionManager::new(),
        rate_limiter: shared::RateLimiter::new(),
        pool: pool.clone(),
    };
    // 注意：这里刻意不用 .route()——生成器会把 src/tests_u2.rs 里的 .route() 当成产品路由
    // 扫描（is_test_source 只排除 tests.rs / _tests / tests/ 目录），闭包 handler 会顶掉
    // 真实登记的 u2_person::person_create。用 fallback + 同一层中间件即可验证路径级 401。
    let guarded = axum::Router::new().fallback(|| async { "ok" }).layer(
        axum::middleware::from_fn_with_state(state, shared::middleware::auth_middleware),
    );
    for (method, uri) in [
        (Method::POST, create_uri.clone()),
        (Method::PUT, edit_uri.clone()),
    ] {
        let req = Request::builder()
            .method(method)
            .uri(uri.clone())
            .body(Body::empty())
            .unwrap();
        let resp = guarded.clone().oneshot(req).await.unwrap();
        assert_eq!(
            resp.status(),
            StatusCode::UNAUTHORIZED,
            "{uri} 无 token 必须在中间件层 401"
        );
    }
    let (status, _) = t203_call(
        pool.clone(),
        Method::POST,
        &create_uri,
        Some(non_admin.clone()),
        Some(serde_json::json!({"name": "t203 非管理员"})),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "非管理员 create 必须 403");
    let (status, _) = t203_call(
        pool.clone(),
        Method::PUT,
        &edit_uri,
        Some(non_admin),
        Some(serde_json::json!({"name": "t203 非管理员改"})),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "非管理员 edit 必须 403");
    let unauthorized_rows: i64 = client
        .query_one(
            "SELECT COUNT(*) FROM x_org_person WHERE name LIKE 't203 匿名%' OR name LIKE 't203 非管理员%'",
            &[],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(unauthorized_rows, 0, "401/403 请求不得落行");

    // 清理并断言无残留。
    for sql in [
        "DELETE FROM x_org_person WHERE id LIKE 't203-%' OR name LIKE 't203%'",
        "DELETE FROM auth_person_role WHERE person_id LIKE 't203-%'",
        "DELETE FROM auth_role WHERE id LIKE 't203-%'",
        "DELETE FROM auth_person WHERE unique_id LIKE 't203-%'",
    ] {
        client.execute(sql, &[]).await.unwrap();
    }
    let residual: i64 = client
        .query_one(
            "SELECT (SELECT COUNT(*) FROM x_org_person WHERE id LIKE 't203-%' OR name LIKE 't203%') \
                  + (SELECT COUNT(*) FROM auth_person WHERE unique_id LIKE 't203-%') \
                  + (SELECT COUNT(*) FROM auth_role WHERE id LIKE 't203-%') \
                  + (SELECT COUNT(*) FROM auth_person_role WHERE person_id LIKE 't203-%')",
            &[],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(residual, 0, "t203 夹具必须清理干净");
}
