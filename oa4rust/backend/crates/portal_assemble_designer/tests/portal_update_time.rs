// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! O37-D（A 类缺陷修复）：portal_id 用 Option<String> 解码 x_portal.update_time，
//! 该列由迁移 101 ALTER 成 TIMESTAMP，有行必 panic→500；create_time 保持 TEXT。
//! baseline FAIL crates/portal_assemble_designer/src/lib.rs x_portal update_time 即此。

use axum::extract::{Extension, Path};
use chrono::NaiveDateTime;
use deadpool_postgres::Pool;
use shared::session::Session;

const SCRATCH_DB: &str = "oa_o37d_portal_update_time";
const PERSON: &str = "o37d-owner@P";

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
    // 确认 schema：update_time=TIMESTAMP, create_time=TEXT
    let cols: Vec<(String, String)> = c
        .query(
            "SELECT column_name, udt_name FROM information_schema.columns \
         WHERE table_name='x_portal' AND column_name IN ('update_time','create_time') \
         ORDER BY column_name",
            &[],
        )
        .await
        .expect("schema probe")
        .iter()
        .map(|r| (r.get::<_, String>(0), r.get::<_, String>(1)))
        .collect();
    assert_eq!(
        cols,
        vec![
            ("create_time".to_string(), "text".to_string()),
            ("update_time".to_string(), "timestamp".to_string()),
        ],
        "x_portal: create_time TEXT / update_time TIMESTAMP"
    );
    // 种一行：creator=本人，update_time 真实 TIMESTAMP
    c.execute("DELETE FROM x_portal WHERE id='o37d-portal'", &[])
        .await
        .expect("clean");
    c.execute(
        "INSERT INTO x_portal (id, name, alias, description, portal_category, creator, create_time, update_time) \
         VALUES ('o37d-portal','O37D','o37d','desc','cat',$1,'2025-01-01 08:00:00', NOW())",
        &[&PERSON.to_string()],
    ).await.expect("seed x_portal with TIMESTAMP update_time");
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

fn session(person: &str) -> Option<Extension<Session>> {
    Some(Extension(Session {
        token: "o37d-token".to_string(),
        person_unique: person.to_string(),
        created_at: NaiveDateTime::parse_from_str("2020-01-01 00:00:00", "%Y-%m-%d %H:%M:%S")
            .unwrap(),
        expires_at: NaiveDateTime::parse_from_str("2100-01-01 00:00:00", "%Y-%m-%d %H:%M:%S")
            .unwrap(),
    }))
}

#[tokio::test]
async fn portal_id_decodes_timestamp_update_time() {
    let pool = fresh_scratch().await;
    let res = portal_assemble_designer::portal_id(
        Extension(pool.clone()),
        session(PERSON),
        Path("o37d-portal".to_string()),
    )
    .await
    .expect("portal_id 不应因 TIMESTAMP 解码失败而 500");
    let data = res.0.data.expect("缺 data");
    assert_eq!(data["id"], "o37d-portal");
    let ut = data["updateTime"].as_str().unwrap_or("");
    assert!(
        !ut.is_empty(),
        "updateTime 应由 TIMESTAMP 解码为非空字符串, 实收: {:?}",
        data["updateTime"]
    );
    drop_scratch().await;
}

/// O37-D B 类静态守卫：portal_id 读 x_portal.update_time(TIMESTAMP) 必须 ::text 转换，
/// 否则 Option<String> 解码 TIMESTAMP 有行必 panic→500。
#[test]
fn portal_id_casts_update_time_to_text() {
    let src = include_str!("../src/lib.rs");
    // 定位 portal_id 函数体（从函数定义到下一个 #[allow(non_snake_case)]）
    let start = src.find("pub async fn portal_id(").expect("portal_id 定义");
    let body = &src[start..];
    let end = body.find("#[allow(non_snake_case)]").unwrap_or(body.len());
    let body = &body[..end];
    assert!(
        body.contains("update_time::text AS update_time"),
        "portal_id 必须用 update_time::text AS update_time 解码 TIMESTAMP"
    );
    assert!(
        body.contains("FROM x_portal WHERE"),
        "守卫定位错误：未找到 portal_id 的 x_portal 查询"
    );
}
