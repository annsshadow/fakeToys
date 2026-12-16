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

async fn status_of(app: axum::Router, method: Method, uri: &str, body: Option<&str>) -> StatusCode {
    let mut builder = Request::builder().uri(uri).method(method);
    if body.is_some() {
        builder = builder.header("content-type", "application/json");
    }
    app.oneshot(
        builder
            .body(
                body.map(|b| Body::from(b.to_string()))
                    .unwrap_or_else(Body::empty),
            )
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
        crate::handlers::collect::u4_require_collect_owner(&pool, &session, Some(" alice "), None)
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
    assert!(
        !body["data"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["id"] == "t8-collect-alice")
    );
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

async fn post_json(app: axum::Router, uri: &str, body: &str) -> (StatusCode, Value) {
    let response = app
        .oneshot(
            Request::builder()
                .uri(uri)
                .method(Method::POST)
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), 1 << 20)
        .await
        .unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

#[tokio::test]
async fn collect_create_requires_session_and_params() {
    let pool = shared::testing::mock_pool();
    let ok_body = r#"{"title":"t48","url":"https://example.invalid/t48"}"#;
    assert_eq!(
        post_json(app(pool.clone()), "/program/collect", ok_body)
            .await
            .0,
        StatusCode::UNAUTHORIZED
    );
    // 参数校验先于取库（mock_pool 也能拿到确定性 400）。
    for bad in [
        r#"{"url":"https://example.invalid/t48"}"#,
        r#"{"title":"t48"}"#,
        r#"{"title":"  ","url":"https://example.invalid/t48"}"#,
        r#"{"title":"t48","url":""}"#,
    ] {
        assert_eq!(
            post_json(with_session(pool.clone(), "alice"), "/program/collect", bad)
                .await
                .0,
            StatusCode::BAD_REQUEST,
            "{bad}"
        );
    }
    let long_title = format!(
        r#"{{"title":"{}","url":"https://example.invalid/t48"}}"#,
        "x".repeat(501)
    );
    assert_eq!(
        post_json(
            with_session(pool.clone(), "alice"),
            "/program/collect",
            &long_title
        )
        .await
        .0,
        StatusCode::BAD_REQUEST
    );
    let long_url = format!(r#"{{"title":"t48","url":"{}"}}"#, "x".repeat(2001));
    assert_eq!(
        post_json(with_session(pool, "alice"), "/program/collect", &long_url)
            .await
            .0,
        StatusCode::BAD_REQUEST
    );
}

#[tokio::test]
async fn collect_create_lifecycle_with_real_db() {
    if !shared::testing::is_db_available().await {
        eprintln!("skip: PostgreSQL 不可用");
        return;
    }
    let pool = shared::testing::test_pool();
    let client = pool.get().await.expect("test pool");
    // 只清理本测试自己的 t48-collect-% 夹具。不要碰 t8-collect-% 前缀：那是
    // collect_list_and_delete_lifecycle_with_real_db 的专属夹具，两个带库测试在
    // 同一二进制里并行跑、共享同一张表，删它会让对方的 "alice row visible" 失败。
    client
        .execute(
            "DELETE FROM x_program_collect WHERE person_id LIKE 't48-collect-%' OR creator_person LIKE 't48-collect-%'",
            &[],
        )
        .await
        .unwrap();
    drop(client);

    let url = "https://example.invalid/t48-article";
    let alice = "t48-collect-alice";
    let bob = "t48-collect-bob";

    // 正常创建：created=true，字段按会话真实写入。
    let (status, body) = post_json(
        with_session(pool.clone(), alice),
        "/program/collect",
        &format!(r#"{{"title":"t48 收藏","url":"{url}"}}"#),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["type"], "success");
    assert_eq!(body["data"]["created"], true);
    assert_eq!(body["data"]["title"], "t48 收藏");
    assert_eq!(body["data"]["url"], url);
    assert_eq!(body["data"]["personId"], alice);
    assert_eq!(body["data"]["person_id"], alice);
    assert_eq!(body["data"]["creatorPerson"], alice);
    assert!(body["data"]["orderNumber"].as_i64().unwrap_or(0) >= 1);
    let created_id = body["data"]["id"].as_str().unwrap().to_string();
    assert!(!created_id.is_empty());
    assert!(
        body["data"]["createTime"]
            .as_str()
            .unwrap_or_default()
            .len()
            >= 19
    );

    // 读写闭环：列表能读到刚创建的行。
    let list = json_of(with_session(pool.clone(), alice), "/program/collect/list").await;
    assert!(
        list["data"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["id"] == created_id.as_str())
    );

    // 同 person+url 再创建：created=false，返回既有行，表里仍只有 1 行。
    let (status, again) = post_json(
        with_session(pool.clone(), alice),
        "/program/collect",
        &format!(r#"{{"title":"t48 收藏改名","url":"{url}"}}"#),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(again["data"]["created"], false);
    assert_eq!(again["data"]["id"], created_id.as_str());
    assert_eq!(again["data"]["title"], "t48 收藏");
    let client = pool.get().await.unwrap();
    let n: i64 = client
        .query_one(
            "SELECT COUNT(*) FROM x_program_collect WHERE person_id = $1 AND url = $2 AND deleted_at IS NULL",
            &[&alice, &url],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(n, 1);

    // 他人（同 url）创建的是独立行：bob created=true，alice/bob 的列表互不可见。
    let (status, bob_body) = post_json(
        with_session(pool.clone(), bob),
        "/program/collect",
        &format!(r#"{{"title":"bob 收藏","url":"{url}"}}"#),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(bob_body["data"]["created"], true);
    let bob_id = bob_body["data"]["id"].as_str().unwrap().to_string();
    assert_ne!(bob_id, created_id);
    let alice_list = json_of(with_session(pool.clone(), alice), "/program/collect/list").await;
    assert!(
        !alice_list["data"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["id"] == bob_id.as_str())
    );
    let bob_list = json_of(with_session(pool.clone(), bob), "/program/collect/list").await;
    assert!(
        bob_list["data"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["id"] == bob_id.as_str())
    );

    // 去重只看未删行：软删后可重新创建。
    assert_eq!(
        status_of(
            with_session(pool.clone(), alice),
            Method::DELETE,
            &format!("/program/collect/delete/{created_id}"),
            None
        )
        .await,
        StatusCode::OK
    );
    let (_, recreated) = post_json(
        with_session(pool.clone(), alice),
        "/program/collect",
        &format!(r#"{{"title":"t48 收藏重建","url":"{url}"}}"#),
    )
    .await;
    assert_eq!(recreated["data"]["created"], true);
    assert_ne!(recreated["data"]["id"], created_id.as_str());

    let _ = client
        .execute(
            "DELETE FROM x_program_collect WHERE person_id LIKE 't48-collect-%' OR creator_person LIKE 't48-collect-%'",
            &[],
        )
        .await;
}
