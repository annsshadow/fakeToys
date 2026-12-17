// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! t247：上下文推断读法（无 turbofish、无 let 标注）是行类型审计的盲区。
//! `get_control_config` 里 `r.get("enabled")` / `r.get("allow_custom_components")`
//! 的目标类型由 None 分支元组 `(true, 500i64, true)` 与 `Value::Bool(...)` 推断为
//! bool；而 `x_component_assemble_control_config` 的两列都是可空 BOOLEAN。
//! NULL 行会让 tokio-postgres 的 `Row::get` panic → 500。
//!
//! 两个独立 scratch 库分别造 enabled / allow_custom_components 为 NULL 的行，
//! 断言不 panic 且按缺行默认值 true 兜底。

use axum::extract::Extension;
use component_assemble_control::get_control_config;
use deadpool_postgres::Pool;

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

async fn fresh_scratch(dbname: &str, insert_sql: &str) -> Pool {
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
    c.execute(insert_sql, &[]).await.expect("seed NULL 行");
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
async fn null_enabled_does_not_panic_get_control_config() {
    let db = "oa_t247_component_enabled";
    let pool = fresh_scratch(
        db,
        "INSERT INTO x_component_assemble_control_config \
         (id, enabled, max_component_count, allow_custom_components) \
         VALUES ('default', NULL, 10, true)",
    )
    .await;
    // 旧实现 panic at lib.rs:63（enabled 推断为 bool）。
    let res = get_control_config(Extension(pool))
        .await
        .expect("get_control_config 不得 panic");
    let data = res.0.data.expect("缺 data");
    assert_eq!(
        data.get("enabled"),
        Some(&serde_json::Value::Bool(true)),
        "NULL enabled 必须按缺行默认 true 兜底"
    );
    drop_scratch(db).await;
}

#[tokio::test]
async fn null_allow_custom_components_does_not_panic_get_control_config() {
    let db = "oa_t247_component_allow";
    let pool = fresh_scratch(
        db,
        "INSERT INTO x_component_assemble_control_config \
         (id, enabled, max_component_count, allow_custom_components) \
         VALUES ('default', true, 10, NULL)",
    )
    .await;
    // 旧实现 panic at lib.rs:68（allow_custom_components 推断为 bool）。
    let res = get_control_config(Extension(pool))
        .await
        .expect("get_control_config 不得 panic");
    let data = res.0.data.expect("缺 data");
    assert_eq!(
        data.get("allowCustomComponents"),
        Some(&serde_json::Value::Bool(true)),
        "NULL allow_custom_components 必须按缺行默认 true 兜底"
    );
    drop_scratch(db).await;
}
