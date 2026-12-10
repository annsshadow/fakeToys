// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! t107：流转记录读端点（`record/{job}/{job}`、`record/task/processing`、
//! `record/processing/{work}`、`record/terminate/{work}`）的会话门与归属收窄回归。
//!
//! 缺陷（真机）：这四个 handler 原先既无 `Session` 提取器，SQL 也没有归属谓词，
//! 任一登录用户传任意 job/work/task 值即可读到全库所有人的流转记录（含办理意见正文；
//! 真机 `record/complete/complete` 一次返回 718 行，creator 为 e2e_test）。
//!
//! 本文件用真库自证三类视角 + 一条反向对照：
//!   1. 匿名（`None` 会话）→ `AppError::Unauthorized`（401，先于任何 SQL）；
//!   2. 发起人 / 负责人本人 → 只看得到自己 work / task 下的记录，看不到他人 work 的行；
//!   3. 他人 → 403（`u4_require_work_owner` / `u4_task_read_row` 的严格归属），
//!      不存在的 work / task → 404（`u4_row_exists_error`），两者不混用；
//!   4. admin（真 `auth_role.name='admin'`）→ 仍按 `U4_ADMIN_EXISTS` 放行，
//!      与同文件 `record_id` 的 admin 口径一致（本 crate 既定 admin 旁路；
//!      t107 合同要求"admin 口径与 record_id 一致"，故不收紧成"admin 也不特赦"）。
//!
//! 需要真实 PostgreSQL：`cargo test -p processplatform_service_processing --lib`。
#[cfg(test)]
mod tests_u2 {
    use axum::extract::Extension;
    use axum::Json;
    use deadpool_postgres::Pool;
    use serde_json::json;
    use shared::error::AppError;

    const OWNER: &str = "t107-owner";
    const OTHER: &str = "t107-other";
    const INTRUDER: &str = "t107-intruder";
    const ADMIN: &str = "t107-admin";
    const WORK_OWNED: &str = "t107-wk-1";
    const WORK_OTHER: &str = "t107-wk-2";
    const TASK: &str = "t107-task-1";
    const ROLE_ADMIN: &str = "t107-role-admin";

    fn sess(person: &str) -> shared::session::Session {
        shared::testing::test_session(person)
    }

    /// `ActionResult` 未实现 `Debug`，不能用 `{res:?}` 断言，故用匹配辅助函数。
    fn expect_unauthorized<T>(res: Result<T, AppError>, what: &str) {
        match res {
            Err(AppError::Unauthorized) => {}
            Err(other) => panic!("{what}：期望 401，实得错误 {other:?}"),
            Ok(_) => panic!("{what}：期望 401，实得成功"),
        }
    }

    fn expect_forbidden<T>(res: Result<T, AppError>, what: &str) {
        match res {
            Err(AppError::Forbidden) => {}
            Err(other) => panic!("{what}：期望 403，实得错误 {other:?}"),
            Ok(_) => panic!("{what}：期望 403，实得成功"),
        }
    }

    fn expect_not_found<T>(res: Result<T, AppError>, what: &str) {
        match res {
            Err(AppError::NotFound) => {}
            Err(other) => panic!("{what}：期望 404，实得错误 {other:?}"),
            Ok(_) => panic!("{what}：期望 404，实得成功"),
        }
    }

    fn ids_of(res: &axum::Json<shared::response::ActionResult<serde_json::Value>>) -> Vec<String> {
        res.0
            .data
            .as_ref()
            .and_then(|d| d.as_array())
            .map(|rows| {
                rows.iter()
                    .filter_map(|r| r["id"].as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default()
    }

    async fn cleanup(pool: &Pool) {
        let c = pool.get().await.unwrap();
        c.execute("DELETE FROM x_record WHERE id LIKE 't107-%'", &[])
            .await
            .unwrap();
        c.execute("DELETE FROM x_task WHERE id LIKE 't107-%'", &[])
            .await
            .unwrap();
        c.execute("DELETE FROM x_work WHERE id LIKE 't107-%'", &[])
            .await
            .unwrap();
        for pid in [OWNER, OTHER, INTRUDER, ADMIN] {
            c.execute("DELETE FROM auth_person_role WHERE person_id = $1", &[&pid])
                .await
                .unwrap();
            c.execute("DELETE FROM auth_person WHERE id = $1", &[&pid])
                .await
                .unwrap();
        }
        c.execute("DELETE FROM auth_role WHERE id = $1", &[&ROLE_ADMIN])
            .await
            .unwrap();
    }

    /// 夹具：发起人各占一个 work；processing / terminate 记录分属两人；
    /// 另造一条挂在 TASK 上的 processing 记录，用来验证 task 键那条路径。
    async fn seed(pool: &Pool) {
        let c = pool.get().await.unwrap();
        c.execute(
            "INSERT INTO x_work (id, title, process, application, work_status, creator) \
             VALUES ($1, 't107 work owned', 't107', 't107', 'processing', $2), \
                    ($3, 't107 work other', 't107', 't107', 'processing', $4)",
            &[&WORK_OWNED, &OWNER, &WORK_OTHER, &OTHER],
        )
        .await
        .unwrap();
        c.execute(
            "INSERT INTO x_task (id, title, work, person, task_status) \
             VALUES ($1, 't107 task', $2, 't107-assignee', 'active')",
            &[&TASK, &WORK_OWNED],
        )
        .await
        .unwrap();
        c.execute(
            "INSERT INTO x_record (id, work_id, task_id, record_type, content, creator) \
             VALUES ('t107-rec-own-processing', $1, NULL, 'processing', 't107 own processing', $2), \
                    ('t107-rec-own-terminate', $1, NULL, 'terminate', 't107 own terminate', $2), \
                    ('t107-rec-task-processing', $1, $3, 'processing', 't107 task processing', $2), \
                    ('t107-rec-other-processing', $4, NULL, 'processing', 't107 other processing', $5), \
                    ('t107-rec-other-terminate', $4, NULL, 'terminate', 't107 other terminate', $5)",
            &[&WORK_OWNED, &OWNER, &TASK, &WORK_OTHER, &OTHER],
        )
        .await
        .unwrap();
        // 真 admin：is_admin / U4_ADMIN_EXISTS 按 auth_role.name='admin' 判定。
        c.execute(
            "INSERT INTO auth_role (id, name, disable) VALUES ($1, 'admin', false)",
            &[&ROLE_ADMIN],
        )
        .await
        .unwrap();
        shared::testing::upsert_fixture_person(&c, ADMIN, ADMIN, ADMIN).await;
        c.execute(
            "INSERT INTO auth_person_role (person_id, role_id, unit_id) \
             VALUES ($1, $2, 't107-unit') ON CONFLICT DO NOTHING",
            &[&ADMIN, &ROLE_ADMIN],
        )
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn record_reads_require_session_and_owner_real_db() {
        if !shared::testing::is_db_available().await {
            eprintln!("skip: PG unavailable");
            return;
        }
        let pool = shared::testing::test_pool();
        cleanup(&pool).await;
        seed(&pool).await;

        // ── ① 匿名：四个端点都必须 401，且先于任何 SQL（不依赖库内数据） ──
        expect_unauthorized(
            crate::record_work_processing(
                Extension(pool.clone()),
                None,
                axum::extract::Path(WORK_OWNED.to_string()),
            )
            .await,
            "匿名 record/processing",
        );
        expect_unauthorized(
            crate::record_work_terminate(
                Extension(pool.clone()),
                None,
                axum::extract::Path(WORK_OWNED.to_string()),
            )
            .await,
            "匿名 record/terminate",
        );
        expect_unauthorized(
            crate::record_job_job(
                Extension(pool.clone()),
                None,
                axum::extract::Path(("processing".to_string(), "processing".to_string())),
            )
            .await,
            "匿名 record/job/job",
        );
        expect_unauthorized(
            crate::record_task_processing(
                Extension(pool.clone()),
                None,
                Json(json!({ "taskId": TASK })),
            )
            .await,
            "匿名 record/task/processing",
        );

        // ── ② record/processing/{work}：本人 work 可读、他人 work 403 ──
        let own = crate::record_work_processing(
            Extension(pool.clone()),
            Some(Extension(sess(OWNER))),
            axum::extract::Path(WORK_OWNED.to_string()),
        )
        .await
        .expect("发起人读自己 work 的 processing 必须成功");
        let own_ids = ids_of(&own);
        assert!(
            own_ids.contains(&"t107-rec-own-processing".to_string()),
            "本人 work 的 processing 必须可见: {own_ids:?}"
        );
        assert!(
            !own_ids.iter().any(|id| id.starts_with("t107-rec-other")),
            "不得出现他人 work 的记录: {own_ids:?}"
        );
        assert_eq!(
            own.0.count,
            Some(own_ids.len() as i64),
            "legacy_success count 必须是本批行数"
        );

        expect_forbidden(
            crate::record_work_processing(
                Extension(pool.clone()),
                Some(Extension(sess(OWNER))),
                axum::extract::Path(WORK_OTHER.to_string()),
            )
            .await,
            "非发起人读他人 work 的 processing",
        );
        expect_forbidden(
            crate::record_work_processing(
                Extension(pool.clone()),
                Some(Extension(sess(INTRUDER))),
                axum::extract::Path(WORK_OWNED.to_string()),
            )
            .await,
            "无归属会话读他人 work 的 processing",
        );

        // ── ③ record/terminate/{work}：同口径 ──
        let own_term = crate::record_work_terminate(
            Extension(pool.clone()),
            Some(Extension(sess(OWNER))),
            axum::extract::Path(WORK_OWNED.to_string()),
        )
        .await
        .expect("发起人读自己 work 的 terminate 必须成功");
        let own_term_ids = ids_of(&own_term);
        assert!(
            own_term_ids.contains(&"t107-rec-own-terminate".to_string()),
            "本人 work 的 terminate 必须可见: {own_term_ids:?}"
        );
        assert!(
            !own_term_ids.iter().any(|id| id.starts_with("t107-rec-other")),
            "terminate 不得出现他人 work 的记录: {own_term_ids:?}"
        );
        expect_forbidden(
            crate::record_work_terminate(
                Extension(pool.clone()),
                Some(Extension(sess(OWNER))),
                axum::extract::Path(WORK_OTHER.to_string()),
            )
            .await,
            "非发起人读他人 work 的 terminate",
        );

        // ── ④ record/task/processing：task 归属（负责人或 work 发起人）──
        let own_task = crate::record_task_processing(
            Extension(pool.clone()),
            Some(Extension(sess(OWNER))),
            Json(json!({ "taskId": TASK })),
        )
        .await
        .expect("work 发起人读自己 work 下 task 的 processing 必须成功");
        let own_task_ids = ids_of(&own_task);
        assert_eq!(
            own_task_ids,
            vec!["t107-rec-task-processing".to_string()],
            "task 维度只应回该 task 的 processing 行: {own_task_ids:?}"
        );

        expect_forbidden(
            crate::record_task_processing(
                Extension(pool.clone()),
                Some(Extension(sess(INTRUDER))),
                Json(json!({ "taskId": TASK })),
            )
            .await,
            "无归属会话读他人 task 的 processing",
        );
        expect_not_found(
            crate::record_task_processing(
                Extension(pool.clone()),
                Some(Extension(sess(OWNER))),
                Json(json!({ "taskId": "t107-task-missing" })),
            )
            .await,
            "不存在的 task 读 processing（不伪装成空列表）",
        );

        // 空 taskId：无归属可判，维持空数组成功信封（不引入 404 噪点）
        let empty_task = crate::record_task_processing(
            Extension(pool.clone()),
            Some(Extension(sess(OWNER))),
            Json(json!({})),
        )
        .await
        .expect("空 taskId 仍是成功信封");
        assert!(ids_of(&empty_task).is_empty());
        assert_eq!(empty_task.0.count, Some(0));

        // ── ⑤ record/{job}/{job}：job 段实为 record_type，只能按 creator 行级收窄 ──
        let own_job = crate::record_job_job(
            Extension(pool.clone()),
            Some(Extension(sess(OWNER))),
            axum::extract::Path(("processing".to_string(), "processing".to_string())),
        )
        .await
        .expect("本人读 processing 记录必须成功");
        let own_job_ids = ids_of(&own_job);
        assert!(
            own_job_ids
                .iter()
                .all(|id| !id.starts_with("t107-rec-other")),
            "按 record_type 取数时不得夹带他人记录: {own_job_ids:?}"
        );

        let intruder_job = crate::record_job_job(
            Extension(pool.clone()),
            Some(Extension(sess(INTRUDER))),
            axum::extract::Path(("processing".to_string(), "processing".to_string())),
        )
        .await
        .expect("无归属会话读 processing 仍应成功（结果为空）");
        let intruder_ids = ids_of(&intruder_job);
        assert!(
            !intruder_ids.iter().any(|id| id.starts_with("t107-rec-")),
            "无归属会话不得读到 t107 夹具行: {intruder_ids:?}"
        );

        // ── ⑥ 反向对照：真 admin 走 U4_ADMIN_EXISTS，口径与 record_id 一致 ──
        let admin_job = crate::record_job_job(
            Extension(pool.clone()),
            Some(Extension(sess(ADMIN))),
            axum::extract::Path(("processing".to_string(), "processing".to_string())),
        )
        .await
        .expect("admin 读 processing 必须成功");
        let admin_ids = ids_of(&admin_job);
        assert!(
            admin_ids.contains(&"t107-rec-other-processing".to_string()),
            "admin 按同族口径应可读他人记录（与 record_id 一致）: {admin_ids:?}"
        );

        let admin_other_work = crate::record_work_processing(
            Extension(pool.clone()),
            Some(Extension(sess(ADMIN))),
            axum::extract::Path(WORK_OTHER.to_string()),
        )
        .await
        .expect("admin 读他人 work 的 processing 必须成功（require_owner 的 admin 旁路）");
        assert!(
            ids_of(&admin_other_work).contains(&"t107-rec-other-processing".to_string()),
            "admin 读他人 work 应可见其记录"
        );

        cleanup(&pool).await;
    }
}
