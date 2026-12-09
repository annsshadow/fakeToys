// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! 门户只读页面端点测试：
//!   1. 无会话 → 401（路由已注册且动词正确，≠404/405）；
//!   2. 空 / 超长路径段 → 400（访问 DB 之前）；
//!   3. 有会话 + mock pool → 503（证明过门后到达 DB 访问）；
//!   4. 真库端到端：列表 / 详情 / 移动视图 / flag+portal 视图，缺失 404，
//!      软删后不可见，并清理夹具。

use axum::body::Body;
use axum::http::{Request, StatusCode};
use serde_json::Value;
use shared::session::Session;
use shared::testing::{is_db_available, mock_pool, test_pool, test_session};
use tower::ServiceExt;

fn session(person: &str) -> Session {
    test_session(person)
}

async fn request(
    app: axum::Router,
    uri: &str,
    session: Option<Session>,
) -> (StatusCode, Option<Value>) {
    let mut builder = Request::builder().method("GET").uri(uri);
    if let Some(s) = session {
        builder = builder.extension(s);
    }
    let resp = app
        .oneshot(builder.body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = resp.status();
    let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
        .await
        .unwrap();
    let value = if bytes.is_empty() {
        None
    } else {
        serde_json::from_slice(&bytes).ok()
    };
    (status, value)
}

const ROUTES: [&str; 4] = [
    "/portal/assemble/surface/page/list/portal/p-1",
    "/portal/assemble/surface/page/v2/page-1",
    "/portal/assemble/surface/page/v2/page-1/mobile",
    "/portal/assemble/surface/page/v2/flag-1/portal/portal-1",
];

#[tokio::test]
async fn portal_page_routes_require_session() {
    let app = crate::router(mock_pool());
    for uri in ROUTES {
        let (status, _) = request(app.clone(), uri, None).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{uri} 应先过会话门");
    }
}

#[tokio::test]
async fn portal_page_validates_before_db() {
    let app = crate::router(mock_pool());
    let long = "x".repeat(201);
    let cases = [
        "/portal/assemble/surface/page/list/portal/%20".to_string(),
        format!("/portal/assemble/surface/page/list/portal/{long}"),
        format!("/portal/assemble/surface/page/v2/{long}"),
        format!("/portal/assemble/surface/page/v2/{long}/mobile"),
        format!("/portal/assemble/surface/page/v2/{long}/portal/p-1"),
        format!("/portal/assemble/surface/page/v2/flag-1/portal/{long}"),
    ];
    for uri in cases {
        let (status, _) = request(app.clone(), &uri, Some(session("alice"))).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{uri} 应在访问 DB 前 400");
    }
}

#[tokio::test]
async fn portal_page_with_session_reaches_db() {
    let app = crate::router(mock_pool());
    for uri in ROUTES {
        let (status, _) = request(app.clone(), uri, Some(session("alice"))).await;
        assert_eq!(
            status,
            StatusCode::SERVICE_UNAVAILABLE,
            "{uri} 过门后应到达 DB 访问（mock pool → 503，而非 404）"
        );
    }
}

#[tokio::test]
async fn portal_page_real_db_lifecycle() {
    if !is_db_available().await {
        return;
    }
    let page_id = "t12-portal-page";
    let portal_id = "t12-portal";
    let flag = "t12-page-flag";
    let portal_flag = "t12-portal-flag";
    let pool = test_pool();
    let client = pool.get().await.unwrap();
    client
        .execute("DELETE FROM x_portal_page WHERE id = $1", &[&page_id])
        .await
        .unwrap();
    client
        .execute(
            "INSERT INTO x_portal_page \
             (id, portal_id, name, content, status, category, creator, mobile_content, flag, portal_flag, create_time) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, NOW())",
            &[
                &page_id,
                &portal_id,
                &"T12 门户页面",
                &"<div>desktop</div>",
                &"published",
                &"t12",
                &"alice",
                &"<div>mobile</div>",
                &flag,
                &portal_flag,
            ],
        )
        .await
        .unwrap();
    drop(client);

    let app = crate::router(test_pool());
    let (status, body) = request(
        app.clone(),
        &format!("/portal/assemble/surface/page/list/portal/{portal_id}"),
        Some(session("alice")),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        body.as_ref()
            .and_then(|b| b.get("data"))
            .and_then(|d| d.as_array())
            .map(|rows| rows
                .iter()
                .any(|r| r.get("id").and_then(|v| v.as_str()) == Some(page_id)))
            .unwrap_or(false),
        "列表必须包含夹具页面"
    );

    let (status, body) = request(
        app.clone(),
        &format!("/portal/assemble/surface/page/v2/{page_id}"),
        Some(session("alice")),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body.as_ref()
            .and_then(|b| b.pointer("/data/content"))
            .and_then(|v| v.as_str()),
        Some("<div>desktop</div>")
    );

    let (status, body) = request(
        app.clone(),
        &format!("/portal/assemble/surface/page/v2/{page_id}/mobile"),
        Some(session("alice")),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body.as_ref()
            .and_then(|b| b.pointer("/data/content"))
            .and_then(|v| v.as_str()),
        Some("<div>mobile</div>"),
        "移动视图必须返回 mobile_content"
    );

    let (status, _) = request(
        app.clone(),
        &format!("/portal/assemble/surface/page/v2/{flag}/portal/{portal_flag}"),
        Some(session("alice")),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let (status, _) = request(
        app.clone(),
        "/portal/assemble/surface/page/v2/t12-no-such-page",
        Some(session("alice")),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // 软删后列表与详情都不可见。
    let client = test_pool().get().await.unwrap();
    client
        .execute(
            "UPDATE x_portal_page SET deleted_at = NOW() WHERE id = $1",
            &[&page_id],
        )
        .await
        .unwrap();
    drop(client);
    let (status, body) = request(
        app.clone(),
        &format!("/portal/assemble/surface/page/list/portal/{portal_id}"),
        Some(session("alice")),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        !body
            .as_ref()
            .and_then(|b| b.get("data"))
            .and_then(|d| d.as_array())
            .map(|rows| rows
                .iter()
                .any(|r| r.get("id").and_then(|v| v.as_str()) == Some(page_id)))
            .unwrap_or(false),
        "软删页面不得出现在列表"
    );
    let (status, _) = request(
        app,
        &format!("/portal/assemble/surface/page/v2/{page_id}"),
        Some(session("alice")),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let client = test_pool().get().await.unwrap();
    client
        .execute("DELETE FROM x_portal_page WHERE id = $1", &[&page_id])
        .await
        .unwrap();
}
