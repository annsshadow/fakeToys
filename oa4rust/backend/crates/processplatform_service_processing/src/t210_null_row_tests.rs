// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::*;

// t210：以下列在 migrations 中均为可空，读取处用非 Option 解码，NULL 行会 panic：
//   x_snap.snap_data（JSONB，::text 不改变 NULL）→ rollback/restore/flag_rollback
//   x_work.creator（VARCHAR）→ add_split
//   x_task.activity_token（VARCHAR）→ task_complete/task_reject
//   x_process_transition.work_id/to_activity（TEXT）→ gateway_fork
// 每个用例独立 scratch 库，带 admin 会话，断言不 panic 且按空值降级。
const ADMIN: &str = "t210-admin@P";

fn pool_to(dbname: &str) -> Pool {
    let url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://oa4rust:scratch@localhost:55571/oa4rust_test".into());
    let mut cfg = url
        .parse::<deadpool_postgres::tokio_postgres::Config>()
        .expect("DATABASE_URL 解析失败");
    cfg.dbname(dbname);
    let mgr = deadpool_postgres::Manager::new(cfg, deadpool_postgres::tokio_postgres::NoTls);
    Pool::builder(mgr).max_size(4).build().unwrap()
}

async fn fresh_scratch(dbname: &str) -> Pool {
    let admin_pool = pool_to("postgres");
    let c = admin_pool.get().await.expect("admin 连接");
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
    let c = pool.get().await.expect("scratch 连接");
    c.execute(
        "INSERT INTO auth_person (id, unique_id, name, password_hash, locked) \
         VALUES ('t210-admin', $1, 'admin', 'x', false)",
        &[&ADMIN.to_string()],
    )
    .await
    .expect("seed admin person");
    c.execute(
        "INSERT INTO auth_role (id, name, disable) VALUES ('t210-role', 'admin', false)",
        &[],
    )
    .await
    .expect("seed admin role");
    c.execute(
        "INSERT INTO auth_person_role (person_id, role_id, unit_id) \
         VALUES ('t210-admin', 't210-role', '')",
        &[],
    )
    .await
    .expect("seed admin link");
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

fn admin_session() -> Extension<shared::session::Session> {
    let now = chrono::Utc::now().naive_utc();
    Extension(shared::session::Session {
        token: "t210-token".into(),
        person_unique: ADMIN.into(),
        created_at: now,
        expires_at: now + chrono::Duration::hours(1),
    })
}

async fn seed_snap(pool: &Pool, id: &str, work_id: &str) {
    let c = pool.get().await.expect("scratch 连接");
    c.execute(
        "INSERT INTO x_snap (id, work_id, snap_type, snap_data) VALUES ($1, $2, 't', NULL)",
        &[&id.to_string(), &work_id.to_string()],
    )
    .await
    .expect("seed snap_data IS NULL");
}

#[tokio::test]
async fn rollback_null_snap_data_does_not_panic() {
    let db = "oa_t210_pp_rollback";
    let pool = fresh_scratch(db).await;
    seed_snap(&pool, "s1", "w1").await;
    // 旧实现 panic at lib.rs:1040。
    let res = work_v2_id_rollback_core(Extension(pool), "w1".to_string())
        .await
        .expect("work_v2_id_rollback_core 不得 panic");
    assert_eq!(
        res.0.data,
        Some(serde_json::json!({})),
        "NULL snap_data 必须按空对象降级"
    );
    drop_scratch(db).await;
}

#[tokio::test]
async fn add_split_null_creator_does_not_panic() {
    let db = "oa_t210_pp_add_split";
    let pool = fresh_scratch(db).await;
    {
        let c = pool.get().await.expect("scratch 连接");
        c.execute(
            "INSERT INTO x_work (id, title, process, creator) VALUES ('w1', 't', 'p', NULL)",
            &[],
        )
        .await
        .expect("seed creator IS NULL");
    }
    // 旧实现 panic at lib.rs:1100。
    let res = work_v2_id_add_split_core(Extension(pool), "w1".to_string())
        .await
        .expect("work_v2_id_add_split_core 不得 panic");
    assert!(res.0.data.is_some());
    drop_scratch(db).await;
}

#[tokio::test]
async fn snap_restore_null_snap_data_does_not_panic() {
    let db = "oa_t210_pp_snap_restore";
    let pool = fresh_scratch(db).await;
    seed_snap(&pool, "s1", "w1").await;
    // 旧实现 panic at lib.rs:2155。
    let _ = snap_id_restore(
        Extension(pool),
        Some(admin_session()),
        axum::extract::Path("s1".to_string()),
    )
    .await
    .expect("snap_id_restore 不得 panic");
    drop_scratch(db).await;
}

#[tokio::test]
async fn workcompleted_rollback_null_snap_data_does_not_panic() {
    let db = "oa_t210_pp_wc_rollback";
    let pool = fresh_scratch(db).await;
    seed_snap(&pool, "s1", "w1").await;
    {
        let c = pool.get().await.expect("scratch 连接");
        c.execute(
            "INSERT INTO x_workcompleted (id, work_id) VALUES ('wc1', 'w1')",
            &[],
        )
        .await
        .expect("seed x_workcompleted");
    }
    // 旧实现 panic at lib.rs:3873。
    let _ = workcompleted_flag_rollback(
        Extension(pool),
        Some(admin_session()),
        axum::extract::Path("wc1".to_string()),
    )
    .await
    .expect("workcompleted_flag_rollback 不得 panic");
    drop_scratch(db).await;
}

#[tokio::test]
async fn task_complete_null_activity_token_does_not_panic() {
    let db = "oa_t210_pp_task_complete";
    let pool = fresh_scratch(db).await;
    {
        let c = pool.get().await.expect("scratch 连接");
        c.execute(
            "INSERT INTO x_task (id, title, work, activity_token, person, task_status) \
             VALUES ('tk1', 't', 'w1', NULL, $1, 'active')",
            &[&ADMIN.to_string()],
        )
        .await
        .expect("seed activity_token IS NULL");
    }
    // 旧实现 panic at lib.rs:4205。
    let _ = task_complete(
        Extension(pool),
        Some(admin_session()),
        axum::extract::Path("tk1".to_string()),
        None,
    )
    .await
    .expect("task_complete 不得 panic");
    drop_scratch(db).await;
}

#[tokio::test]
async fn task_reject_null_activity_token_does_not_panic() {
    let db = "oa_t210_pp_task_reject";
    let pool = fresh_scratch(db).await;
    {
        let c = pool.get().await.expect("scratch 连接");
        c.execute(
            "INSERT INTO x_task (id, title, work, activity_token, person, task_status) \
             VALUES ('tk1', 't', 'w1', NULL, $1, 'active')",
            &[&ADMIN.to_string()],
        )
        .await
        .expect("seed activity_token IS NULL");
    }
    // 旧实现 panic at lib.rs:4328。
    let _ = task_reject(
        Extension(pool),
        Some(admin_session()),
        axum::extract::Path("tk1".to_string()),
        None,
    )
    .await
    .expect("task_reject 不得 panic");
    drop_scratch(db).await;
}

#[tokio::test]
async fn gateway_fork_null_transition_columns_do_not_panic() {
    let db = "oa_t210_pp_gateway_fork";
    let pool = fresh_scratch(db).await;
    {
        let c = pool.get().await.expect("scratch 连接");
        c.execute(
            "INSERT INTO x_work (id, title, process, creator) VALUES ('w1', 't', 'p', $1)",
            &[&ADMIN.to_string()],
        )
        .await
        .expect("seed x_work");
        c.execute(
            "INSERT INTO x_process_transition (id, work_id, to_activity, gateway_instance) \
             VALUES ('pt1', 'w1', NULL, 'g1')",
            &[],
        )
        .await
        .expect("seed to_activity IS NULL");
    }
    // 旧实现 panic at lib.rs:4510（work_id 与 to_activity 同列族）。
    let _ = gateway_fork(
        Extension(pool),
        Some(admin_session()),
        axum::extract::Path("g1".to_string()),
    )
    .await
    .expect("gateway_fork 不得 panic");
    drop_scratch(db).await;
}
