// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! t491：附件列表端点的会话/归属门。
//!
//! 缺陷：`attachment_u2_list_work_work_id` 只取 `Path(work)`，无会话也无归属校验
//! ⇒ 任何人按 work id 就能列出他人 work 的附件元数据。
//!
//! 修后与同 work 的其它读端点同口径（`u4_work_read_access`：
//! admin ∪ x_work.creator ∪ 当前 x_task.person）：无会话 401、无关会话 403、
//! 发起人/当前办理人 200。

use axum::extract::{Extension, Path};
use deadpool_postgres::Pool;
use processplatform_assemble_surface::attachment_u2_list_work_work_id;

const SCRATCH: &str = "oa_t491_attachment_gate";
const CREATOR: &str = "t491-creator";
const HANDLER: &str = "t491-handler";
const STRANGER: &str = "t491-stranger";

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

fn session(person: &str) -> shared::session::Session {
    shared::session::Session {
        token: format!("t491-tok-{person}"),
        person_unique: person.to_string(),
        created_at: chrono::Utc::now().naive_utc(),
        expires_at: (chrono::Utc::now() + chrono::Duration::hours(1)).naive_utc(),
    }
}

async fn seed(pool: &Pool) {
    let c = pool.get().await.expect("scratch 连接");
    c.batch_execute(
        "INSERT INTO x_work (id, title, process, work_status, creator) \
           VALUES ('t491-work', 't491', 'p', 'pending', 't491-creator'); \
         INSERT INTO x_task (id, work, person, task_status, title) \
           VALUES ('t491-task', 't491-work', 't491-handler', 'active', 't491'); \
         INSERT INTO pp_c_attachment (id, \"xwork\", \"xname\") \
           VALUES ('t491-att', 't491-work', 'secret.txt');",
    )
    .await
    .expect("seed");
}

type CallResult =
    Result<axum::Json<shared::response::ActionResult<serde_json::Value>>, shared::error::AppError>;

async fn call(pool: Pool, person: Option<&str>) -> CallResult {
    let session = person.map(|p| Extension(session(p)));
    attachment_u2_list_work_work_id(Extension(pool), session, Path("t491-work".into())).await
}

#[tokio::test]
async fn attachment_list_work_requires_session_and_work_access() {
    let pool = fresh_scratch(SCRATCH).await;
    seed(&pool).await;

    // ① 无会话：必须 401，且不得返回附件元数据。
    let anon = call(pool.clone(), None).await;
    assert!(
        matches!(anon, Err(shared::error::AppError::Unauthorized)),
        "无会话必须 401：{:?}",
        anon.err()
    );

    // ② 无关会话：必须 403（不是 200，也不是 404 存在性泄露）。
    let stranger = call(pool.clone(), Some(STRANGER)).await;
    assert!(
        matches!(stranger, Err(shared::error::AppError::Forbidden)),
        "无关会话必须 403：{:?}",
        stranger.err()
    );

    // ③ 发起人可以读，且真的能拿到附件元数据。
    let by_creator = call(pool.clone(), Some(CREATOR))
        .await
        .expect("发起人应可读");
    let text = serde_json::to_string(&by_creator.0).expect("序列化");
    assert!(
        text.contains("secret.txt"),
        "发起人应看到附件元数据：{text}"
    );

    // ④ 当前办理人也可以读。
    let by_handler = call(pool.clone(), Some(HANDLER))
        .await
        .expect("当前办理人应可读");
    let text = serde_json::to_string(&by_handler.0).expect("序列化");
    assert!(
        text.contains("secret.txt"),
        "当前办理人应看到附件元数据：{text}"
    );

    drop_scratch(SCRATCH).await;
}
