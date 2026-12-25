// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! t140：并发 / 原子性回归。
//!
//! 五项真实缺陷（均以多连接事务构造并发窗口）：
//! ① `task_complete` 先锁 x_task、终点分支再锁 x_work，与 `work_complete`
//!    （先 work 后 task）锁序相反 → PostgreSQL 40P01 死锁，客户端 500；
//! ② `work_complete` 取「未完成任务」不加锁，与 `task_complete` 并发时同一任务
//!    被插两条已办投影；
//! ③ `task_reject` 退回上一任务 `LIMIT 1` 无 `ORDER BY`，多条已完成任务时对象不确定；
//! ④ 数据面单键写入先查后改、无行锁 → 并发 lost update（检查结果过期后覆盖）；
//! ⑤ 数据面整体创建先查后插，并发同键撞 23505 → 500。
//!
//! 需要真实 PostgreSQL：`cargo test -p processplatform_service_processing --lib t140_`。

use std::time::Duration;

use axum::Json;
use axum::extract::{Extension, Path};
use deadpool_postgres::Pool;
use serde_json::{Value, json};
use shared::error::AppError;

const P: &str = "t140-person";

fn sess() -> shared::session::Session {
    shared::testing::test_session(P)
}

fn is_server_error(err: &AppError) -> bool {
    matches!(
        err,
        AppError::Internal
            | AppError::InternalWithSource { .. }
            | AppError::InternalAnyhow(_)
            | AppError::Database(_)
    )
}

async fn cleanup(pool: &Pool, prefix: &str) {
    let pattern = format!("{prefix}%");
    let c = pool.get().await.unwrap();
    c.execute(
        "DELETE FROM pp_c_taskcompleted WHERE xid LIKE $1 OR xjob LIKE $1",
        &[&pattern],
    )
    .await
    .unwrap();
    c.execute(
        "DELETE FROM x_record WHERE work_id LIKE $1 OR task_id LIKE $1",
        &[&pattern],
    )
    .await
    .unwrap();
    c.execute(
        "DELETE FROM x_workcompleted WHERE work_id LIKE $1",
        &[&pattern],
    )
    .await
    .unwrap();
    c.execute(
        "DELETE FROM x_task WHERE id LIKE $1 OR work LIKE $1",
        &[&pattern],
    )
    .await
    .unwrap();
    c.execute("DELETE FROM x_work WHERE id LIKE $1", &[&pattern])
        .await
        .unwrap();
    c.execute("DELETE FROM x_data WHERE bundle LIKE $1", &[&pattern])
        .await
        .unwrap();
}

async fn seed_work_task(pool: &Pool, work: &str, task: &str, token: &str) {
    let c = pool.get().await.unwrap();
    c.execute(
        "INSERT INTO x_work (id, title, process, application, work_status, creator) \
             VALUES ($1, 't140 work', 't140-proc', 't140-app', 'processing', $2)",
        &[&work, &P],
    )
    .await
    .unwrap();
    c.execute(
        "INSERT INTO x_task (id, title, work, activity, activity_token, person, task_status) \
             VALUES ($1, 't140 task', $2, 't140-act', $3, $4, 'active')",
        &[&task, &work, &token, &P],
    )
    .await
    .unwrap();
}

async fn seed_work(pool: &Pool, work: &str) {
    let c = pool.get().await.unwrap();
    c.execute(
            "INSERT INTO x_work (id, title, process, creator) VALUES ($1, 't140 work', 't140-proc', $2)",
            &[&work, &P],
        )
        .await
        .unwrap();
}

async fn xdata(pool: &Pool, bundle: &str) -> Value {
    let c = pool.get().await.unwrap();
    let raw: String = c
            .query_one(
                "SELECT COALESCE(data::text, '{}') AS d FROM x_data WHERE scope = 'work' AND bundle = $1",
                &[&bundle],
            )
            .await
            .unwrap()
            .get("d");
    serde_json::from_str(&raw).unwrap()
}

async fn projection_count(pool: &Pool, task: &str) -> i64 {
    let c = pool.get().await.unwrap();
    c.query_one(
        "SELECT COUNT(*) AS n FROM pp_c_taskcompleted WHERE xid = $1",
        &[&task],
    )
    .await
    .unwrap()
    .get("n")
}

/// ① 同一 work 的 task_complete 与 work_complete 并发：旧代码必死锁（40P01→500），
/// 新代码统一 work→task 锁序后串行化，只允许业务结果（Ok / BadRequest）。
#[tokio::test]
async fn t140_1_complete_paths_do_not_deadlock() {
    if !shared::testing::is_db_available().await {
        eprintln!("skip: PG unavailable");
        return;
    }
    let pool = shared::testing::test_pool();
    cleanup(&pool, "t140-1-").await;
    seed_work_task(&pool, "t140-1-w1", "t140-1-t1", "t140-1-tok1").await;

    let task = crate::task_complete(
        Extension(pool.clone()),
        Some(Extension(sess())),
        Path("t140-1-t1".to_string()),
        Some(Json(json!({ "opinion": "t140" }))),
    );
    let work = crate::work_complete(
        Extension(pool.clone()),
        Some(Extension(sess())),
        Path("t140-1-w1".to_string()),
    );
    let (task_res, work_res) = tokio::join!(task, work);

    if let Err(e) = &task_res {
        assert!(
            !is_server_error(e),
            "task_complete 不得因死锁返回 500：{e:?}"
        );
    }
    if let Err(e) = &work_res {
        assert!(
            !is_server_error(e),
            "work_complete 不得因死锁返回 500：{e:?}"
        );
    }
    assert!(
        task_res.is_ok() || work_res.is_ok(),
        "锁序统一后至少一方应完成业务"
    );
    cleanup(&pool, "t140-1-").await;
}

/// ② 另一个事务持锁完成任务期间，work_complete 不得再给同一任务插已办投影。
#[tokio::test]
async fn t140_2_work_complete_does_not_double_project() {
    if !shared::testing::is_db_available().await {
        eprintln!("skip: PG unavailable");
        return;
    }
    let pool = shared::testing::test_pool();
    cleanup(&pool, "t140-2-").await;
    seed_work_task(&pool, "t140-2-w2", "t140-2-t2", "t140-2-tok2").await;

    // 模拟 task_complete：先持任务行锁。
    let mut client = pool.get().await.unwrap();
    let tx = client.transaction().await.unwrap();
    tx.query_opt(
        "SELECT id FROM x_task WHERE id = $1 FOR UPDATE",
        &[&"t140-2-t2"],
    )
    .await
    .unwrap()
    .unwrap();

    let handler = crate::work_complete(
        Extension(pool.clone()),
        Some(Extension(sess())),
        Path("t140-2-w2".to_string()),
    );
    let manual = async move {
        // 给 work_complete 时间走到「取未完成任务」。
        tokio::time::sleep(Duration::from_millis(500)).await;
        crate::insert_taskcompleted_projection(
            &tx,
            "t140-2-t2",
            P,
            &crate::completed_time_now(),
            "completed",
        )
        .await
        .unwrap();
        tx.execute(
            "UPDATE x_task SET task_status = 'completed', end_time = NOW() WHERE id = $1",
            &[&"t140-2-t2"],
        )
        .await
        .unwrap();
        tx.commit().await.unwrap();
    };
    let (work_res, ()) = tokio::join!(handler, manual);
    assert!(work_res.is_ok(), "work_complete 应成功");

    assert_eq!(
        projection_count(&pool, "t140-2-t2").await,
        1,
        "同一任务只能有一条已办投影"
    );
    cleanup(&pool, "t140-2-").await;
}

/// ③ reject 退回「最近完成」的任务，而不是堆里先碰到的那条。
#[tokio::test]
async fn t140_3_reject_reactivates_latest_completed() {
    if !shared::testing::is_db_available().await {
        eprintln!("skip: PG unavailable");
        return;
    }
    let pool = shared::testing::test_pool();
    cleanup(&pool, "t140-3-").await;
    seed_work_task(&pool, "t140-3-w3", "t140-3-t3", "t140-3-tok3").await;
    let c = pool.get().await.unwrap();
    // 旧任务先插：无 ORDER BY 的 LIMIT 1 在堆序上先取到它。
    c.execute(
            "INSERT INTO x_task (id, title, work, activity, activity_token, person, task_status, end_time) \
             VALUES ('t140-3-old', 't140', 't140-3-w3', 't140-act', 't140-3-tok3', $1, 'completed', NOW() - INTERVAL '1 hour')",
            &[&P],
        )
        .await
        .unwrap();
    c.execute(
            "INSERT INTO x_task (id, title, work, activity, activity_token, person, task_status, end_time) \
             VALUES ('t140-3-new', 't140', 't140-3-w3', 't140-act', 't140-3-tok3', $1, 'completed', NOW())",
            &[&P],
        )
        .await
        .unwrap();

    let res = crate::task_reject(
        Extension(pool.clone()),
        Some(Extension(sess())),
        Path("t140-3-t3".to_string()),
        Some(Json(json!({ "reason": "t140" }))),
    )
    .await;
    assert!(res.is_ok(), "reject 应成功");

    let c = pool.get().await.unwrap();
    let new_status: String = c
        .query_one(
            "SELECT task_status FROM x_task WHERE id = 't140-3-new'",
            &[],
        )
        .await
        .unwrap()
        .get("task_status");
    let old_status: String = c
        .query_one(
            "SELECT task_status FROM x_task WHERE id = 't140-3-old'",
            &[],
        )
        .await
        .unwrap()
        .get("task_status");
    assert_eq!(new_status, "pending", "应退回最近完成的任务");
    assert_eq!(old_status, "completed", "更早完成的任务不得被退回");
    cleanup(&pool, "t140-3-").await;
}

/// ④ 另一事务持行锁写入同一键时，单键 create 必须在提交后看到该键并报错，
/// 而不是把并发写入覆盖掉。
#[tokio::test]
async fn t140_4_data_path_create_is_atomic() {
    if !shared::testing::is_db_available().await {
        eprintln!("skip: PG unavailable");
        return;
    }
    let pool = shared::testing::test_pool();
    cleanup(&pool, "t140-4-").await;
    seed_work(&pool, "t140-4-w4").await;
    let c = pool.get().await.unwrap();
    c.execute(
        "INSERT INTO x_data (scope, bundle, data) VALUES ('work', 't140-4-w4', '{}'::jsonb)",
        &[],
    )
    .await
    .unwrap();

    let mut client = pool.get().await.unwrap();
    let tx = client.transaction().await.unwrap();
    tx.execute(
            "UPDATE x_data SET data = jsonb_set(COALESCE(data, '{}'::jsonb), ARRAY['k'], '\"v1\"'::jsonb, true) \
             WHERE scope = 'work' AND bundle = 't140-4-w4'",
            &[],
        )
        .await
        .unwrap();

    let handler = crate::u2::data_work_create_path(
        Extension(pool.clone()),
        Some(Extension(sess())),
        Path(("t140-4-w4".to_string(), "k".to_string())),
        Json(json!("v2")),
    );
    let manual = async move {
        tokio::time::sleep(Duration::from_millis(500)).await;
        tx.commit().await.unwrap();
    };
    let (res, ()) = tokio::join!(handler, manual);

    let res = res.expect("单键创建不得 500");
    assert_eq!(
        res.0.r#type.as_deref(),
        Some("error"),
        "并发下已存在的键必须报错，不得假成功覆盖"
    );
    assert!(
        res.0
            .message
            .as_deref()
            .unwrap_or_default()
            .contains("already exist"),
        "错误文案应为已存在：{:?}",
        res.0.message
    );
    assert_eq!(
        xdata(&pool, "t140-4-w4").await["k"],
        json!("v1"),
        "不得覆盖并发事务写入的值（lost update）"
    );
    cleanup(&pool, "t140-4-").await;
}

/// ⑤ 并发同键整体创建：唯一键冲突必须收敛成业务错误，而不是 23505→500。
#[tokio::test]
async fn t140_5_data_create_maps_unique_conflict() {
    if !shared::testing::is_db_available().await {
        eprintln!("skip: PG unavailable");
        return;
    }
    let pool = shared::testing::test_pool();
    cleanup(&pool, "t140-5-").await;
    seed_work(&pool, "t140-5-w5").await;

    let mut client = pool.get().await.unwrap();
    let tx = client.transaction().await.unwrap();
    tx.execute(
        "INSERT INTO x_data (scope, bundle, data) VALUES ('work', 't140-5-w5', '{}'::jsonb)",
        &[],
    )
    .await
    .unwrap();

    let handler = crate::u2::data_work_create(
        Extension(pool.clone()),
        Some(Extension(sess())),
        Path("t140-5-w5".to_string()),
        Json(json!({ "a": 1 })),
    );
    let manual = async move {
        tokio::time::sleep(Duration::from_millis(500)).await;
        tx.commit().await.unwrap();
    };
    let (res, ()) = tokio::join!(handler, manual);

    let res = res.expect("唯一键冲突不得 500");
    assert_eq!(
        res.0.r#type.as_deref(),
        Some("error"),
        "并发创建应返回业务错误"
    );
    assert!(
        res.0
            .message
            .as_deref()
            .unwrap_or_default()
            .contains("already exist"),
        "错误文案应为已存在：{:?}",
        res.0.message
    );
    assert_eq!(
        xdata(&pool, "t140-5-w5").await,
        json!({}),
        "不得覆盖并发事务写入的数据"
    );
    cleanup(&pool, "t140-5-").await;
}
