// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! O37：`x_process_definition.process_definition` 是可空 TEXT
//! （`020_create_processplatform_tables.sql:126`，无 NOT NULL、无 DEFAULT），
//! `form_v2_lookup_workorworkcompleted_workOrWorkCompleted` 却用
//! `let raw: String = definition_row.get("definition")` 解码：`::text` 不改变
//! NULL，只要该行 `process_definition IS NULL`，tokio-postgres 的 `Row::get`
//! 直接 panic（FromSql for String 不接受 NULL），表单查询接口 500/崩溃。
//!
//! 本测试在专用 scratch 库造 x_work → x_process_definition(NULL) 链，直调
//! pub handler，断言不 panic 且按「无定义」回退到 parity 表分支（未命中返回
//! 业务错误 form not found），而不是崩溃。

use axum::extract::{Extension, Path};
use deadpool_postgres::Pool;
use processplatform_assemble_surface::form_v2_lookup_workorworkcompleted_workOrWorkCompleted;

/// 探针专用 scratch 库（每轮重建，跑完 DROP）。
const SCRATCH_DB: &str = "oa_t194_pp_form_def";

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
async fn null_process_definition_does_not_panic_form_lookup() {
    let pool = fresh_scratch().await;

    let c = pool.get().await.expect("scratch 连接");
    c.execute(
        "INSERT INTO x_work (id, title, process) VALUES ('t194-work', 'probe', 't194-proc')",
        &[],
    )
    .await
    .expect("seed x_work");
    c.execute(
        "INSERT INTO x_process_definition (id, name, process_definition) \
         VALUES ('t194-proc', 'probe', NULL)",
        &[],
    )
    .await
    .expect("seed process_definition IS NULL 行");
    drop(c);

    // t648：目标 handler 已补 PP_C_WORK 归属门，传入管理员会话以保留 NULL 回退路径断言。
    let res = form_v2_lookup_workorworkcompleted_workOrWorkCompleted(
        Extension(pool.clone()),
        Some(Extension(shared::testing::test_session("admin"))),
        Path("t194-work".to_string()),
    )
    .await
    .expect("表单查询不得 panic/500");

    // 无定义 → 回退到 PP_E_FORM 分支；没有该行 → 业务错误而非崩溃。
    assert_eq!(
        res.0.r#type.as_deref(),
        Some("error"),
        "NULL process_definition 必须走回退路径返回业务错误"
    );
    assert_eq!(res.0.message.as_deref(), Some("form not found"));
    assert!(res.0.data.is_none());

    drop_scratch().await;
}
