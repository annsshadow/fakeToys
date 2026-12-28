// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
//! 考勤旧列表端点真分页契约：两页无重叠、COUNT 与页长分离、非法 page/size 收敛。
//! 在独立 scratch 库建表并种 25 行，避免改动共享测试库数据。

use axum::extract::{Extension, Query};
use deadpool_postgres::Pool;
use serde_json::Value;
use std::collections::HashMap;

const SCRATCH_DB: &str = "oa_attendance_list_pagination_scratch";

fn pool_to(dbname: &str) -> Pool {
    let url = std::env::var("DATABASE_URL").expect("真库测试需要 DATABASE_URL");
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
    let conn = admin.get().await.expect("admin 连接");
    conn.execute(
        &format!("DROP DATABASE IF EXISTS {SCRATCH_DB} WITH (FORCE)"),
        &[],
    )
    .await
    .expect("drop scratch");
    conn.execute(&format!("CREATE DATABASE {SCRATCH_DB}"), &[])
        .await
        .expect("create scratch");
    drop(conn);

    let pool = pool_to(SCRATCH_DB);
    let client = pool.get().await.expect("scratch 连接");
    client
        .batch_execute(
            "CREATE TABLE IF NOT EXISTS x_attendance_record (\
                id VARCHAR(255) PRIMARY KEY, user_id TEXT NOT NULL, \
                check_in_time TEXT NOT NULL, check_out_time TEXT, status TEXT NOT NULL); \
             CREATE TABLE IF NOT EXISTS x_attendance_rule (\
                id VARCHAR(255) PRIMARY KEY, name TEXT NOT NULL, \
                start_time TEXT NOT NULL, end_time TEXT NOT NULL);",
        )
        .await
        .expect("建表");
    client
        .execute(
            "INSERT INTO x_attendance_record (id, user_id, check_in_time, check_out_time, status) \
             SELECT 'rec-' || g, 'u-' || g, '2026-12-' || lpad(g::text, 2, '0') || ' 09:00:00', \
                    NULL, 'normal' FROM generate_series(1, 25) AS g",
            &[],
        )
        .await
        .expect("种记录");
    client
        .execute(
            "INSERT INTO x_attendance_rule (id, name, start_time, end_time) \
             SELECT 'rule-' || g, 'rule-' || lpad(g::text, 2, '0'), '09:00', '18:00' \
             FROM generate_series(1, 25) AS g",
            &[],
        )
        .await
        .expect("种规则");
    drop(client);
    drop(admin);
    pool
}

fn query_map(pairs: &[(&str, &str)]) -> Query<HashMap<String, String>> {
    Query(
        pairs
            .iter()
            .map(|(key, value)| (key.to_string(), value.to_string()))
            .collect(),
    )
}

fn unpack(response: &axum::Json<shared::response::ActionResult<Value>>) -> (Vec<String>, i64) {
    let value = serde_json::to_value(&response.0).expect("serialize");
    assert_eq!(value["type"], "success");
    let rows = value["data"]
        .as_array()
        .expect("data 必须是数组")
        .iter()
        .map(|row| row["id"].as_str().expect("id 必须是字符串").to_string())
        .collect();
    let count = value["count"].as_i64().expect("count 必须是数字");
    (rows, count)
}

#[tokio::test]
async fn list_check_in_records_and_list_schedule_rules_paginate() {
    if !shared::testing::is_db_available().await {
        println!("ATTENDANCE_PAGINATION_SKIP: no database");
        return;
    }
    let pool = fresh_scratch().await;

    let records_default = unpack(
        &attendance::list_check_in_records(Extension(pool.clone()), query_map(&[]))
            .await
            .expect("list_check_in_records 默认页"),
    );
    let records_p1 = unpack(
        &attendance::list_check_in_records(
            Extension(pool.clone()),
            query_map(&[("page", "1"), ("size", "10")]),
        )
        .await
        .expect("list_check_in_records 第 1 页"),
    );
    let records_p2 = unpack(
        &attendance::list_check_in_records(
            Extension(pool.clone()),
            query_map(&[("page", "2"), ("size", "10")]),
        )
        .await
        .expect("list_check_in_records 第 2 页"),
    );
    assert_eq!(records_default.0.len(), 20);
    assert_eq!(records_default.1, 25, "count 必须是全表真实总数，不是页长");
    assert_eq!(records_p1.0.len(), 10);
    assert_eq!(records_p2.0.len(), 10);
    assert_eq!(records_p1.1, 25);
    assert_eq!(records_p2.1, 25);
    assert!(
        records_p1.0.iter().all(|id| !records_p2.0.contains(id)),
        "两页不得有重叠"
    );

    let rules_p1 = unpack(
        &attendance::list_schedule_rules(
            Extension(pool.clone()),
            query_map(&[("page", "1"), ("size", "10")]),
        )
        .await
        .expect("list_schedule_rules 第 1 页"),
    );
    let rules_p2 = unpack(
        &attendance::list_schedule_rules(
            Extension(pool.clone()),
            query_map(&[("page", "2"), ("size", "10")]),
        )
        .await
        .expect("list_schedule_rules 第 2 页"),
    );
    assert_eq!(rules_p1.0.len(), 10);
    assert_eq!(rules_p2.0.len(), 10);
    assert_eq!(rules_p1.1, 25, "count 必须是全表真实总数，不是页长");
    assert_eq!(rules_p2.1, 25);
    assert!(
        rules_p1.0.iter().all(|id| !rules_p2.0.contains(id)),
        "两页不得有重叠"
    );

    let invalid = query_map(&[("page", "0"), ("size", "999")]);
    let records_clamped = unpack(
        &attendance::list_check_in_records(Extension(pool.clone()), invalid.clone())
            .await
            .expect("非法 page/size 收敛"),
    );
    let rules_clamped = unpack(
        &attendance::list_schedule_rules(Extension(pool.clone()), invalid)
            .await
            .expect("非法 page/size 收敛"),
    );
    // parse_page 的既定口径（见 attendance::pagination_tests::defaults_and_clamping）：
    // page<1 归 1、size 钳位到 1..=200；size=999 收敛为 200，因此 25 行全部返回。
    assert_eq!(records_clamped.0.len(), 25);
    assert_eq!(
        &records_clamped.0[..records_default.0.len()],
        records_default.0.as_slice(),
        "size 被钳位到上限 200 后仍按同一顺序分页"
    );
    assert_eq!(records_clamped.1, 25);
    assert_eq!(rules_clamped.0.len(), 25);
    assert_eq!(rules_clamped.1, 25);
}
