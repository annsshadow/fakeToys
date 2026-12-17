// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! O23 跟进：`x_org_config.config_value` 是可空 TEXT。读面 `read_sync_enabled`
//! 用 `query_opt` 防了「缺行」，却用 `get::<_, String>`（非 Option）解码 config_value——
//! 只要出现一行 `config_key='sync_enabled' AND config_value IS NULL`，
//! tokio-postgres 的 Row::get 就 **panic**（FromSql for String 不接受 NULL），
//! GET /organization/core/express/status 与 /config 直接 500/崩溃，而不是业务响应。
//!
//! 本测试在专用 scratch 库造这样一行，直调两个 pub handler，断言：
//! - 不 panic；
//! - NULL 值按「未启用」(false) 解码而非崩溃。

use axum::extract::Extension;
use deadpool_postgres::Pool;
use organization_core_express::{get_config, get_status};

/// 探针专用 scratch 库（每轮重建，跑完 DROP）。
const SCRATCH_DB: &str = "oa_par_orgcfg_panic";

fn pool_to(dbname: &str) -> Pool {
    let url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://oa4rust:password@localhost:55571/oa4rust_test".into());
    let mut cfg: deadpool_postgres::tokio_postgres::Config =
        url.parse().expect("DATABASE_URL 解析失败");
    cfg.dbname(dbname);
    let mgr = deadpool_postgres::Manager::new(cfg, deadpool_postgres::tokio_postgres::NoTls);
    deadpool_postgres::Pool::builder(mgr)
        .max_size(4)
        .build()
        .unwrap()
}

async fn fresh_scratch() -> Pool {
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
async fn null_config_value_does_not_panic_read_handlers() {
    let pool = fresh_scratch().await;

    let c = pool.get().await.expect("scratch 连接");
    c.execute(
        "INSERT INTO x_org_config (id, config_key, config_value) \
         VALUES ('probe-sync', 'sync_enabled', NULL)",
        &[],
    )
    .await
    .expect("seed config_value IS NULL 行");
    drop(c);

    // get_status：遇到 config_value IS NULL 不得 panic，enabled 按 false 解码。
    let status = get_status(Extension(pool.clone()))
        .await
        .expect("get_status 不应 panic/fail");
    let enabled = status
        .0
        .data
        .and_then(|d| d.get("enabled").cloned())
        .expect("status 缺 enabled");
    assert_eq!(
        enabled,
        serde_json::Value::Bool(false),
        "NULL 必须按 false 解码"
    );

    // get_config：同一行不得 panic，enabled 按 false 解码。
    let cfg = get_config(Extension(pool.clone()))
        .await
        .expect("get_config 不应 panic/fail");
    let enabled = cfg
        .0
        .data
        .and_then(|d| d.get("enabled").cloned())
        .expect("config 缺 enabled");
    assert_eq!(
        enabled,
        serde_json::Value::Bool(false),
        "NULL 必须按 false 解码"
    );

    drop_scratch().await;
}
