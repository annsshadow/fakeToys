// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! O37-F（A 类缺陷修复）：get_logs 用裸 `Value::String(row.get("xtimestamp"))`
//! 解码 x_console_log.xtimestamp（迁移 034 定义为 TIMESTAMPTZ，nullable），
//! TIMESTAMPTZ 有值行解码必失败、NULL 行 panic -> 500。
//! 修复：SQL `xtimestamp::text AS xtimestamp` + Option<String>.unwrap_or_default()。
//! baseline FAIL crates/console/src/lib.rs x_console_log xtimestamp 即此。

use axum::extract::{Extension, Path};
use deadpool_postgres::Pool;

const SCRATCH_DB: &str = "oa_o37f_console_ts";
const LOG_TYPE: &str = "o37f-type";

fn pool_to(dbname: &str) -> Pool {
    let url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://o2server:password@localhost:15440/oa4rust_test".into());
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
    // schema probe：确认 xtimestamp 真为 TIMESTAMPTZ（带时区），缺陷取证不靠臆断
    let cols: Vec<(String, String)> = c.query(
        "SELECT column_name, udt_name FROM information_schema.columns WHERE table_name='x_console_log' AND column_name='xtimestamp'",
        &[],
    ).await.expect("schema probe").iter()
        .map(|r| (r.get::<_, String>(0), r.get::<_, String>(1))).collect();
    assert_eq!(
        cols,
        vec![("xtimestamp".to_string(), "timestamptz".to_string())],
        "x_console_log.xtimestamp 必须是 TIMESTAMPTZ"
    );
    c.execute(
        "INSERT INTO x_console_log (id, xlevel, xmessage, xtimestamp, xtype) VALUES ('o37f-ts', 'info', 'O37F-TS-VALUE', NOW(), $1)",
        &[&LOG_TYPE.to_string()],
    ).await.expect("seed x_console_log with TIMESTAMPTZ xtimestamp");
    c.execute(
        "INSERT INTO x_console_log (id, xlevel, xmessage, xtimestamp, xtype) VALUES ('o37f-null', 'warn', 'O37F-TS-NULL', NULL, $1)",
        &[&LOG_TYPE.to_string()],
    ).await.expect("seed x_console_log with NULL xtimestamp");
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
async fn get_logs_decodes_timestamptz_xtimestamp() {
    let pool = fresh_scratch().await;
    let res = console::get_logs(Extension(pool.clone()), Path(LOG_TYPE.to_string()))
        .await
        .expect("get_logs 不应因 TIMESTAMPTZ 解码失败而 500");
    let data = res.0.data.expect("缺 data");
    let arr = data["data"].as_array().expect("data.data 必须是数组");
    assert_eq!(arr.len(), 2, "应有 2 行日志（含 NULL 行）");
    let ts = arr
        .iter()
        .find(|r| r["message"] == "O37F-TS-VALUE")
        .expect("有值行")["timestamp"]
        .as_str()
        .unwrap_or("")
        .to_string();
    assert!(
        !ts.is_empty(),
        "timestamp 应由 TIMESTAMPTZ 解码为非空字符串"
    );
    let null_ts = arr
        .iter()
        .find(|r| r["message"] == "O37F-TS-NULL")
        .expect("NULL 行")["timestamp"]
        .as_str()
        .unwrap_or("__MISSING__")
        .to_string();
    assert_eq!(null_ts, "", "NULL xtimestamp 必须解码为空串而非 panic");
    drop_scratch().await;
}

/// O37-F B 类静态守卫：get_logs 读 x_console_log.xtimestamp(nullable TIMESTAMPTZ)
/// 必须 ::text 转换且用 Option<String> 解码，否则裸 String 解码 TIMESTAMPTZ/NULL 必 panic->500。
#[test]
fn get_logs_casts_xtimestamp_to_text() {
    let src = include_str!("../src/lib.rs");
    let start = src.find("pub async fn get_logs(").expect("get_logs 定义");
    let body = &src[start..];
    let end = body.find("#[allow(non_snake_case)]").unwrap_or(body.len());
    let body = &body[..end];
    assert!(
        body.contains("xtimestamp::text AS xtimestamp"),
        "get_logs 必须用 xtimestamp::text AS xtimestamp 解码 TIMESTAMPTZ"
    );
    assert!(
        body.contains("FROM x_console_log WHERE"),
        "守卫定位错误：未找到 get_logs 的 x_console_log 查询"
    );
    assert!(
        !body.contains("Value::String(row.get(\"xtimestamp\"))"),
        "xtimestamp 是 nullable TIMESTAMPTZ，禁用裸 String 解码"
    );
    assert!(
        body.contains("row.get::<_, Option<String>>(\"xtimestamp\")"),
        "xtimestamp 必须用 Option<String> NULL 安全解码"
    );
}
