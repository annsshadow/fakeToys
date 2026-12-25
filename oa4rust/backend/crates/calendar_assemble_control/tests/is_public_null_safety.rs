// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! t185 回归：calendar_assemble_control 的 `list_control_calendars` 用非 Option
//! `row.get::<_, bool>("is_public")` 解码可空 BOOLEAN 列。只要库里出现一行
//! `is_public IS NULL` 且 `status='OPEN'`，tokio-postgres 的 `Row::get` 就 panic
//! （FromSql for bool 不接受 NULL），请求线程崩溃而不是返回业务响应。
//!
//! O29 只在 `crates/calendar/` 修过同类问题，本 crate 的读面未被覆盖。
//!
//! 本测试在专用 scratch 库 `oa_t185_cac_panic` 造两行：
//! - `probe-null`：`is_public IS NULL` + `status='OPEN'`；
//! - `probe-ok`：`is_public=true` + `status='OPEN'`。
//!
//! 直调 handler，断言「不 panic + NULL 按 false 解码 + 正常行不丢」。

use axum::extract::Extension;
use calendar_assemble_control::list_control_calendars;
use deadpool_postgres::Pool;

/// 探针专用 scratch 库（每轮重建，跑完 DROP）。
const SCRATCH_DB: &str = "oa_t185_cac_panic";

fn pool_to(dbname: &str) -> Pool {
    let url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://oa4rust:password@localhost:55610/oa4rust".into());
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
async fn null_is_public_row_does_not_panic_list_control_calendars() {
    let pool = fresh_scratch().await;

    let c = pool.get().await.expect("scratch 连接");
    c.execute(
        "INSERT INTO cal_calendar (id, name, type, createor, is_public, status) \
         VALUES ('probe-null', 'Probe Null', 'PERSON', 'probe-owner', NULL, 'OPEN')",
        &[],
    )
    .await
    .expect("seed probe-null");
    c.execute(
        "INSERT INTO cal_calendar (id, name, type, createor, is_public, status) \
         VALUES ('probe-ok', 'Probe Ok', 'PERSON', 'probe-owner', true, 'OPEN')",
        &[],
    )
    .await
    .expect("seed probe-ok");
    drop(c);

    // 当前未修复代码在此 panic（is_public IS NULL → FromSql bool）。
    let result = list_control_calendars(Extension(pool.clone())).await;
    let json = result.expect("list_control_calendars 不应 panic/失败");
    let data = json.0.data.expect("缺 data");
    let arr = data.as_array().expect("data 应为数组");

    let null_entry = arr
        .iter()
        .find(|v| v.get("id").and_then(|x| x.as_str()) == Some("probe-null"))
        .expect("丢了 is_public IS NULL 的行");
    assert_eq!(
        null_entry.get("enabled"),
        Some(&serde_json::json!(false)),
        "is_public IS NULL 必须按 false 解码，实际为 {:?}",
        null_entry.get("enabled")
    );

    let ok_entry = arr
        .iter()
        .find(|v| v.get("id").and_then(|x| x.as_str()) == Some("probe-ok"))
        .expect("丢了正常公开行");
    assert_eq!(
        ok_entry.get("enabled"),
        Some(&serde_json::json!(true)),
        "is_public=true 必须保留为 true"
    );

    drop_scratch().await;
}
