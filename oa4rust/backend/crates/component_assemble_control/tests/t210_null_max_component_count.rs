// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! t210：`x_component_assemble_control_config.max_component_count` 是可空
//! BIGINT（无 NOT NULL、无 DEFAULT），`get_control_config` 却用
//! `r.get::<_, i64>` 解码：id='default' 的行只要该列是 NULL，
//! tokio-postgres 的 `Row::get` 就 panic → 500。
//!
//! 本测试在一次性 scratch 库造这样一行，断言不 panic 且按「缺行」分支的
//! 默认值 500 兜底。

use axum::extract::Extension;
use component_assemble_control::get_control_config;
use deadpool_postgres::Pool;

const SCRATCH_DB: &str = "oa_t210_component_cfg";

fn pool_to(dbname: &str) -> Pool {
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
    let c = pool.get().await.expect("scratch 连接");
    c.execute(
        "INSERT INTO x_component_assemble_control_config \
         (id, enabled, max_component_count, allow_custom_components) \
         VALUES ('default', true, NULL, true)",
        &[],
    )
    .await
    .expect("seed max_component_count IS NULL");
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
async fn null_max_component_count_does_not_panic_get_control_config() {
    let pool = fresh_scratch().await;
    // 旧实现 panic at lib.rs:64。
    let res = get_control_config(Extension(pool))
        .await
        .expect("get_control_config 不得 panic");
    let data = res.0.data.expect("缺 data");
    assert_eq!(
        data.get("maxComponentCount"),
        Some(&serde_json::Value::Number(serde_json::Number::from(500i64))),
        "NULL max_component_count 必须按缺行默认值 500 兜底"
    );
    drop_scratch().await;
}
