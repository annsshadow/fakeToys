// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! t450：`workcompleted/{id}/delete/manage` 的删除效果与响应形状。
//!
//! 缺陷（旧实现）：干净路径已经委托到 `_mockdeletetoget` 别名，但别名里 DELETE
//! 写了两遍、SELECT 夹在两次 DELETE 之间 ⇒ 第一次删除成功后，第二次必然 0 行，
//! handler 于是回 **error 信封**，而数据已经被删掉：客户端以为失败、行却没了。
//!
//! 本测试断言：匿名 401 且行不变；授权调用 → 成功信封 + 行真的没了；再调一次 → error
//! 信封且不误删别的行。

use axum::extract::{Extension, Path};
use deadpool_postgres::Pool;
use processplatform_assemble_surface::workcompleted_id_delete_manage;

const SCRATCH: &str = "oa_t450_workcompleted";
const ADMIN: &str = "t450-admin";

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

async fn fresh_scratch(dbname: &str) -> Pool {
    let admin = pool_to("postgres");
    let c = admin.get().await.expect("admin 连接");
    c.execute(
        &format!("DROP DATABASE IF EXISTS {dbname} WITH (FORCE)"),
        &[],
    )
    .await
    .expect("drop scratch");
    c.execute(&format!("CREATE DATABASE {dbname}"), &[])
        .await
        .expect("create scratch");
    drop(c);
    let pool = pool_to(dbname);
    shared::migrate::run_migrations(&pool)
        .await
        .expect("scratch 库迁移");
    pool
}

async fn drop_scratch(dbname: &str) {
    if let Ok(c) = pool_to("postgres").get().await {
        let _ = c
            .execute(
                &format!("DROP DATABASE IF EXISTS {dbname} WITH (FORCE)"),
                &[],
            )
            .await;
    }
}

async fn seed_admin(pool: &Pool) {
    let c = pool.get().await.expect("scratch 连接");
    c.batch_execute(
        "INSERT INTO auth_person (id, unique_id, name, password_hash) \
           VALUES ('t450-admin', 't450-admin', 't450 admin', 'x'); \
         INSERT INTO auth_role (id, name, deleted_at, disable) \
           VALUES ('t450-role', 'admin', NULL, false); \
         INSERT INTO auth_person_role (person_id, role_id, unit_id) \
           VALUES ('t450-admin', 't450-role', 't450-unit');",
    )
    .await
    .expect("seed admin");
}

fn admin_session() -> shared::session::Session {
    shared::session::Session {
        token: "t450-tok".to_string(),
        person_unique: ADMIN.to_string(),
        created_at: chrono::Utc::now().naive_utc(),
        expires_at: (chrono::Utc::now() + chrono::Duration::hours(1)).naive_utc(),
    }
}

async fn row_count(c: &deadpool_postgres::Client, xid: &str) -> i64 {
    c.query_one(
        "SELECT COUNT(*) FROM PP_C_WORKCOMPLETED WHERE xid = $1",
        &[&xid],
    )
    .await
    .expect("count")
    .get(0)
}

#[tokio::test]
async fn delete_manage_really_deletes_and_reports_success() {
    let pool = fresh_scratch(SCRATCH).await;
    seed_admin(&pool).await;
    let c = pool.get().await.expect("scratch 连接");
    c.execute(
        "INSERT INTO PP_C_WORKCOMPLETED (id, xid, \"xcreatorPerson\", \"xcreateTime\", \"xupdateTime\") \
         VALUES ('wc-1-id', 'wc-1', 't450-admin', NOW()::text, NOW()::text)",
        &[],
    )
    .await
    .expect("seed row");

    // ① 匿名：归属门先 401，且一个字节都没写。
    let anon =
        workcompleted_id_delete_manage(Extension(pool.clone()), None, Path("wc-1".into())).await;
    assert!(
        matches!(anon, Err(shared::error::AppError::Unauthorized)),
        "匿名必须 401：{:?}",
        anon.err()
    );
    assert_eq!(row_count(&c, "wc-1").await, 1, "匿名请求不得删行");

    // ② 授权：真的删除，且回成功信封（旧实现这里回 error，但行已删）。
    let ok = workcompleted_id_delete_manage(
        Extension(pool.clone()),
        Some(Extension(admin_session())),
        Path("wc-1".into()),
    )
    .await
    .expect("handler 本身不应抛错");
    let v = serde_json::to_value(&ok.0).expect("ActionResult 可序列化");
    assert_eq!(v["type"], "success", "成功删除必须回成功信封：{v}");
    assert_eq!(row_count(&c, "wc-1").await, 0, "行必须真的被删除");

    // ③ 重复调用：行已不存在 → error 信封（幂等失败语义），且不误删别的行。
    c.execute(
        "INSERT INTO PP_C_WORKCOMPLETED (id, xid, \"xcreatorPerson\") VALUES ('wc-2-id', 'wc-2', 't450-admin')",
        &[],
    )
    .await
    .expect("seed row2");
    let again = workcompleted_id_delete_manage(
        Extension(pool.clone()),
        Some(Extension(admin_session())),
        Path("wc-1".into()),
    )
    .await
    .expect("handler 本身不应抛错");
    let v2 = serde_json::to_value(&again.0).expect("ActionResult 可序列化");
    assert_eq!(v2["type"], "error", "重复删除必须回 error 信封：{v2}");
    assert_eq!(row_count(&c, "wc-2").await, 1, "不得误删别的行");

    drop(c);
    drop_scratch(SCRATCH).await;
}
