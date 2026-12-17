// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! t168：`x_general_assemble_worktime.minutes` 在迁移里是 **BIGINT 可空**
//! （`032_create_assemble_control_tables.sql`，无 NOT NULL）。两个读 handler
//! 却用非 Option 的 `row.get::<_, i64>("minutes")` 解码：
//!   - worktime_forwarddays_start_start_days_days (lib.rs:2590)
//!   - worktime_forwardminutes_start_start_minutes_minutes (lib.rs:2634)
//!
//! 只要命中一行 minutes IS NULL（仓库现有 r594 测试就是这么造数的），
//! tokio-postgres 的 `Row::get` 会在 NULL 上 panic → 500。
//!
//! 本测试在一次性 scratch 库里造两行（minutes NULL / is_worktime=true 且 NULL），
//! 直调两个 handler，断言「不 panic + minutes 降级为 0」。修复前必然 RED。

use axum::extract::{Extension, Path};
use deadpool_postgres::Pool;
use general_assemble_control::{
    worktime_forwarddays_start_start_days_days, worktime_forwardminutes_start_start_minutes_minutes,
};

const SCRATCH_DB: &str = "oa_par_general_t168";

fn pool_to(dbname: &str) -> Pool {
    let url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://oa4rust:password@localhost:5432/oa4rust_test".into());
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
async fn null_minutes_do_not_panic_read_handlers() {
    let pool = fresh_scratch().await;

    let c = pool.get().await.expect("scratch 连接");
    // 与 r594 的造数同形：不写 minutes → NULL。
    c.execute(
        "INSERT INTO x_general_assemble_worktime \
         (id, date, is_holiday, is_workday, is_worktime, creator) \
         VALUES ('t168-null', '2026-02-01', false, true, true, 't168-probe')",
        &[],
    )
    .await
    .expect("seed NULL minutes");
    drop(c);

    // 1) forwarddays：date 范围覆盖上面的行，旧实现在 :2590 panic。
    let days = worktime_forwarddays_start_start_days_days(
        Extension(pool.clone()),
        Path(("2026-02-01".to_string(), 7u32)),
    )
    .await
    .expect("forwarddays 不应因 NULL minutes 失败/panic");
    let data = days.0.data.expect("forwarddays 缺 data");
    let arr = data.as_array().expect("forwarddays data 应为数组");
    assert_eq!(arr.len(), 1, "应命中唯一一行");
    assert_eq!(
        arr[0].get("minutes").and_then(|v| v.as_str()),
        Some("0"),
        "NULL minutes 必须降级为字符串 \"0\""
    );

    // 2) forwardminutes：is_worktime=true 命中同一行，旧实现在 :2634 panic。
    let mins = worktime_forwardminutes_start_start_minutes_minutes(
        Extension(pool.clone()),
        Path(("2026-02-01".to_string(), 60i64)),
    )
    .await
    .expect("forwardminutes 不应因 NULL minutes 失败/panic");
    let data = mins.0.data.expect("forwardminutes 缺 data");
    let arr = data.as_array().expect("forwardminutes data 应为数组");
    assert_eq!(arr.len(), 1, "应命中唯一一行");
    assert_eq!(
        arr[0].get("minutes").and_then(|v| v.as_str()),
        Some("0"),
        "NULL minutes 必须降级为字符串 \"0\""
    );

    drop_scratch().await;
}
