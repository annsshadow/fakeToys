// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! R652: personal_extend get_detail 跨人 PII 身份盲读真修复回归。
//! 真父: handler 验会话后以 _session 丢弃身份, SQL 仅绑路径 id -> 任意登录人可读他人 mobile/email。
//! 修复: 会话 person_unique 与路径 id 不等且非 admin -> Forbidden(403); SQL 口径零改。
//! 直调 pub handler（personal_extend 无 tower 依赖）, Bearer token 由 SessionManager 内存注入, 独占 PG。

use axum::{
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
};
use deadpool_postgres::{Manager, Pool};
use serde_json::Value;
use shared::session::SessionManager;

const ALICE: &str = "r652-alice";
const BOB: &str = "r652-bob";
const ADMIN: &str = "r652-admin";
const ALICE_MOBILE: &str = "R652_ALICE_MOBILE_CANARY";
const BOB_MOBILE: &str = "R652_BOB_MOBILE_CANARY";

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
    c.batch_execute("INSERT INTO auth_person (id, unique_id, name, mobile, email, password_hash, locked) VALUES ('r652-alice','r652-alice','alice','R652_ALICE_MOBILE_CANARY','R652_ALICE_EMAIL_CANARY','x',false),('r652-bob','r652-bob','bob','R652_BOB_MOBILE_CANARY','R652_BOB_EMAIL_CANARY','x',false),('r652-admin','r652-admin','admin','x','x','x',false) ON CONFLICT (id) DO NOTHING")
        .await.expect("seed persons");
    c.batch_execute("INSERT INTO auth_role (id, name, deleted_at, disable) VALUES ('r652-role','admin',NULL,false) ON CONFLICT (id) DO NOTHING")
        .await.expect("seed role");
    c.batch_execute("INSERT INTO auth_person_role (person_id, role_id, unit_id) VALUES ('r652-admin','r652-role','r652-unit') ON CONFLICT DO NOTHING")
        .await.expect("seed admin role");
}

async fn send(pool: &Pool, actor: Option<&str>, target: &str) -> (StatusCode, Value) {
    let sm = SessionManager::new();
    let token = format!("r652-tok-{}", actor.unwrap_or("anon"));
    if let Some(person) = actor {
        sm.create_session(person.to_string(), token.clone())
            .await
            .expect("create session");
    }
    let mut headers = HeaderMap::new();
    if actor.is_some() {
        headers.insert(
            axum::http::header::AUTHORIZATION,
            format!("Bearer {}", token).parse().expect("bearer header"),
        );
    }
    // 直调 pub handler: 会话/池经 Extension 注入, 与 router 尾部 layer 注入等价。
    let result = personal_extend::personal::get_detail(
        axum::extract::Extension(pool.clone()),
        axum::extract::Extension(sm),
        headers,
        axum::extract::Path(target.to_string()),
    )
    .await;
    let resp = result.into_response();
    let status = resp.status();
    let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
        .await
        .unwrap_or_default();
    let json = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, json)
}

fn field(v: &Value, key: &str) -> Option<String> {
    v.get("data")
        .and_then(|d| d.get(key))
        .and_then(|x| x.as_str())
        .map(String::from)
}

#[tokio::test]
async fn r652_get_detail_cross_person_forbidden() {
    let pool = fresh_scratch("r652_owner_test").await;
    seed(&pool).await;
    // alice 会话换 id=bob: 真父 200 泄露 BOB_MOBILE; 修复后必须 403 且无 PII。
    let (s, b) = send(&pool, Some(ALICE), BOB).await;
    assert_eq!(
        StatusCode::FORBIDDEN,
        s,
        "alice 读 bob 必须 403, body={}",
        b
    );
    assert!(field(&b, "mobile").is_none(), "跨人不得回显他人 mobile");
    assert!(field(&b, "email").is_none(), "跨人不得回显他人 email");
    assert!(
        field(&b, "unique_id").is_none(),
        "跨人不得回显他人 unique_id"
    );
}

#[tokio::test]
async fn r652_get_detail_owner_gate_other_arms() {
    let pool = fresh_scratch("r652_owner_test_2").await;
    seed(&pool).await;
    // 本人读自己 200 且 PII 正确。
    let (s, b) = send(&pool, Some(ALICE), ALICE).await;
    assert_eq!(StatusCode::OK, s, "alice 读本人应 200");
    assert_eq!(
        Some(ALICE_MOBILE.to_string()),
        field(&b, "mobile"),
        "本人 mobile 应正确"
    );
    // admin 读他人 200。
    let (s, b) = send(&pool, Some(ADMIN), BOB).await;
    assert_eq!(StatusCode::OK, s, "admin 读他人应 200");
    assert_eq!(
        Some(BOB_MOBILE.to_string()),
        field(&b, "mobile"),
        "admin 应见 bob mobile"
    );
    // 匿名无 token 401。
    let (s, _) = send(&pool, None, ALICE).await;
    assert_eq!(StatusCode::UNAUTHORIZED, s, "匿名应 401");
    // 不存在 id (admin 视角) 404。
    let (s, _) = send(&pool, Some(ADMIN), "r652-no-such-person").await;
    assert_eq!(StatusCode::NOT_FOUND, s, "不存在 id 应 404");
}

#[test]
fn r652_get_detail_source_guard() {
    let src = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/personal.rs"))
        .expect("read src/personal.rs");
    let sig = "pub async fn get_detail(";
    let start = src.find(sig).expect("target handler exists");
    let rest = &src[start + sig.len()..];
    let end = rest.find("pub async fn").unwrap_or(rest.len());
    let body = &rest[..end];
    assert!(!body.contains("let _session"), "不得丢弃会话身份");
    assert!(
        body.contains("person_unique != id"),
        "身份门须比对会话身份与路径 id"
    );
    assert!(body.contains("is_admin"), "admin 须放行");
    assert!(body.contains("AppError::Forbidden"), "跨人须 403");
}
