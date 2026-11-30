// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! O37-C（A 类缺陷修复）：manager_list 用 Option<String> 解码 x_custom.created_at
//! 的 TIMESTAMP 列，任何命中行都会 panic→500。同文件 list() 已用 NaiveDateTime
//! 正确解码（R328 D3），manager_list 漏网。本测试钉死该管理端点返回非空 created_at。

use auth::SessionManager;
use axum::extract::Extension;

const SCRATCH_DB: &str = "oa_o37c_manager_ts";
const PERSON: &str = "o37c-admin@P";
const TOKEN: &str = "o37c-admin-token";
const MARKER: &str = "O37C_MANAGER_TIMESTAMP_SIGNATURE";

fn pool_to(dbname: &str) -> deadpool_postgres::Pool {
    let url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://o2server:password@localhost:5432/oa4rust_test".into());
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
    // 确认真实 schema：x_custom.created_at 必须是 timestamp without time zone
    let udt: Vec<String> = c.query(
        "SELECT udt_name FROM information_schema.columns WHERE table_name='x_custom' AND column_name='created_at'",
        &[],
    ).await.expect("schema probe").iter().map(|r| r.get::<_, String>(0)).collect();
    assert_eq!(
        udt,
        vec!["timestamp".to_string()],
        "x_custom.created_at 应为 TIMESTAMP"
    );
    // seed admin（迁移已建 auth_person/auth_role/auth_person_role，按真实 NOT NULL 列插）
    c.execute(
        "INSERT INTO auth_person (id, unique_id, name, password_hash) VALUES ('o37c-person', $1, 'admin', 'x')",
        &[&PERSON.to_string()],
    ).await.expect("admin person");
    c.execute(
        "INSERT INTO auth_role (id, name) SELECT 'o37c-role', 'admin' WHERE NOT EXISTS (SELECT 1 FROM auth_role WHERE name='admin')",
        &[],
    ).await.expect("admin role");
    c.execute(
        "INSERT INTO auth_person_role (person_id, role_id, unit_id) \
         SELECT 'o37c-person', id, '' FROM auth_role WHERE name='admin' LIMIT 1",
        &[],
    )
    .await
    .expect("admin link");
    // 种一行真实 TIMESTAMP 的签名
    c.execute(
        "DELETE FROM x_custom WHERE person=$1",
        &[&PERSON.to_string()],
    )
    .await
    .expect("clean x_custom");
    c.execute(
        "INSERT INTO x_custom (id, name, person, value, created_at, updated_at) VALUES ($1,$2,$3,$4,NOW(),NOW())",
        &[&"o37c-row".to_string(), &"SIGNATURE_o37c".to_string(), &PERSON.to_string(), &MARKER.to_string()],
    ).await.expect("seed x_custom");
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
async fn manager_list_decodes_timestamp_created_at() {
    let pool = fresh_scratch().await;
    let sm = SessionManager::with_pool(pool.clone());
    sm.create_session(PERSON.to_string(), TOKEN.to_string())
        .await
        .expect("session");
    let mut headers = axum::http::HeaderMap::new();
    headers.insert(
        axum::http::header::AUTHORIZATION,
        axum::http::HeaderValue::from_static("Bearer o37c-admin-token"),
    );
    let res = personal::signature::manager_list(Extension(pool.clone()), Extension(sm), headers)
        .await
        .expect("manager_list 不应因 TIMESTAMP 解码失败而 500");
    let sigs = res.0.data.as_ref().expect("缺 data")["signatures"]
        .as_array()
        .expect("signatures 应为数组");
    let row = sigs
        .iter()
        .find(|s| s["value"] == MARKER)
        .expect("应返回刚插入的真实 TIMESTAMP 签名行");
    assert!(
        !row["created_at"].as_str().unwrap_or("").is_empty(),
        "created_at 应非空"
    );
    drop_scratch().await;
}

/// O37-C B 类静态守卫：任何 signature handler 不得用 Option<String> 解码
/// x_custom.created_at（TIMESTAMP 列），否则有行必 500。
#[test]
fn no_signature_handler_decodes_created_at_as_string() {
    let src = include_str!("../src/signature.rs");
    assert!(
        !src.contains("Option<String>>(\"created_at\")"),
        "signature handler 不得用 Option<String> 解码 x_custom.created_at TIMESTAMP"
    );
    assert!(
        src.contains("Option<chrono::NaiveDateTime>>(\"created_at\")"),
        "signature handler 必须用 NaiveDateTime 解码 TIMESTAMP"
    );
}
