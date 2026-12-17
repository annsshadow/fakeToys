// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! O37：`x_cms_assemble_control_config.max_category_count` 是可空 BIGINT
//! （`032_create_assemble_control_tables.sql:1501`，无 NOT NULL、无 DEFAULT），
//! `get_control_config` 却用 `row.get::<_, i64>` 解码：只要有一行
//! `max_category_count IS NULL`，tokio-postgres 的 `Row::get` 直接 panic
//! （FromSql for i64 不接受 NULL），GET 配置接口 500/崩溃而不是业务响应。
//!
//! 本测试在专用 scratch 库造这样一行，直调 pub handler，断言：
//! - 不 panic；
//! - NULL 按与「缺行」一致的默认值解码。

use axum::extract::Extension;
use cms_assemble_control::get_control_config;
use deadpool_postgres::Pool;

/// 探针专用 scratch 库（每轮重建，跑完 DROP）。
const SCRATCH_DB: &str = "oa_t194_cms_asm_cfg";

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
async fn null_max_category_count_does_not_panic_get_control_config() {
    let pool = fresh_scratch().await;

    let c = pool.get().await.expect("scratch 连接");
    c.execute(
        "INSERT INTO x_cms_assemble_control_config (enabled, max_category_count, allow_anonymous) \
         VALUES (true, NULL, false)",
        &[],
    )
    .await
    .expect("seed max_category_count IS NULL 行");
    drop(c);

    let res = get_control_config(Extension(pool.clone()))
        .await
        .expect("get_control_config 不应 panic/fail");
    let count = res
        .0
        .data
        .and_then(|d| d.get("maxCategoryCount").cloned())
        .expect("config 缺 maxCategoryCount");
    assert_eq!(
        count,
        serde_json::Value::Number(serde_json::Number::from(100i64)),
        "NULL max_category_count 必须按缺行默认值 100 解码"
    );

    drop_scratch().await;
}
