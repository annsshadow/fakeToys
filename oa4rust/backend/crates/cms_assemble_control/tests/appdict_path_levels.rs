// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! O37-B（A 类缺陷修复）：x_cms_surface_appdict.path_levels 是 TEXT[]，
//! 但 design_appdict_id / design_appdict_id_mockputtopost / designer_search
//! 三个遗留 handler 用 Option<String> 解码，任何命中行都会 panic→500。
//! 现役 appdict_data_get 已按 Option<Vec<String>> 正确解码并返回 JSON 数组；
//! 本测试钉死遗留读端点返回同一形状 pathLevels: [String]。

use axum::extract::{Extension, Path, Query};
use deadpool_postgres::Pool;
use serde_json::{json, Value};
use std::collections::HashMap;

const SCRATCH_DB: &str = "oa_o37b_appdict_path";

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

fn data_of(res: &axum::Json<shared::response::ActionResult<Value>>) -> Value {
    res.0.data.clone().expect("缺 data")
}

#[tokio::test]
async fn legacy_appdict_reads_decode_path_levels_as_array() {
    let pool = fresh_scratch().await;
    let c = pool.get().await.expect("scratch 连接");
    let udt: Vec<String> = c
        .query(
            "SELECT udt_name FROM information_schema.columns          WHERE table_name = 'x_cms_surface_appdict' AND column_name = 'path_levels'",
            &[],
        )
        .await
        .expect("schema probe")
        .iter()
        .map(|r| r.get::<_, String>(0))
        .collect();
    assert_eq!(
        udt,
        vec!["_text".to_string()],
        "path_levels 必须是迁移 023 的 TEXT[]"
    );

    c.execute(
        "INSERT INTO x_cms_surface_appdict          (id, app_info_flag, app_dict_flag, path_levels, data_value, creator) VALUES          ('o37b-id', 'O37B-APP', 'O37B-DICT', ARRAY['p0','p1']::text[], '{\"k\":1}', 'p1')",
        &[],
    )
    .await
    .expect("seed x_cms_surface_appdict");
    drop(c);

    let by_id = cms_assemble_control::design_appdict_id(
        Extension(pool.clone()),
        Path("o37b-id".to_string()),
    )
    .await
    .expect("design_appdict_id 不得 500 / panic");
    assert_eq!(
        data_of(&by_id).get("pathLevels"),
        Some(&json!(["p0", "p1"])),
        "遗留按 id 读必须和现役端点一样返回数组，实收 {:?}",
        data_of(&by_id)
    );

    let mut params = HashMap::new();
    params.insert("keyword".to_string(), "O37B".to_string());
    let search = cms_assemble_control::designer_search(Extension(pool.clone()), Query(params))
        .await
        .expect("designer_search 不得 500 / panic");
    let arr = data_of(&search).as_array().cloned().unwrap_or_default();
    let row = arr
        .iter()
        .find(|r| r.get("id").and_then(|v| v.as_str()) == Some("o37b-id"))
        .expect("search 必须命中种子行");
    assert_eq!(
        row.get("pathLevels"),
        Some(&json!(["p0", "p1"])),
        "designer_search 的 pathLevels 必须是数组，实收 {:?}",
        row
    );

    drop_scratch().await;
}
