// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! t665: message ws 在线人员枚举三端点 Session 门真库契约。
//! RED（修复前）：匿名 GET 三条路由返回 200 且导出 x_message_ws_session.person。
//! GREEN（修复后）：匿名 401 且无 canary，已登录会话 200 可见在线人员。

use axum::{
    Router,
    body::Body,
    extract::Extension,
    http::{Request, StatusCode},
};
use deadpool_postgres::{Manager, Pool};
use message_assemble_communicate::router;
use tower::ServiceExt;

const CANARY: &str = "t665-canary-alice";

fn pg_pool_to(dbname: &str) -> Pool {
    let url = std::env::var("DATABASE_URL").expect("DATABASE_URL required");
    let mut cfg: deadpool_postgres::tokio_postgres::Config = url.parse().expect("DATABASE_URL");
    cfg.dbname(dbname);
    let mgr = Manager::new(cfg, deadpool_postgres::tokio_postgres::NoTls);
    Pool::builder(mgr).max_size(4).build().unwrap()
}

async fn fresh_scratch(dbname: &str) -> Pool {
    let admin = pg_pool_to("postgres");
    let c = admin.get().await.expect("admin conn");
    c.execute(
        &format!("DROP DATABASE IF EXISTS {dbname} WITH (FORCE)"),
        &[],
    )
    .await
    .expect("drop scratch");
    c.execute(&format!("CREATE DATABASE {dbname}"), &[])
        .await
        .expect("create scratch");
    drop(c);
    let pool = pg_pool_to(dbname);
    shared::migrate::run_migrations(&pool)
        .await
        .expect("scratch migration");
    pool
}

async fn call(app: &Router, who: Option<&str>, uri: &str) -> (StatusCode, String) {
    let req = Request::builder()
        .method("GET")
        .uri(uri)
        .body(Body::empty())
        .unwrap();
    let resp = match who {
        Some(p) => {
            app.clone()
                .layer(Extension(shared::testing::test_session(p)))
                .oneshot(req)
                .await
        }
        None => app.clone().oneshot(req).await,
    }
    .expect("oneshot");
    let status = resp.status();
    let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
        .await
        .expect("body");
    (status, String::from_utf8_lossy(&bytes).into_owned())
}

#[tokio::test]
async fn t665_ws_online_person_endpoints_require_session() {
    let pool = fresh_scratch("t665_ws_online_person_test").await;
    let c = pool.get().await.expect("seed conn");
    c.execute(
        "INSERT INTO x_message_ws_session (id, person, node, connected_at, disconnected_at) VALUES ('t665-s1', $1, 'node-1', '2026-12-24', NULL)",
        &[&CANARY],
    )
    .await
    .expect("seed ws session");
    drop(c);
    let app = router(pool.clone());
    let routes = [
        "/message/assemble/communicate/ws/count/person",
        "/message/assemble/communicate/ws/list/person/current/node",
        "/message/assemble/communicate/ws/list/person",
    ];
    let mut observed = Vec::new();
    for uri in routes {
        let (s_anon, b_anon) = call(&app, None, uri).await;
        println!(
            "T665_ANON {uri} status={s_anon} leaked={}",
            b_anon.contains(CANARY)
        );
        let (s_user, b_user) = call(&app, Some("t665-bob"), uri).await;
        println!(
            "T665_USER {uri} status={s_user} has_canary={}",
            b_user.contains(CANARY)
        );
        observed.push((uri, s_anon, b_anon, s_user, b_user));
    }
    for (uri, s_anon, b_anon, s_user, b_user) in observed {
        assert_eq!(s_anon, StatusCode::UNAUTHORIZED, "{uri}: 匿名须 401");
        assert!(!b_anon.contains(CANARY), "{uri}: 匿名不得泄露在线人员");
        assert_eq!(s_user, StatusCode::OK, "{uri}: 已登录会话须 200");
        if uri.contains("/list/") {
            assert!(b_user.contains(CANARY), "{uri}: 已登录可见在线人员");
        }
    }
}
