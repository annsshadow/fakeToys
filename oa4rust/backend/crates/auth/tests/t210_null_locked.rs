// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! t210：`auth_person.locked` 是可空 BOOLEAN（DEFAULT false 只覆盖省略列的
//! INSERT），登录与双因素第一阶段都用非 Option 的 `row.get("locked")` 解码：
//! 一行显式 NULL 就让 tokio-postgres 的 `Row::get` panic → 500。
//!
//! 两处各一个测试（独立 scratch 库），造 locked IS NULL 的人员行，直调 handler，
//! 断言不 panic（后续密码校验失败也只返回业务错误响应）。

use auth::two_factor::{TwoFactorLoginRequest, two_factor_login};
use auth::{LoginRequest, SessionManager, login};
use axum::Json;
use axum::extract::Extension;

const PERSON: &str = "t210-person@P";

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

async fn fresh_scratch(dbname: &str) -> deadpool_postgres::Pool {
    let admin = pool_to("postgres");
    let c = admin.get().await.expect("admin 连接");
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
    let pool = pool_to(dbname);
    shared::migrate::run_migrations(&pool)
        .await
        .expect("scratch 库迁移");
    let c = pool.get().await.expect("scratch 连接");
    c.execute(
        "INSERT INTO auth_person (id, unique_id, name, password_hash, locked) \
         VALUES ('t210-person', $1, 'probe', 'x', NULL)",
        &[&PERSON.to_string()],
    )
    .await
    .expect("seed locked IS NULL");
    pool
}

async fn drop_scratch(dbname: &str) {
    if let Ok(c) = pool_to("postgres").get().await {
        let _ = c
            .execute(
                &format!("DROP DATABASE IF EXISTS {dbname} WITH (FORCE)"),
                &[],
            )
            .await;
    }
}

#[tokio::test]
async fn null_locked_does_not_panic_login() {
    let db = "oa_t210_auth_login";
    let pool = fresh_scratch(db).await;
    let sm = SessionManager::with_pool(pool.clone());
    let req = LoginRequest {
        credential: PERSON.to_string(),
        password: "wrong-password".to_string(),
        captcha_id: None,
        captcha_answer: None,
    };
    // 旧实现 panic at lib.rs:250。
    let res = login(Extension(pool), Extension(sm), Json(req)).await;
    assert!(res.is_ok(), "NULL locked 不得 panic，应返回业务响应");
    drop_scratch(db).await;
}

#[tokio::test]
async fn null_locked_does_not_panic_two_factor_login() {
    let db = "oa_t210_auth_2fa";
    let pool = fresh_scratch(db).await;
    let req = TwoFactorLoginRequest {
        credential: PERSON.to_string(),
        password: "wrong-password".to_string(),
    };
    // 旧实现 panic at two_factor.rs:68。
    let res = two_factor_login(Extension(pool), Json(req)).await;
    assert!(res.is_ok(), "NULL locked 不得 panic，应返回业务响应");
    drop_scratch(db).await;
}
