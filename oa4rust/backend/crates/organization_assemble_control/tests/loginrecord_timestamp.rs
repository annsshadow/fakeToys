// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! O37-E（A 类缺陷修复）：loginrecord_stream 用 Value::String(row.get("login_time"))
//! 解码 x_org_login_record.login_time（迁移 022 定义为 nullable TIMESTAMP，无后续 ALTER），
//! TIMESTAMP 有值行解码必失败、NULL 行亦 panic -> 500。
//! 修复需双管：SQL `login_time::text AS login_time` + Option<String>.unwrap_or_default()。
//! baseline FAIL crates/organization_assemble_control/src/lib.rs x_org_login_record login_time 即此。

use axum::extract::{Extension, Path};
use deadpool_postgres::Pool;

const SCRATCH_DB: &str = "oa_o37e_org_login_ts";
const STREAM: &str = "o37e-stream";

fn pool_to(dbname: &str) -> Pool {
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
    // schema probe：确认 login_time 真为 TIMESTAMP，缺陷取证不是主观臆断
    let cols: Vec<(String, String)> = c
        .query(
            "SELECT column_name, udt_name FROM information_schema.columns              WHERE table_name='x_org_login_record' AND column_name='login_time'",
            &[],
        )
        .await
        .expect("schema probe")
        .iter()
        .map(|r| (r.get::<_, String>(0), r.get::<_, String>(1)))
        .collect();
    assert_eq!(
        cols,
        vec![("login_time".to_string(), "timestamp".to_string())],
        "x_org_login_record.login_time 必须是 TIMESTAMP"
    );
    // 种一行：真实 TIMESTAMP 值，触发 String 解码 panic
    c.execute(
        "INSERT INTO x_org_login_record (id, person_id, stream, login_time, ip, device)          VALUES ('o37e-lr', 'o37e-person', $1, NOW(), '127.0.0.1', 'test-device')",
        &[&STREAM.to_string()],
    )
    .await
    .expect("seed x_org_login_record with TIMESTAMP login_time");
    // 再种一行 login_time=NULL：验证 NULL 安全解码（否则裸 String 仍 panic->500）
    c.execute(
        "INSERT INTO x_org_login_record (id, person_id, stream, login_time, ip, device)          VALUES ('o37e-null', 'o37e-person', $1, NULL, '127.0.0.1', 'null-device')",
        &[&STREAM.to_string()],
    )
    .await
    .expect("seed x_org_login_record with NULL login_time");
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
async fn loginrecord_stream_decodes_timestamp_login_time() {
    let pool = fresh_scratch().await;
    let res = organization_assemble_control::loginrecord_stream(
        Extension(pool.clone()),
        Some(Extension(shared::testing::test_session("o37e-person"))),
        Path(STREAM.to_string()),
    )
    .await
    .expect("loginrecord_stream 不应因 TIMESTAMP 解码失败而 500");
    let data = res.0.data.expect("缺 data");
    let arr = data.as_array().expect("data 必须是数组");
    assert_eq!(arr.len(), 2, "应有 2 行 login record（含 NULL 行）");
    let lt = arr.iter().find(|r| r["id"] == "o37e-lr").expect("有值行")["loginTime"]
        .as_str()
        .unwrap_or("")
        .to_string();
    assert!(!lt.is_empty(), "loginTime 应由 TIMESTAMP 解码为非空字符串");
    let null_lt = arr
        .iter()
        .find(|r| r["id"] == "o37e-null")
        .expect("NULL 行")["loginTime"]
        .as_str()
        .unwrap_or("__MISSING__")
        .to_string();
    assert_eq!(null_lt, "", "NULL login_time 必须解码为空串而非 panic");
    drop_scratch().await;
}

/// O37-E B 类静态守卫：loginrecord_stream 读 x_org_login_record.login_time(nullable TIMESTAMP)
/// 必须 ::text 转换且用 Option<String> 解码，否则裸 String 解码 TIMESTAMP/NULL 必 panic->500。
#[test]
fn loginrecord_stream_casts_login_time_to_text() {
    let src = include_str!("../src/lib.rs");
    let start = src
        .find("pub async fn loginrecord_stream(")
        .expect("loginrecord_stream 定义");
    let body = &src[start..];
    let end = body.find("#[allow(non_snake_case)]").unwrap_or(body.len());
    let body = &body[..end];
    assert!(
        body.contains("login_time::text AS login_time"),
        "loginrecord_stream 必须用 login_time::text AS login_time 解码 TIMESTAMP"
    );
    assert!(
        body.contains("FROM x_org_login_record WHERE"),
        "守卫定位错误：未找到 loginrecord_stream 的 x_org_login_record 查询"
    );
    assert!(
        !body.contains("Value::String(row.get(\"login_time\"))"),
        "login_time 是 nullable TIMESTAMP，禁用裸 String 解码（NULL 行必 panic）"
    );
    assert!(
        body.contains("row.get::<_, Option<String>>(\"login_time\")"),
        "login_time 必须用 Option<String> NULL 安全解码"
    );
}
