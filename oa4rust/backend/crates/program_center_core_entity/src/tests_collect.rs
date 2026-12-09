// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `/program/collect/*` 契约测试：会话门（401）→ 参数校验（400）→ 取库失败
//! （503）→ 归属门（403）→ 真库生命周期。归属门的 admin 分支复用
//! shared::middleware::is_admin（shared 自带测试），这里断言非 admin 语义。

use axum::body::Body;
use axum::extract::Extension;
use axum::http::{Method, Request, StatusCode};
use deadpool_postgres::Pool;
use serde_json::Value;
use tower::ServiceExt;

fn app(pool: Pool) -> axum::Router {
    crate::program_center_core_entity_router(pool)
}

fn with_session(pool: Pool, person: &str) -> axum::Router {
    app(pool).layer(Extension(shared::testing::test_session(person)))
}

async fn status_of(
    app: axum::Router,
    method: Method,
    uri: &str,
    body: Option<&str>,
) -> StatusCode {
    let mut builder = Request::builder().uri(uri).method(method);
    if body.is_some() {
        builder = builder.header("content-type", "application/json");
    }
    app.oneshot(
        builder
            .body(body.map(|b| Body::from(b.to_string())).unwrap_or_else(Body::empty))
            .unwrap(),
    )
    .await
    .unwrap()
    .status()
}

async fn json_of(app: axum::Router, uri: &str) -> Value {
    let response = app
        .oneshot(
            Request::builder()
                .uri(uri)
                .method(Method::GET)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK, "{uri}");
    let bytes = axum::body::to_bytes(response.into_body(), 1 << 20)
        .await
        .unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

#[tokio::test]
async fn collect_routes_require_session() {
    let pool = shared::testing::mock_pool();
    for (method, uri) in [
        (Method::GET, "/program/collect/list"),
        (Method::DELETE, "/program/collect/delete/any-id"),
    ] {
        assert_eq!(
            status_of(app(pool.clone()), method, uri, None).await,
            StatusCode::UNAUTHORIZED,
            "{uri}"
        );
    }
}

#[tokio::test]
async fn collect_routes_registered_then_db_gate() {
    // 有会话、无库：路由已注册并走到取库门（503 而不是 404/405）。
    let pool = shared::testing::mock_pool();
    for (method, uri) in [
        (Method::GET, "/program/collect/list"),
        (Method::DELETE, "/program/collect/delete/any-id"),
    ] {
        assert_eq!(
            status_of(with_session(pool.clone(), "alice"), method, uri, None).await,
            StatusCode::SERVICE_UNAVAILABLE,
            "{uri}"
        );
    }
}

#[tokio::test]
async fn collect_delete_rejects_blank_id() {
    let pool = shared::testing::mock_pool();
    assert_eq!(
        status_of(
            with_session(pool, "alice"),
            Method::DELETE,
            "/program/collect/delete/%20",
            None
        )
        .await,
        StatusCode::BAD_REQUEST
    );
}

#[tokio::test]
async fn collect_owner_gate_semantics() {
    let pool = shared::testing::mock_pool();
    let session = shared::testing::test_session("Alice");
    // 本人（大小写/空白归一化）与 creator_person 回退均放行。
    assert!(
        crate::handlers::collect::u4_require_collect_owner(
            &pool,
            &session,
            Some(" alice "),
            None
        )
        .await
        .is_ok()
    );
    assert!(
        crate::handlers::collect::u4_require_collect_owner(&pool, &session, None, Some("ALICE"))
            .await
            .is_ok()
    );
    // 他人与空归属 fail-closed（无库时 is_admin=false）。
    for (person_id, creator_person) in [
        (Some("bob"), None),
        (None, Some("bob")),
        (None, None),
        (Some(""), Some(" ")),
    ] {
        assert!(matches!(
            crate::handlers::collect::u4_require_collect_owner(
                &pool,
                &session,
                person_id,
                creator_person
            )
            .await,
            Err(shared::error::AppError::Forbidden)
        ));
    }
}

#[tokio::test]
async fn collect_list_and_delete_lifecycle_with_real_db() {
    if !shared::testing::is_db_available().await {
        eprintln!("skip: PostgreSQL 不可用");
        return;
    }
    let pool = shared::testing::test_pool();
    let client = pool.get().await.expect("test pool");
    client
        .execute(
            "DELETE FROM x_program_collect WHERE id LIKE 't8-collect-%'",
            &[],
        )
        .await
        .unwrap();
    for (id, person, title) in [
        ("t8-collect-alice", "alice", "alice favorite"),
        ("t8-collect-bob", "bob", "bob favorite"),
    ] {
        client
            .execute(
                "INSERT INTO x_program_collect
                   (id, person_id, title, url, creator, creator_person, create_time, update_time, order_number)
                 VALUES ($1, $2, $3, $4, $2, $2, '2026-01-01 00:00:00', '2026-01-01 00:00:00', 1)",
                &[&id, &person, &title, &format!("https://example.invalid/{id}")],
            )
            .await
            .unwrap();
    }
    drop(client);

    // 列表：alice 只看到自己的行，且响应带移动端消费的 id/title/url/personId。
    let body = json_of(with_session(pool.clone(), "alice"), "/program/collect/list").await;
    let rows = body["data"].as_array().expect("data array");
    let alice = rows
        .iter()
        .find(|r| r["id"] == "t8-collect-alice")
        .expect("alice row visible");
    assert_eq!(alice["personId"], "alice");
    assert_eq!(alice["title"], "alice favorite");
    assert!(!rows.iter().any(|r| r["id"] == "t8-collect-bob"));

    // 删除他人收藏：403；不存在的行：404；本人收藏：200。
    assert_eq!(
        status_of(
            with_session(pool.clone(), "alice"),
            Method::DELETE,
            "/program/collect/delete/t8-collect-bob",
            None
        )
        .await,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        status_of(
            with_session(pool.clone(), "alice"),
            Method::DELETE,
            "/program/collect/delete/t8-collect-missing",
            None
        )
        .await,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        status_of(
            with_session(pool.clone(), "alice"),
            Method::DELETE,
            "/program/collect/delete/t8-collect-alice",
            None
        )
        .await,
        StatusCode::OK
    );

    // 软删除后列表不再返回；重复删除按 404。
    let body = json_of(with_session(pool.clone(), "alice"), "/program/collect/list").await;
    assert!(!body["data"]
        .as_array()
        .unwrap()
        .iter()
        .any(|r| r["id"] == "t8-collect-alice"));
    assert_eq!(
        status_of(
            with_session(pool.clone(), "alice"),
            Method::DELETE,
            "/program/collect/delete/t8-collect-alice",
            None
        )
        .await,
        StatusCode::NOT_FOUND
    );

    pool.get()
        .await
        .unwrap()
        .execute(
            "DELETE FROM x_program_collect WHERE id LIKE 't8-collect-%'",
            &[],
        )
        .await
        .unwrap();
}
