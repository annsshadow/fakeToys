// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! t210：`x_empower.enabled` 是可空 BOOLEAN（`016_create_x_empower.sql:9`
//! `enabled BOOLEAN DEFAULT true`，DEFAULT 只覆盖省略列的 INSERT），
//! `empower_list_with_person` 却用 `r.get::<_, bool>("enabled")` 解码：
//! 一行显式 NULL 就让 tokio-postgres 的 `Row::get` panic → 500。
//!
//! 本测试在一次性 scratch 库造 enabled IS NULL 的授权行，带会话直调 handler，
//! 断言不 panic 且按未启用（fail-closed false）降级。

use auth::SessionManager;
use axum::extract::{Extension, Path};
use personal::u2::empower_list_with_person;

const SCRATCH_DB: &str = "oa_t210_empower_enabled";
const PERSON: &str = "t210-person@P";
const TOKEN: &str = "t210-token";

fn pool_to(dbname: &str) -> deadpool_postgres::Pool {
    let url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://oa4rust:scratch@localhost:55571/oa4rust_test".into());
    let mut cfg: deadpool_postgres::tokio_postgres::Config =
        url.parse().expect("DATABASE_URL 解析失败");
    cfg.dbname(dbname);
    let mgr = deadpool_postgres::Manager::new(cfg, deadpool_postgres::tokio_postgres::NoTls);
    deadpool_postgres::Pool::builder(mgr)
        .max_size(4)
        .build()
        .unwrap()
}

async fn fresh_scratch() -> deadpool_postgres::Pool {
    let admin = pool_to("postgres");
    let c = admin.get().await.expect("admin 连接");
    c.execute(
        &format!("DROP DATABASE IF EXISTS {SCRATCH_DB} WITH (FORCE)"),
        &[],
    )
    .await
    .expect("drop scratch");
    c.execute(&format!("CREATE DATABASE {SCRATCH_DB}"), &[])
        .await
        .expect("create scratch");
    drop(c);
    let pool = pool_to(SCRATCH_DB);
    shared::migrate::run_migrations(&pool)
        .await
        .expect("scratch 库迁移");
    let c = pool.get().await.expect("scratch 连接");
    // resolve_person_flag 要求 locked = false 且未删除。
    c.execute(
        "INSERT INTO auth_person (id, unique_id, name, password_hash, locked) \
         VALUES ('t210-person', $1, 'probe', 'x', false)",
        &[&PERSON.to_string()],
    )
    .await
    .expect("seed auth_person");
    c.execute(
        "INSERT INTO x_empower (id, from_person, to_person, role_id, enabled) \
         VALUES ('t210-empower', $1, 'to-person', NULL, NULL)",
        &[&PERSON.to_string()],
    )
    .await
    .expect("seed enabled IS NULL");
    pool
}

async fn drop_scratch() {
    if let Ok(c) = pool_to("postgres").get().await {
        let _ = c
            .execute(
                &format!("DROP DATABASE IF EXISTS {SCRATCH_DB} WITH (FORCE)"),
                &[],
            )
            .await;
    }
}

#[tokio::test]
async fn null_enabled_does_not_panic_empower_list() {
    let pool = fresh_scratch().await;
    let sm = SessionManager::with_pool(pool.clone());
    sm.create_session(PERSON.to_string(), TOKEN.to_string())
        .await
        .expect("session");
    let mut headers = axum::http::HeaderMap::new();
    headers.insert(
        axum::http::header::AUTHORIZATION,
        axum::http::HeaderValue::from_static("Bearer t210-token"),
    );

    // 旧实现 panic at u2.rs:725。
    let res = empower_list_with_person(
        Extension(pool),
        Extension(sm),
        headers,
        Path(PERSON.to_string()),
    )
    .await
    .expect("empower_list_with_person 不得 panic");
    let data = res.0.data.expect("缺 data");
    let arr = data.as_array().expect("data 应为数组");
    assert_eq!(arr.len(), 1, "应命中唯一一行");
    assert_eq!(
        arr[0].get("enabled"),
        Some(&serde_json::Value::Bool(false)),
        "NULL enabled 必须按未启用（false）降级"
    );
    drop_scratch().await;
}
