// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! O37-A（A 类缺陷修复）：BBS 主题 top/view/search 仍读遗留表 bbs_subject_info，
//! 而 create() 写现役表 x_bbs_topic、list() 读 x_bbs_topic（R302/R303 已修同族）。
//! 真实发帖后 top/view/search 查不到新帖；且 032 重建的遗留表 create_time 是 TEXT，
//! 掩盖了 007→021 后 x_bbs_topic.create_time 为 TIMESTAMP 的类型问题。
//! 本测试往现役表 x_bbs_topic 种 NULL/有值两行，要求三个端点可见且 createTime 为字符串。

use axum::extract::{Extension, Path, Query};
use deadpool_postgres::Pool;
use serde_json::Value;

const SCRATCH_DB: &str = "oa_o37_bbs_active_topic";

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

fn arr_of(res: &axum::Json<shared::response::ActionResult<Value>>) -> Vec<Value> {
    res.0
        .data
        .clone()
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
}

#[tokio::test]
async fn bbs_topic_top_view_search_read_active_table() {
    let pool = fresh_scratch().await;
    let c = pool.get().await.expect("scratch 连接");
    let types: Vec<String> = c
        .query(
            "SELECT data_type FROM information_schema.columns \
         WHERE table_name = 'x_bbs_topic' AND column_name = 'create_time'",
            &[],
        )
        .await
        .expect("schema probe")
        .iter()
        .map(|r| r.get::<_, String>(0))
        .collect();
    assert_eq!(
        types,
        vec!["timestamp without time zone".to_string()],
        "x_bbs_topic.create_time 必须是迁移 007 的 TIMESTAMP（032 重建的遗留表是 TEXT）"
    );

    c.execute(
        "INSERT INTO x_bbs_topic \
         (id, title, author_id, section_id, content, create_time, is_top, disable) VALUES \
         ('o37-top', 'O37 现役置顶主题', 'p1', 'sec-1', 'body', '2025-01-01 08:00:00', true, false), \
         ('o37-null', 'O37 现役空时间主题', 'p1', 'sec-1', 'body', NULL, false, false)",
        &[],
    ).await.expect("seed x_bbs_topic");
    drop(c);

    let top = bbs::subject::top(Extension(pool.clone()), Path("sec-1".to_string()))
        .await
        .expect("top 不得 500");
    let top_rows = arr_of(&top);
    let t = top_rows
        .iter()
        .find(|r| r.get("id").and_then(|v| v.as_str()) == Some("o37-top"))
        .expect("top 必须看见现役表 x_bbs_topic 中刚发的置顶帖");
    assert_eq!(
        t.get("createTime").and_then(|v| v.as_str()),
        Some("2025-01-01 08:00:00"),
        "TIMESTAMP 必须安全解码为字符串，实收: {:?}",
        t.get("createTime")
    );

    let view = bbs::subject::view(Extension(pool.clone()), Path("o37-null".to_string()))
        .await
        .expect("view 不得 500");
    let vd = view.0.data.expect("view 缺 data");
    assert_eq!(
        vd.get("id").and_then(|v| v.as_str()),
        Some("o37-null"),
        "view 必须看见现役表 x_bbs_topic 中的主题"
    );
    assert_eq!(
        vd.get("createTime").and_then(|v| v.as_str()),
        Some(""),
        "NULL create_time 必须归一为空串，实收: {:?}",
        vd.get("createTime")
    );

    let search = bbs::subject::search(
        Extension(pool.clone()),
        Query(bbs::subject::SubjectSearchQuery {
            keyword: Some("O37".to_string()),
        }),
    )
    .await
    .expect("search 不得 500");
    let srows = arr_of(&search);
    assert_eq!(
        srows.len(),
        2,
        "search 必须看见现役表 x_bbs_topic 的 2 行，实收 {:?}",
        srows
    );
    let s = srows
        .iter()
        .find(|r| r.get("id").and_then(|v| v.as_str()) == Some("o37-top"))
        .expect("search 必须看见现役表主题");
    assert_eq!(
        s.get("createTime").and_then(|v| v.as_str()),
        Some("2025-01-01 08:00:00")
    );

    drop_scratch().await;
}
