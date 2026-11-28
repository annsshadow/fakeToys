// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! R653a: ai crate conversation_list 身份盲读真修复回归。
//! 真父: handler 无 session 提取、SQL 全表 SELECT 无 WHERE 归属谓词 -> 任意登录人可读全表
//!       x_ai_conversation（含他人 title/user_id）。
//! 修复: handler 加 Option<Extension<Session>> + 前置 Unauthorized；非 admin 读口径加
//!       WHERE user_id = $1（本人），admin 保留全表。路由零改。
//! 通过 router oneshot 调用，契约在修复前后两签名下均可编译（真父 RED 为断言失败而非编译失败）。

use axum::{
    body::Body,
    extract::Extension,
    http::{Request, StatusCode},
};
use deadpool_postgres::{Manager, Pool};
use serde_json::Value;
use shared::testing::test_session;
use tower::ServiceExt;

const ALICE: &str = "r653a-alice";
const BOB: &str = "r653a-bob";
const ADMIN: &str = "r653a-admin";
const BOB_TITLE: &str = "R653A_BOB_PRIVATE_TITLE";
const ALICE_TITLE: &str = "R653A_ALICE_PRIVATE_TITLE";
const ADMIN_TITLE: &str = "R653A_ADMIN_PRIVATE_TITLE";

fn pg_pool_to(dbname: &str) -> Pool {
    let url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://postgres@localhost:5432/postgres".into());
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

async fn seed(pool: &Pool) {
    let c = pool.get().await.expect("seed conn");
    c.batch_execute(
        "INSERT INTO auth_person (id, unique_id, name, password_hash) VALUES ('r653a-alice','r653a-alice','alice','x'),('r653a-bob','r653a-bob','bob','x'),('r653a-admin','r653a-admin','admin','x') ON CONFLICT (id) DO NOTHING",
    )
    .await
    .expect("seed persons");
    c.batch_execute(
        "INSERT INTO auth_role (id, name, deleted_at, disable) VALUES ('r653a-role','admin',NULL,false) ON CONFLICT (id) DO NOTHING",
    )
    .await
    .expect("seed role");
    c.batch_execute(
        "INSERT INTO auth_person_role (person_id, role_id, unit_id) VALUES ('r653a-admin','r653a-role','r653a-unit') ON CONFLICT DO NOTHING",
    )
    .await
    .expect("seed admin role");
    c.batch_execute(
        "INSERT INTO x_ai_conversation (id, title, user_id, create_time) VALUES ('r653a-bob-conv','R653A_BOB_PRIVATE_TITLE','r653a-bob',NULL),('r653a-alice-conv','R653A_ALICE_PRIVATE_TITLE','r653a-alice',NULL),('r653a-admin-conv','R653A_ADMIN_PRIVATE_TITLE','r653a-admin',NULL) ON CONFLICT (id) DO NOTHING",
    )
    .await
    .expect("seed conversations");
}

async fn send(pool: &Pool, actor: Option<&str>) -> (StatusCode, Value) {
    let mut app = ai::router(pool.clone());
    if let Some(person) = actor {
        app = app.layer(Extension(test_session(person)));
    }
    let req = Request::builder()
        .uri("/api/ai/conversation/list")
        .method("GET")
        .body(Body::empty())
        .unwrap();
    let resp = app.oneshot(req).await.unwrap();
    let status = resp.status();
    let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
        .await
        .unwrap_or_default();
    let json = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, json)
}

fn titles(v: &Value) -> Vec<String> {
    v.get("data")
        .and_then(|d| d.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|x| x.get("title").and_then(|t| t.as_str()).map(String::from))
                .collect()
        })
        .unwrap_or_default()
}

fn user_ids(v: &Value) -> Vec<String> {
    v.get("data")
        .and_then(|d| d.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|x| x.get("userId").and_then(|t| t.as_str()).map(String::from))
                .collect()
        })
        .unwrap_or_default()
}

#[tokio::test]
async fn r653a_conversation_list_owner_gate() {
    let pool = fresh_scratch("r653a_list_test").await;
    seed(&pool).await;

    // 反臂：匿名直调（router 无 session 层）应 401（真父无门则 200，判 RED）
    let (anon_status, _) = send(&pool, None).await;
    assert_eq!(StatusCode::UNAUTHORIZED, anon_status, "匿名必须 401");

    // alice 本人视图：仅见本人行，不得见 bob/admin 私有标题与 userId
    let (alice_status, alice_body) = send(&pool, Some(ALICE)).await;
    assert_eq!(StatusCode::OK, alice_status, "alice 本人应 200");
    let a = titles(&alice_body);
    let au = user_ids(&alice_body);
    assert!(a.iter().any(|t| t == ALICE_TITLE), "alice 应见本人行");
    assert!(
        !a.iter().any(|t| t == BOB_TITLE),
        "alice 不得见 bob 私有标题"
    );
    assert!(
        !a.iter().any(|t| t == ADMIN_TITLE),
        "alice 不得见 admin 私有标题"
    );
    assert!(!au.iter().any(|u| u == BOB), "alice 不得见 bob 的 userId");

    // bob 本人视图：仅见本人行
    let (bob_status, bob_body) = send(&pool, Some(BOB)).await;
    assert_eq!(StatusCode::OK, bob_status, "bob 本人应 200");
    let b = titles(&bob_body);
    assert!(b.iter().any(|t| t == BOB_TITLE), "bob 应见本人行");
    assert!(
        !b.iter().any(|t| t == ALICE_TITLE),
        "bob 不得见 alice 私有标题"
    );

    // admin：可见全部三行
    let (admin_status, admin_body) = send(&pool, Some(ADMIN)).await;
    assert_eq!(StatusCode::OK, admin_status, "admin 应 200");
    let m = titles(&admin_body);
    assert!(m.iter().any(|t| t == BOB_TITLE), "admin 应见 bob 行");
    assert!(m.iter().any(|t| t == ALICE_TITLE), "admin 应见 alice 行");
    assert!(m.iter().any(|t| t == ADMIN_TITLE), "admin 应见 admin 行");
}

#[test]
fn r653a_conversation_list_source_guard() {
    let src = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/app.rs"))
        .expect("read src/app.rs");
    let sig = "pub async fn conversation_list(";
    let start = src.find(sig).expect("target handler exists");
    let rest = &src[start + sig.len()..];
    let end = rest.find("pub async fn").unwrap_or(rest.len());
    let body = &rest[..end];
    assert!(
        body.contains("Option<Extension<shared::session::Session>>"),
        "handler 必须提取会话"
    );
    let unauth_pos = body
        .find("AppError::Unauthorized")
        .expect("handler 必须 fail-closed 401");
    let db_pos = body
        .find("shared::db::acquire")
        .expect("handler 必须有 DB 访问");
    assert!(unauth_pos < db_pos, "Unauthorized 门必须在首个 DB 访问前");
    assert!(
        body.contains("WHERE user_id = $1"),
        "非 admin 读口径须含本人归属谓词 WHERE user_id = $1"
    );
    assert!(body.contains("is_admin"), "admin 放行须经 is_admin 判定");
}
