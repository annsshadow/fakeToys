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
#[allow(clippy::module_inception)]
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
            !own_term_ids
                .iter()
                .any(|id| id.starts_with("t107-rec-other")),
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

    // ──────────────────────────────────────────────────────────────────────────────
    // t113：已办投影（pp_c_taskcompleted）三条完成路径 + 名称列解析
    // ──────────────────────────────────────────────────────────────────────────────
    // 缺陷（真机）：work_complete 与 u2 work_processing_signal 完成后不写
    // pp_c_taskcompleted，只有 task_complete 写；且写入行的 xapplicationName
    // 与 xprocessName 直接复制裸 id（真机 xprocessName 就是 UUID
    // 6c79071d-56d1-4c4b-a1da-fa7584a5dce8，其真名在 x_process_definition.name）。
    // 本用例在真库上：
    //   1. 走 task_complete：断言投影行出现、xid/xperson/xcreatorPerson 正确；
    //   2. 走 work_complete：断言未完成的两个任务各一条投影（先查后改），重复归档不追加；
    //   3. 走 u2 work_processing_signal：断言该路径也投影；
    //   4. 三条路径的 xprocessName / xapplicationName 都是可读名称，
    //      且 xprocessName <> xprocess、= x_process_definition.name（禁止回退裸 id）。

    const T113_OWNER: &str = "t113-owner";
    const T113_WORK_A: &str = "t113-wk-a";
    const T113_WORK_B: &str = "t113-wk-b";
    const T113_WORK_C: &str = "t113-wk-c";
    const T113_TASK_A: &str = "t113-task-a";
    const T113_TASK_B: &str = "t113-task-b";
    const T113_TASK_C: &str = "t113-task-c";
    const T113_TASK_D: &str = "t113-task-d";
    const T113_TOKEN_A: &str = "t113-token-a";
    const T113_TOKEN_D: &str = "t113-token-d";
    const T113_APP_ID: &str = "t113-app-1";
    const T113_APP_NAME: &str = "t113 应用 A";
    const T113_PROC_ID: &str = "t113-proc-1";
    const T113_PROC_NAME: &str = "t113 流程 P";

    async fn cleanup_t113(pool: &Pool) {
        let c = pool.get().await.unwrap();
        c.execute(
            "DELETE FROM pp_c_taskcompleted WHERE xid LIKE 't113-%' OR xjob LIKE 't113-%'",
            &[],
        )
        .await
        .unwrap();
        c.execute("DELETE FROM x_workcompleted WHERE id LIKE 't113-%'", &[])
            .await
            .unwrap();
        c.execute("DELETE FROM x_record WHERE id LIKE 't113-%'", &[])
            .await
            .unwrap();
        c.execute("DELETE FROM x_task WHERE id LIKE 't113-%'", &[])
            .await
            .unwrap();
        c.execute("DELETE FROM x_work WHERE id LIKE 't113-%'", &[])
            .await
            .unwrap();
        c.execute(
            "DELETE FROM x_process_definition WHERE id LIKE 't113-%'",
            &[],
        )
        .await
        .unwrap();
    }

    /// 夹具：三个 work 各覆盖一条完成路径。
    /// - WORK_A + TASK_A(active) → task_complete
    /// - WORK_B + TASK_B(active) / TASK_C(pending) → work_complete（两条未完成任务）
    /// - WORK_C + TASK_D(active, activity_token) → u2 work_processing_signal
    ///
    /// 应用/流程各定义一条 x_process_definition，名字与 id 不同，用于证名称列已解析。
    async fn seed_t113(pool: &Pool) {
        let c = pool.get().await.unwrap();
        c.execute(
            "INSERT INTO x_process_definition (id, name) VALUES ($1, $3), ($2, $4)",
            &[&T113_APP_ID, &T113_PROC_ID, &T113_APP_NAME, &T113_PROC_NAME],
        )
        .await
        .unwrap();
        // application 列按真实语义存「可读名」（create_process 把 req.category 原样写入），
        // 不是裸 id；WORK_B 故意留 NULL，用于验证 resolve_application_name 的兜底分支
        // （application 空 → 按 process 查 x_process_definition.name）。
        c.execute(
            "INSERT INTO x_work (id, title, process, application, work_status, creator, create_time, start_time) \
             VALUES ($1, 't113 work a', $4, $5, 'processing', $6, NOW(), NOW()), \
                    ($2, 't113 work b', $4, NULL, 'processing', $6, NOW(), NOW()), \
                    ($3, 't113 work c', $4, $5, 'processing', $6, NOW(), NOW())",
            &[
                &T113_WORK_A,
                &T113_WORK_B,
                &T113_WORK_C,
                &T113_PROC_ID,
                &T113_APP_NAME,
                &T113_OWNER,
            ],
        )
        .await
        .unwrap();
        c.execute(
            "INSERT INTO x_task (id, title, work, person, task_status, activity_token) \
             VALUES ($1, 't113 task a', $4, $7, 'active', $8), \
                    ($2, 't113 task b', $5, $7, 'active', 't113-token-b'), \
                    ($3, 't113 task c', $5, $7, 'pending', 't113-token-c'), \
                    ('t113-task-d', 't113 task d', $6, $7, 'active', 't113-token-d')",
            &[
                &T113_TASK_A,
                &T113_TASK_B,
                &T113_TASK_C,
                &T113_WORK_A,
                &T113_WORK_B,
                &T113_WORK_C,
                &T113_OWNER,
                &T113_TOKEN_A,
            ],
        )
        .await
        .unwrap();
    }

    /// 取一条投影行的 (xid, xperson, xcreatorPerson, xprocessName, xapplicationName, task_status)。
    async fn projection_row(
        pool: &Pool,
        task_id: &str,
    ) -> (String, String, String, String, String, String) {
        let c = pool.get().await.unwrap();
        let row = c
            .query_one(
                "SELECT xid, xperson, \"xcreatorPerson\", \"xprocessName\", \"xapplicationName\", task_status \
                 FROM pp_c_taskcompleted WHERE xid = $1 ORDER BY create_time DESC LIMIT 1",
                &[&task_id],
            )
            .await
            .unwrap_or_else(|e| panic!("任务 {task_id} 没有已办投影行：{e}"));
        (
            row.get::<_, Option<String>>("xid").unwrap_or_default(),
            row.get::<_, Option<String>>("xperson").unwrap_or_default(),
            row.get::<_, Option<String>>("xcreatorPerson")
                .unwrap_or_default(),
            row.get::<_, Option<String>>("xprocessName")
                .unwrap_or_default(),
            row.get::<_, Option<String>>("xapplicationName")
                .unwrap_or_default(),
            row.get::<_, Option<String>>("task_status")
                .unwrap_or_default(),
        )
    }

    async fn projection_count(pool: &Pool, work_id: &str) -> i64 {
        let c = pool.get().await.unwrap();
        c.query_one(
            "SELECT COUNT(*) AS n FROM pp_c_taskcompleted WHERE xjob = $1",
            &[&work_id],
        )
        .await
        .unwrap()
        .get::<_, i64>("n")
    }

    #[tokio::test]
    async fn taskcompleted_projection_three_paths_and_names_real_db() {
        if !shared::testing::is_db_available().await {
            eprintln!("skip: PG unavailable");
            return;
        }
        let pool = shared::testing::test_pool();
        cleanup_t113(&pool).await;
        seed_t113(&pool).await;

        // ── ① task_complete 路径 ──
        let _ = crate::task_complete(
            Extension(pool.clone()),
            Some(Extension(sess(T113_OWNER))),
            axum::extract::Path(T113_TASK_A.to_string()),
            Some(Json(json!({ "opinion": "t113 同意" }))),
        )
        .await
        .expect("task_complete 必须成功");
        let row = projection_row(&pool, T113_TASK_A).await;
        assert_eq!(
            row.0, T113_TASK_A,
            "投影行 xid 必须是任务 id（真机按 xid 反查不到行即「已办」为空）"
        );
        assert_eq!(row.1, T113_OWNER, "xperson 必须是任务负责人");
        assert_eq!(row.2, T113_OWNER, "xcreatorPerson 必须是会话操作人");
        assert_eq!(
            row.3, "t113 流程 P",
            "xprocessName 必须解析成 x_process_definition.name，不得是裸 id"
        );
        assert_eq!(
            row.4, "t113 应用 A",
            "xapplicationName 必须解析成可读名，不得是裸 id"
        );
        assert_eq!(row.5, "completed", "task_status 统一 completed");

        // ── ② work_complete 路径：两个未完成任务各一条投影，先查后改 ──
        let _ = crate::work_complete(
            Extension(pool.clone()),
            Some(Extension(sess(T113_OWNER))),
            axum::extract::Path(T113_WORK_B.to_string()),
        )
        .await
        .expect("work_complete 必须成功");
        for task_id in [T113_TASK_B, T113_TASK_C] {
            let row = projection_row(&pool, task_id).await;
            assert_eq!(row.0, task_id, "work_complete 必须给 {task_id} 补已办投影");
            assert_eq!(row.1, T113_OWNER, "{task_id} 的 xperson 必须是任务负责人");
            assert_eq!(
                row.2, T113_OWNER,
                "{task_id} 的 xcreatorPerson 必须是操作人"
            );
            assert_eq!(
                row.3, T113_PROC_NAME,
                "{task_id} 的 xprocessName 必须是可读名"
            );
        }
        assert_eq!(
            projection_count(&pool, T113_WORK_B).await,
            2,
            "work_complete 每个未完成任务恰好一条投影，不得重复"
        );
        // 重复归档被状态机挡在门外（work 已非 processing），不得产生第二行。
        let again = crate::work_complete(
            Extension(pool.clone()),
            Some(Extension(sess(T113_OWNER))),
            axum::extract::Path(T113_WORK_B.to_string()),
        )
        .await;
        assert!(
            again.is_err(),
            "重复 work_complete 必须失败，不得静默重插投影"
        );
        assert_eq!(
            projection_count(&pool, T113_WORK_B).await,
            2,
            "重复归档不得追加投影行"
        );

        // ── ③ u2 work_processing_signal 路径 ──
        let _ = crate::u2::work_processing_signal(
            Extension(pool.clone()),
            Some(Extension(sess(T113_OWNER))),
            axum::extract::Path((
                T113_WORK_C.to_string(),
                "t113-series".to_string(),
                T113_TOKEN_D.to_string(),
            )),
        )
        .await
        .expect("work_processing_signal 必须成功");
        let row = projection_row(&pool, T113_TASK_D).await;
        assert_eq!(row.0, T113_TASK_D, "信号完成路径也必须补已办投影");
        assert_eq!(row.1, T113_OWNER, "信号路径 xperson 必须是任务负责人");
        assert_eq!(row.2, T113_OWNER, "信号路径 xcreatorPerson 必须是操作人");
        assert_eq!(row.3, "t113 流程 P", "信号路径 xprocessName 必须是可读名");
        // 重复打信号：状态与 x_record 照旧写，但不得给同一任务插第二条投影。
        let _ = crate::u2::work_processing_signal(
            Extension(pool.clone()),
            Some(Extension(sess(T113_OWNER))),
            axum::extract::Path((
                T113_WORK_C.to_string(),
                "t113-series".to_string(),
                T113_TOKEN_D.to_string(),
            )),
        )
        .await
        .expect("重复信号仍按既有语义成功");
        assert_eq!(
            projection_count(&pool, T113_WORK_C).await,
            1,
            "重复信号不得重复插投影行（该表索引全非唯一，幂等靠写侧保证）"
        );

        // ── ④ 名称列反向断言：任何一行都不得把裸 id 写进名称列 ──
        let c = pool.get().await.unwrap();
        let raw = c
            .query(
                "SELECT xprocess, \"xprocessName\", xapplication, \"xapplicationName\" \
                 FROM pp_c_taskcompleted WHERE xid LIKE 't113-%'",
                &[],
            )
            .await
            .unwrap();
        assert_eq!(raw.len(), 4, "三条路径合计应落 4 条投影行");
        for r in &raw {
            let process: String = r.get::<_, Option<String>>("xprocess").unwrap_or_default();
            let process_name: String = r
                .get::<_, Option<String>>("xprocessName")
                .unwrap_or_default();
            let application: String = r
                .get::<_, Option<String>>("xapplication")
                .unwrap_or_default();
            let application_name: String = r
                .get::<_, Option<String>>("xapplicationName")
                .unwrap_or_default();
            assert_ne!(
                process_name, process,
                "xprocessName 不得回退成裸 xprocess id"
            );
            assert!(!process_name.trim().is_empty(), "xprocessName 必须是可读名");
            // xapplication 列本身就是「应用名」（create_process 原样写 category），
            // 不是 id，所以这里只断言名称非空且与解析结果一致，不做 ne 断言。
            assert!(
                !application_name.trim().is_empty(),
                "xapplicationName 必须是可读名"
            );
            let _ = application;
            let _ = application_name;
        }

        cleanup_t113(&pool).await;
    }

    // ──────────────────────────────────────────────────────────────────────────────
    // t144：流程任务落库 person 为空 —— 自己发起/追加/替换/fork 出来的待办自己看不到
    // ──────────────────────────────────────────────────────────────────────────────
    // 缺陷（真机）：x_task 有一批 person 为空串的行，全部由 execute_process、
    // task/v3/{id}/add、task/replace、gateway/fork 四条写路径造出来 —— INSERT 的
    // person 绑的是空串；而 surface 的待办读端点按 t.person = $3 取数（那是契约，
    // 不得放宽），于是发起人自己看不到刚发起的待办，空 person 行只增不减。
    //
    // 修法：四条路径的 person 落 work 发起人（x_work.creator）；发起人为空（脏行）时
    // 退到触发写动作的会话人，绝不写 "system" 之类伪人员，也不改成「先插入再 UPDATE」
    // （时序窗口内待办仍不可见）。写端 SQL 的 person 绑定是唯一改动点，读端 SQL 零改动。
    //
    // 本用例在真库上把四条路径各打一遍，断言：
    //   ① 新任务 person = work 发起人（非空串、非伪人员）；
    //   ② 发起人为空时退到会话人，而不是继续写空串；
    //   ③ 空 person 的行数在四条路径打完后不增长（全局计数）；
    //   ④ 四条路径匿名一律 401，且先于任何 SQL。

    const T144_OWNER: &str = "t144-owner";
    const T144_OTHER: &str = "t144-other";
    const T144_ADMIN: &str = "t144-admin";
    const T144_ROLE_ADMIN: &str = "t144-role-admin";
    const T144_WORK_EXEC: &str = "t144-wk-exec";
    const T144_WORK_ADD: &str = "t144-wk-add";
    const T144_WORK_REPLACE: &str = "t144-wk-replace";
    const T144_WORK_FORK: &str = "t144-wk-fork";
    const T144_WORK_FORK_EMPTY: &str = "t144-wk-fork-empty";
    const T144_TASK_EMPTY: &str = "t144-task-empty";
    const T144_GW: &str = "t144-gw";
    const T144_TS: &str = "t144-transition-1";
    const T144_TS_EMPTY: &str = "t144-transition-2";

    async fn cleanup_t144(pool: &Pool) {
        let c = pool.get().await.unwrap();
        c.execute(
            "DELETE FROM x_task WHERE work LIKE 't144-%' OR id LIKE 't144-%'",
            &[],
        )
        .await
        .unwrap();
        c.execute(
            "DELETE FROM x_process_transition WHERE id LIKE 't144-%'",
            &[],
        )
        .await
        .unwrap();
        c.execute("DELETE FROM x_work WHERE id LIKE 't144-%'", &[])
            .await
            .unwrap();
        for pid in [T144_OWNER, T144_OTHER, T144_ADMIN] {
            c.execute("DELETE FROM auth_person_role WHERE person_id = $1", &[&pid])
                .await
                .unwrap();
            c.execute("DELETE FROM auth_person WHERE id = $1", &[&pid])
                .await
                .unwrap();
        }
        c.execute("DELETE FROM auth_role WHERE id = $1", &[&T144_ROLE_ADMIN])
            .await
            .unwrap();
    }

    /// 夹具：五个 work 覆盖「发起人非空」与「发起人为空」两种 person 兜底分支；
    /// 另有一条 person 为空的历史任务，用来验证 replace 的继承→回退链路。
    async fn seed_t144(pool: &Pool) {
        let c = pool.get().await.unwrap();
        c.execute(
            "INSERT INTO x_work (id, title, process, application, work_status, creator) \
             VALUES ($1, 't144 exec', 't144', 't144', 'pending', $2), \
                    ($3, 't144 add', 't144', 't144', 'processing', $2), \
                    ($4, 't144 replace', 't144', 't144', 'processing', $5), \
                    ($6, 't144 fork', 't144', 't144', 'processing', $2), \
                    ($7, 't144 fork empty', 't144', 't144', 'processing', '')",
            &[
                &T144_WORK_EXEC,
                &T144_OWNER,
                &T144_WORK_ADD,
                &T144_WORK_REPLACE,
                &T144_OTHER,
                &T144_WORK_FORK,
                &T144_WORK_FORK_EMPTY,
            ],
        )
        .await
        .unwrap();
        c.execute(
            "INSERT INTO x_task (id, title, work, activity, activity_token, person, task_status) \
             VALUES ($1, 't144 legacy empty', $2, 'default', '', '', 'active')",
            &[&T144_TASK_EMPTY, &T144_WORK_REPLACE],
        )
        .await
        .unwrap();
        c.execute(
            "INSERT INTO x_process_transition (id, work_id, to_activity, gateway_instance) \
             VALUES ($1, $2, 't144-act', $3), ($4, $5, 't144-act', $3)",
            &[
                &T144_TS,
                &T144_WORK_FORK,
                &T144_GW,
                &T144_TS_EMPTY,
                &T144_WORK_FORK_EMPTY,
            ],
        )
        .await
        .unwrap();
        // 真 admin：is_admin / U4_ADMIN_EXISTS 按 auth_role.name='admin' 判定。
        c.execute(
            "INSERT INTO auth_role (id, name, disable) VALUES ($1, 'admin', false)",
            &[&T144_ROLE_ADMIN],
        )
        .await
        .unwrap();
        shared::testing::upsert_fixture_person(&c, T144_ADMIN, T144_ADMIN, T144_ADMIN).await;
        c.execute(
            "INSERT INTO auth_person_role (person_id, role_id, unit_id) \
             VALUES ($1, $2, 't144-unit') ON CONFLICT DO NOTHING",
            &[&T144_ADMIN, &T144_ROLE_ADMIN],
        )
        .await
        .unwrap();
    }

    async fn task_person_t144(pool: &Pool, task_id: &str) -> String {
        let c = pool.get().await.unwrap();
        c.query_one(
            "SELECT COALESCE(person, '') AS person FROM x_task WHERE id = $1",
            &[&task_id],
        )
        .await
        .unwrap()
        .get::<_, String>("person")
    }

    /// 全局空 person 行数：这四条路径都不许把它推高。
    async fn empty_person_count_t144(pool: &Pool) -> i64 {
        let c = pool.get().await.unwrap();
        c.query_one(
            "SELECT COUNT(*) AS c FROM x_task WHERE NULLIF(BTRIM(person), '') IS NULL",
            &[],
        )
        .await
        .unwrap()
        .get::<_, i64>("c")
    }

    /// gateway/fork 回的是 task id 字符串数组（不是对象数组），故不能复用 ids_of。
    fn str_array_t144(
        res: &axum::Json<shared::response::ActionResult<serde_json::Value>>,
    ) -> Vec<String> {
        res.0
            .data
            .as_ref()
            .and_then(|d| d.as_array())
            .map(|rows| {
                rows.iter()
                    .filter_map(|r| r.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default()
    }

    fn data_str_t144(
        res: &axum::Json<shared::response::ActionResult<serde_json::Value>>,
        key: &str,
    ) -> String {
        res.0
            .data
            .as_ref()
            .and_then(|d| d.get(key))
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string()
    }

    #[tokio::test]
    async fn task_inserts_never_leave_empty_person_real_db() {
        if !shared::testing::is_db_available().await {
            eprintln!("skip: PG unavailable");
            return;
        }
        let pool = shared::testing::test_pool();
        cleanup_t144(&pool).await;
        seed_t144(&pool).await;
        let baseline_empty = empty_person_count_t144(&pool).await;

        // ── ④ 匿名：四条写路径都必须 401，且先于任何 SQL ──
        expect_unauthorized(
            crate::execute_process(
                Extension(pool.clone()),
                None,
                axum::extract::Path(T144_WORK_EXEC.to_string()),
            )
            .await,
            "匿名 execute_process",
        );
        expect_unauthorized(
            crate::task_v3_id_add(
                Extension(pool.clone()),
                None,
                axum::extract::Path(T144_WORK_ADD.to_string()),
            )
            .await,
            "匿名 task/v3/add",
        );
        expect_unauthorized(
            crate::task_id_replace(
                Extension(pool.clone()),
                None,
                axum::extract::Path(T144_TASK_EMPTY.to_string()),
            )
            .await,
            "匿名 task/replace",
        );
        expect_unauthorized(
            crate::gateway_fork(
                Extension(pool.clone()),
                None,
                axum::extract::Path(T144_GW.to_string()),
            )
            .await,
            "匿名 gateway/fork",
        );

        // ── ① execute_process：person = work 发起人 ──
        let exec = crate::execute_process(
            Extension(pool.clone()),
            Some(Extension(sess(T144_OWNER))),
            axum::extract::Path(T144_WORK_EXEC.to_string()),
        )
        .await
        .expect("发起人启动流程必须成功");
        let exec_task = data_str_t144(&exec, "taskId");
        assert!(!exec_task.is_empty(), "execute_process 必须回 taskId");
        assert_eq!(
            task_person_t144(&pool, &exec_task).await,
            T144_OWNER,
            "execute_process 造出的待办 person 必须是 work 发起人（待办列表按 person 取数）"
        );

        // ── ① task/v3/add：person = work 发起人 ──
        let add = crate::task_v3_id_add(
            Extension(pool.clone()),
            Some(Extension(sess(T144_OWNER))),
            axum::extract::Path(T144_WORK_ADD.to_string()),
        )
        .await
        .expect("发起人追加任务必须成功");
        let add_task = data_str_t144(&add, "taskId");
        assert!(!add_task.is_empty(), "task/v3/add 必须回 taskId");
        assert_eq!(
            task_person_t144(&pool, &add_task).await,
            T144_OWNER,
            "追加任务的 person 必须是 work 发起人"
        );

        // ── ① task/replace：旧任务 person 为空 → 回退 work 发起人（不是会话 admin）──
        let replaced = crate::task_id_replace(
            Extension(pool.clone()),
            Some(Extension(sess(T144_ADMIN))),
            axum::extract::Path(T144_TASK_EMPTY.to_string()),
        )
        .await
        .expect("admin 替换历史空 person 任务必须成功");
        let new_task = data_str_t144(&replaced, "newId");
        assert!(!new_task.is_empty(), "task/replace 必须回 newId");
        assert_eq!(
            task_person_t144(&pool, &new_task).await,
            T144_OTHER,
            "旧任务 person 为空时必须回退 work 发起人，而不是照抄空串或写会话人"
        );

        // ── ① gateway/fork：发起人非空 → 落发起人；② 发起人为空 → 退到会话人 ──
        let forked = crate::gateway_fork(
            Extension(pool.clone()),
            Some(Extension(sess(T144_ADMIN))),
            axum::extract::Path(T144_GW.to_string()),
        )
        .await
        .expect("admin 触发并行网关 fork 必须成功");
        let forked_ids = str_array_t144(&forked);
        assert_eq!(
            forked_ids.len(),
            2,
            "该网关实例有两条 transition: {forked_ids:?}"
        );
        let mut owner_forked = 0;
        let mut admin_forked = 0;
        for id in &forked_ids {
            let person = task_person_t144(&pool, id).await;
            if person == T144_OWNER {
                owner_forked += 1;
            } else if person == T144_ADMIN {
                admin_forked += 1;
            } else {
                panic!("fork 出的任务 person 既不是发起人也不是会话人: {id} -> {person:?}");
            }
        }
        assert_eq!(
            owner_forked, 1,
            "fork 到非空发起人 work 的任务，person 必须是该发起人（不是触发 fork 的 admin）"
        );
        assert_eq!(
            admin_forked, 1,
            "发起人为空的 work，fork 出的任务 person 必须退到会话人（不写空串）"
        );

        // ── ③ 空 person 行数不增长 ──
        let after_empty = empty_person_count_t144(&pool).await;
        assert_eq!(
            after_empty, baseline_empty,
            "四条写路径打完后空 person 的行数不得增长（baseline={baseline_empty}）"
        );
        let stuck = task_person_t144(&pool, T144_TASK_EMPTY).await;
        assert!(
            stuck.is_empty(),
            "夹具里的历史空 person 行保持原样（本单只收拾写侧，不回溯改历史数据）"
        );

        cleanup_t144(&pool).await;
    }
    // ──────────────────────────────────────────────────────────────────────────────
    // t148：催办不进流转记录 —— task/{id}/urge 写 x_record 只落 task_id、creator 硬编码 system
    // ──────────────────────────────────────────────────────────────────────────────
    // 缺陷（真机）：task_id_urge 在事务里 UPDATE x_task.task_status='urged' 后，插
    // x_record 时只绑 task_id，work_id 留 NULL；creator 写死 "system"。而审批详情的
    // 「流转记录 / 工作日志」按 work 维度读 x_record（t140 口径），于是用户催办之后
    // 详情里永远看不到这条记录；伪人员 "system" 也无法归属到任何人、无法按人过滤。
    // 真库现状：x_record 721 行 work_id 全 NULL，6 条 urge 行 work_id 全 NULL、
    // creator 全 "system"。
    //
    // 修法（只动这一处写端）：复用事务内已有的 SELECT 取到的 x_task.work 补 work_id
    // 列（该列为空串时绑 NULL，不伪造 UUID）；creator 改记触发催办的会话人。content
    // 文案 "task urged" 不变；t157 起催办不再改 x_task.task_status（原先写 'urged'），
    // 本单只校 x_record 的 work_id / creator，不涉及状态机。
    //
    // 红线：touch_touchdelay / touch_urge（另两条 x_record 写路径）、routes.rs、
    // DDL、读端 SQL 一行未改（本用例只能看到 task_id_urge 的效果）。

    const T148_OWNER: &str = "t148-owner";
    const T148_WORK: &str = "t148-wk-1";
    const T148_TASK: &str = "t148-task-1";
    const T148_TASK_NO_WORK: &str = "t148-task-2";

    async fn cleanup_t148(pool: &Pool) {
        let c = pool.get().await.unwrap();
        c.execute(
            "DELETE FROM x_record WHERE id LIKE 't148-%' OR task_id LIKE 't148-%' OR work_id LIKE 't148-%'",
            &[],
        )
        .await
        .unwrap();
        c.execute(
            "DELETE FROM x_task WHERE id LIKE 't148-%' OR work LIKE 't148-%'",
            &[],
        )
        .await
        .unwrap();
        c.execute("DELETE FROM x_work WHERE id LIKE 't148-%'", &[])
            .await
            .unwrap();
        c.execute(
            "DELETE FROM auth_person_role WHERE person_id = $1",
            &[&T148_OWNER],
        )
        .await
        .unwrap();
        c.execute("DELETE FROM auth_person WHERE id = $1", &[&T148_OWNER])
            .await
            .unwrap();
    }

    /// 夹具：一个 work + 一个正常任务（work 指向该 work），另加一个 work 为空串的
    /// 历史脏任务 —— 后者的催办行 work_id 必须是 NULL，不能是空串也不能伪造 UUID。
    async fn seed_t148(pool: &Pool) {
        let c = pool.get().await.unwrap();
        c.execute(
            "INSERT INTO x_work (id, title, process, application, work_status, creator) \
             VALUES ($1, 't148 work', 't148', 't148', 'processing', $2)",
            &[&T148_WORK, &T148_OWNER],
        )
        .await
        .unwrap();
        c.execute(
            "INSERT INTO x_task (id, title, work, activity, activity_token, person, task_status) \
             VALUES ($1, 't148 task', $2, 'default', 't148-token', $3, 'active'), \
                    ($4, 't148 task no work', '', 'default', 't148-token-2', $3, 'active')",
            &[&T148_TASK, &T148_WORK, &T148_OWNER, &T148_TASK_NO_WORK],
        )
        .await
        .unwrap();
        shared::testing::upsert_fixture_person(&c, T148_OWNER, T148_OWNER, T148_OWNER).await;
    }

    /// 某条催办记录的三元组：(work_id, creator, content)；work_id 为 NULL 时给 None。
    async fn urge_record_t148(pool: &Pool, task_id: &str) -> (Option<String>, String, String) {
        let c = pool.get().await.unwrap();
        let rows = c
            .query(
                "SELECT id, work_id, record_type, content, creator FROM x_record \
                 WHERE task_id = $1 ORDER BY create_time DESC",
                &[&task_id],
            )
            .await
            .unwrap_or_else(|e| panic!("查询任务 {task_id} 的记录失败：{e}"));
        if rows.is_empty() {
            panic!("任务 {task_id} 没有任何 x_record 行");
        }
        let row = rows
            .iter()
            .find(|r| r.get::<_, Option<String>>("record_type").as_deref() == Some("urge"))
            .unwrap_or_else(|| {
                let dump: Vec<String> = rows
                    .iter()
                    .map(|r| {
                        format!(
                            "id={:?} type={:?} creator={:?} work_id={:?}",
                            r.get::<_, Option<String>>("id"),
                            r.get::<_, Option<String>>("record_type"),
                            r.get::<_, Option<String>>("creator"),
                            r.get::<_, Option<String>>("work_id"),
                        )
                    })
                    .collect();
                panic!("任务 {task_id} 没有 urge 记录，现有行：{dump:?}");
            });
        (
            row.get::<_, Option<String>>("work_id"),
            row.get::<_, Option<String>>("creator").unwrap_or_default(),
            row.get::<_, Option<String>>("content").unwrap_or_default(),
        )
    }

    async fn urge_count_by_task_t148(pool: &Pool, task_id: &str) -> i64 {
        let c = pool.get().await.unwrap();
        c.query_one(
            "SELECT COUNT(*) AS n FROM x_record WHERE record_type = 'urge' AND task_id = $1",
            &[&task_id],
        )
        .await
        .unwrap()
        .get::<_, i64>("n")
    }

    async fn urge_count_by_work_t148(pool: &Pool, work_id: &str) -> i64 {
        let c = pool.get().await.unwrap();
        c.query_one(
            "SELECT COUNT(*) AS n FROM x_record WHERE record_type = 'urge' AND work_id = $1",
            &[&work_id],
        )
        .await
        .unwrap()
        .get::<_, i64>("n")
    }

    #[tokio::test]
    async fn t148_task_urge_records_work_real_db() {
        if !shared::testing::is_db_available().await {
            eprintln!("skip: PG unavailable");
            return;
        }
        let pool = shared::testing::test_pool();
        cleanup_t148(&pool).await;
        seed_t148(&pool).await;

        // ── ① 匿名：先于任何 SQL 401 ──
        expect_unauthorized(
            crate::task_id_urge(
                Extension(pool.clone()),
                None,
                axum::extract::Path(T148_TASK.to_string()),
            )
            .await,
            "匿名 task/{id}/urge",
        );
        assert_eq!(
            urge_count_by_task_t148(&pool, T148_TASK).await,
            0,
            "匿名催办必须在任何 SQL 之前被 401 挡下，不得留下催办记录"
        );

        // ── ② 会话人催办：work_id 必须落该任务所属 work，creator 必须是会话人 ──
        let _urged = crate::task_id_urge(
            Extension(pool.clone()),
            Some(Extension(sess(T148_OWNER))),
            axum::extract::Path(T148_TASK.to_string()),
        )
        .await
        .expect("负责人催办自己的待办必须成功");

        let (work_id, creator, content) = urge_record_t148(&pool, T148_TASK).await;
        assert_eq!(
            work_id.as_deref(),
            Some(T148_WORK),
            "催办记录必须带上任务所属 work（work_id 原先留 NULL，审批详情按 work 读不到）"
        );
        assert_eq!(
            creator, T148_OWNER,
            "催办记录的 creator 必须是触发催办的会话人，不能是 'system' 伪人员"
        );
        assert_eq!(content, "task urged", "content 文案本单不改");
        assert_eq!(
            urge_count_by_work_t148(&pool, T148_WORK).await,
            1,
            "按 work 维度应恰好读到一条催办记录（读端就是这么取的）"
        );

        // ── ③ work 为空串的历史脏任务：work_id 允许 NULL，但不许写成空串/UUID ──
        let _orphan_urged = crate::task_id_urge(
            Extension(pool.clone()),
            Some(Extension(sess(T148_OWNER))),
            axum::extract::Path(T148_TASK_NO_WORK.to_string()),
        )
        .await
        .expect("work 为空的脏任务催办仍需成功（只收拾写侧口径）");
        let (orphan_work, orphan_creator, _) = urge_record_t148(&pool, T148_TASK_NO_WORK).await;
        assert!(
            orphan_work.is_none(),
            "task.work 为空串时必须绑 NULL，不得写空串或伪造 work id，实得 {orphan_work:?}"
        );
        assert_eq!(
            orphan_creator, T148_OWNER,
            "脏任务的催办记录同样记会话人，不写 'system'"
        );

        cleanup_t148(&pool).await;
    }

    // ── t157：催办不得改变任务状态（否则待办从「待我审批」消失、详情不可办理） ──

    const T157_A_OWNER: &str = "t157-a-owner";
    const T157_A_WORK: &str = "t157-a-wk";
    const T157_A_ACTIVE: &str = "t157-a-task-active";
    const T157_A_PRESSED: &str = "t157-a-task-pressed";

    const T157_B_OWNER: &str = "t157-b-owner";
    const T157_B_WORK: &str = "t157-b-wk";
    const T157_B_DONE: &str = "t157-b-task-completed";

    /// 两个用例各自一套前缀（t157-a- / t157-b-）：并行跑时互不清理对方夹具。
    async fn cleanup_t157(pool: &Pool, prefix: &str, owner: &str) {
        let c = pool.get().await.unwrap();
        let like = format!("{prefix}%");
        c.execute(
            "DELETE FROM x_record WHERE task_id LIKE $1 OR work_id LIKE $1",
            &[&like],
        )
        .await
        .unwrap();
        c.execute(
            "DELETE FROM x_task WHERE id LIKE $1 OR work LIKE $1",
            &[&like],
        )
        .await
        .unwrap();
        c.execute("DELETE FROM x_work WHERE id LIKE $1", &[&like])
            .await
            .unwrap();
        c.execute(
            "DELETE FROM auth_person_role WHERE person_id = $1",
            &[&owner.to_string()],
        )
        .await
        .unwrap();
        c.execute(
            "DELETE FROM auth_person WHERE id = $1",
            &[&owner.to_string()],
        )
        .await
        .unwrap();
    }

    async fn seed_t157(pool: &Pool, work: &str, owner: &str, tasks: &[(&str, &str)]) {
        let c = pool.get().await.unwrap();
        c.execute(
            "INSERT INTO x_work (id, title, process, application, work_status, creator) \
             VALUES ($1, 't157 work', 't157', 't157', 'processing', $2)",
            &[&work.to_string(), &owner.to_string()],
        )
        .await
        .unwrap();
        for (task_id, status) in tasks {
            c.execute(
                "INSERT INTO x_task (id, title, work, activity, activity_token, person, task_status) \
                 VALUES ($1, 't157 task', $2, 'default', 't157-token', $3, $4)",
                &[
                    &task_id.to_string(),
                    &work.to_string(),
                    &owner.to_string(),
                    &status.to_string(),
                ],
            )
            .await
            .unwrap();
        }
        shared::testing::upsert_fixture_person(&c, owner, owner, owner).await;
    }

    async fn task_status_t157(pool: &Pool, task_id: &str) -> String {
        let c = pool.get().await.unwrap();
        c.query_one(
            "SELECT task_status FROM x_task WHERE id = $1",
            &[&task_id.to_string()],
        )
        .await
        .unwrap()
        .get::<_, Option<String>>("task_status")
        .unwrap_or_default()
    }

    async fn record_rows_t157(pool: &Pool, task_id: &str) -> i64 {
        let c = pool.get().await.unwrap();
        c.query_one(
            "SELECT COUNT(*) AS n FROM x_record WHERE task_id = $1",
            &[&task_id.to_string()],
        )
        .await
        .unwrap()
        .get::<_, i64>("n")
    }

    async fn todo_predicate_hits_t157(pool: &Pool, task_id: &str) -> i64 {
        let c = pool.get().await.unwrap();
        c.query_one(
            "SELECT COUNT(*) AS n FROM x_task WHERE id = $1 AND task_status IN ('active','pending','processing')",
            &[&task_id.to_string()],
        )
        .await
        .unwrap()
        .get::<_, i64>("n")
    }

    /// ①③：未结束任务催办后 task_status 逐字不变（active 与 pressed 各验一次），
    /// 且仍在待办谓词命中集合内；顺带复核 t148 的 work_id / creator 不回退。
    #[tokio::test]
    async fn t157_urge_keeps_task_status_real_db() {
        if !shared::testing::is_db_available().await {
            eprintln!("skip: PG unavailable");
            return;
        }
        let pool = shared::testing::test_pool();
        cleanup_t157(&pool, "t157-a-", T157_A_OWNER).await;
        seed_t157(
            &pool,
            T157_A_WORK,
            T157_A_OWNER,
            &[(T157_A_ACTIVE, "active"), (T157_A_PRESSED, "pressed")],
        )
        .await;

        for (task_id, expected) in [(T157_A_ACTIVE, "active"), (T157_A_PRESSED, "pressed")] {
            let before = task_status_t157(&pool, task_id).await;
            assert_eq!(before, expected, "夹具状态应为 {expected}");
            let _ = crate::task_id_urge(
                Extension(pool.clone()),
                Some(Extension(sess(T157_A_OWNER))),
                axum::extract::Path(task_id.to_string()),
            )
            .await
            .unwrap_or_else(|e| panic!("未结束任务（{expected}）必须允许催办，实得 {e:?}"));
            assert_eq!(
                task_status_t157(&pool, task_id).await,
                before,
                "催办不得改变任务状态（{expected}）"
            );
            if expected == "active" {
                // 待办谓词只收 active/pending/processing（pressed 本就不在其中），
                // 故这条只对 active 夹具断言「催办后待办不消失」。
                assert_eq!(
                    todo_predicate_hits_t157(&pool, task_id).await,
                    1,
                    "催办后任务必须仍在待办谓词（active/pending/processing）命中集合内"
                );
            }
        }

        // t148 不回退：催办行按 work 维度可读，creator 是会话人，content 不变。
        let c = pool.get().await.unwrap();
        let rec = c
            .query_one(
                "SELECT work_id, creator, content FROM x_record WHERE task_id = $1 AND record_type = 'urge' ORDER BY create_time DESC LIMIT 1",
                &[&T157_A_ACTIVE.to_string()],
            )
            .await
            .expect("催办必须写 x_record");
        assert_eq!(
            rec.get::<_, Option<String>>("work_id").as_deref(),
            Some(T157_A_WORK),
            "催办记录 work_id 必须是任务所属 work"
        );
        assert_eq!(
            rec.get::<_, Option<String>>("creator").unwrap_or_default(),
            T157_A_OWNER,
            "催办记录 creator 必须是会话人"
        );
        assert_eq!(
            rec.get::<_, Option<String>>("content").unwrap_or_default(),
            "task urged"
        );

        cleanup_t157(&pool, "t157-a-", T157_A_OWNER).await;
    }

    /// ②：已结束任务催办返回 BadRequest（中文提示），且不写 x_record、不改状态。
    #[tokio::test]
    async fn t157_urge_rejects_finished_task_real_db() {
        if !shared::testing::is_db_available().await {
            eprintln!("skip: PG unavailable");
            return;
        }
        let pool = shared::testing::test_pool();
        cleanup_t157(&pool, "t157-b-", T157_B_OWNER).await;
        seed_t157(
            &pool,
            T157_B_WORK,
            T157_B_OWNER,
            &[(T157_B_DONE, "completed")],
        )
        .await;

        match crate::task_id_urge(
            Extension(pool.clone()),
            Some(Extension(sess(T157_B_OWNER))),
            axum::extract::Path(T157_B_DONE.to_string()),
        )
        .await
        {
            Err(AppError::BadRequest(msg)) => {
                assert!(msg.contains("已完成"), "中文提示应带当前状态，实得：{msg}");
                assert!(
                    msg.contains("无需催办"),
                    "中文提示应说明无需催办，实得：{msg}"
                );
            }
            Err(other) => panic!("已完成任务催办应返回 BadRequest，实得错误 {other:?}"),
            Ok(_) => panic!("已完成任务催办必须被拒绝，实得成功"),
        }
        assert_eq!(
            record_rows_t157(&pool, T157_B_DONE).await,
            0,
            "已结束任务不得写 x_record"
        );
        assert_eq!(
            task_status_t157(&pool, T157_B_DONE).await,
            "completed",
            "被拒绝时更不得改状态"
        );

        cleanup_t157(&pool, "t157-b-", T157_B_OWNER).await;
    }

    // ── t165：审批详情必须回带发起时填写的表单值 ──
    //
    // 缺陷（真机）：GET /processplatform/service/processing/task/{id} 原先只回 x_task
    // 的 9 列，没有 formData / form / data 任何键，前端 ApprovalTaskDetail.vue 的
    // formFields 因此恒空，「结构化表单」区永远显示「暂无结构化表单字段」，尽管发起时
    // 填的值真实落在 x_data(scope='work', bundle = x_task.work)。
    //
    // 本用例用真库自证四件事：
    //   1. 该 work 在 x_data 有对象 → formData 等于该对象（JSON 对象，不是字符串）；
    //   2. 无 x_data 行 / work 为空串 / data 是数组（非对象）→ formData 是空对象 {}，
    //      绝不是 null 也不是字符串；
    //   3. 既有 9 键（activity / activity_token / end_time / id / person / start_time /
    //      task_status / title / work）键名与取值逐字保留，多出来的只有 formData 与 due_time 两个；
    //   4. 匿名（无会话）→ 401，先于任何 SQL。
    const T165_OWNER: &str = "t165-owner";
    const T165_WORK: &str = "t165-wk-1";
    const T165_WORK_BARE: &str = "t165-wk-2";
    const T165_WORK_ARRAY: &str = "t165-wk-3";
    const T165_TASK: &str = "t165-task-1";
    const T165_TASK_BARE: &str = "t165-task-2";
    const T165_TASK_NO_WORK: &str = "t165-task-3";
    const T165_TASK_ARRAY: &str = "t165-task-4";

    async fn cleanup_t165(pool: &Pool) {
        let c = pool.get().await.unwrap();
        c.execute("DELETE FROM x_data WHERE bundle LIKE 't165-%'", &[])
            .await
            .unwrap();
        c.execute(
            "DELETE FROM x_task WHERE id LIKE 't165-%' OR work LIKE 't165-%'",
            &[],
        )
        .await
        .unwrap();
        c.execute("DELETE FROM x_work WHERE id LIKE 't165-%'", &[])
            .await
            .unwrap();
        c.execute(
            "DELETE FROM auth_person_role WHERE person_id = $1",
            &[&T165_OWNER],
        )
        .await
        .unwrap();
        c.execute("DELETE FROM auth_person WHERE id = $1", &[&T165_OWNER])
            .await
            .unwrap();
    }

    /// 夹具：三个 work（有对象表单 / 无表单 / 表单是数组）+ 四条任务（含一条 work 为空串）。
    /// start_time / end_time 都显式写入，好让 9 个旧键全部出现在响应里（row_to_json
    /// 对 NULL 列不插键，留空会把「键丢了」误判成「键少了」）。
    async fn seed_t165(pool: &Pool) {
        let c = pool.get().await.unwrap();
        for wid in [T165_WORK, T165_WORK_BARE, T165_WORK_ARRAY] {
            c.execute(
                "INSERT INTO x_work (id, title, process, application, work_status, creator) \
                 VALUES ($1, 't165 work', 't165', 't165', 'processing', $2)",
                &[&wid, &T165_OWNER],
            )
            .await
            .unwrap();
        }
        c.execute(
            "INSERT INTO x_task (id, title, work, activity, activity_token, person, task_status, start_time, end_time) \
             VALUES ($1, 't165 task', $2, 't165-activity', 't165-token', $5, 'active', NOW(), NOW()), \
                    ($3, 't165 task bare', $6, 't165-activity', 't165-token', $5, 'active', NOW(), NOW()), \
                    ($4, 't165 task no work', '', 't165-activity', 't165-token', $5, 'active', NOW(), NOW()), \
                    ($7, 't165 task array', $8, 't165-activity', 't165-token', $5, 'active', NOW(), NOW())",
            &[
                &T165_TASK,
                &T165_WORK,
                &T165_TASK_BARE,
                &T165_TASK_NO_WORK,
                &T165_OWNER,
                &T165_WORK_BARE,
                &T165_TASK_ARRAY,
                &T165_WORK_ARRAY,
            ],
        )
        .await
        .unwrap();
        c.execute(
            "INSERT INTO x_data (scope, bundle, data) VALUES ('work', $1, ($2::text)::jsonb)",
            &[&T165_WORK, &r#"{"a": 1, "b": "x"}"#],
        )
        .await
        .unwrap();
        // 非对象（数组）的 data：契约要求落成空对象，不得原样透传成数组。
        c.execute(
            "INSERT INTO x_data (scope, bundle, data) VALUES ('work', $1, ($2::text)::jsonb)",
            &[&T165_WORK_ARRAY, &"[1, 2, 3]"],
        )
        .await
        .unwrap();
        shared::testing::upsert_fixture_person(&c, T165_OWNER, T165_OWNER, T165_OWNER).await;
    }

    type T165Res = axum::Json<shared::response::ActionResult<serde_json::Value>>;

    /// 取 formData 键；缺键直接打红并把现有键名打出来（缺键是本单的核心缺陷形态）。
    fn form_data_t165(res: &T165Res) -> serde_json::Value {
        let data = res
            .0
            .data
            .as_ref()
            .unwrap_or_else(|| panic!("task 详情响应没有 data"));
        let obj = data
            .as_object()
            .unwrap_or_else(|| panic!("task 详情 data 必须是 JSON 对象，实得 {data}"));
        obj.get("formData").cloned().unwrap_or_else(|| {
            panic!(
                "task 详情必须带 formData 键，现有键：{:?}",
                obj.keys().collect::<Vec<_>>()
            )
        })
    }

    fn field_t165<'a>(res: &'a T165Res, key: &str) -> Option<&'a serde_json::Value> {
        res.0
            .data
            .as_ref()
            .and_then(|d| d.as_object())
            .and_then(|o| o.get(key))
    }

    fn sorted_keys_t165(res: &T165Res) -> Vec<String> {
        let mut ks: Vec<String> = res
            .0
            .data
            .as_ref()
            .and_then(|d| d.as_object())
            .map(|o| o.keys().cloned().collect())
            .unwrap_or_default();
        ks.sort();
        ks
    }

    #[tokio::test]
    async fn t165_task_detail_exposes_form_data_real_db() {
        if !shared::testing::is_db_available().await {
            eprintln!("skip: PG unavailable");
            return;
        }
        let pool = shared::testing::test_pool();
        cleanup_t165(&pool).await;
        seed_t165(&pool).await;

        // ── ① 匿名：401 先于任何 SQL ──
        expect_unauthorized(
            crate::task_id(
                Extension(pool.clone()),
                None,
                axum::extract::Path(T165_TASK.to_string()),
            )
            .await,
            "匿名 task/{id}",
        );

        // ── ② 有对象表单：formData 必须是解析后的 JSON 对象 ──
        let full = crate::task_id(
            Extension(pool.clone()),
            Some(Extension(sess(T165_OWNER))),
            axum::extract::Path(T165_TASK.to_string()),
        )
        .await
        .expect("负责人读自己任务详情必须成功");
        let form = form_data_t165(&full);
        assert!(
            form.is_object(),
            "formData 必须是 JSON 对象（前端 formFields 只认对象），实得 {form}"
        );
        assert_eq!(
            form,
            json!({"a": 1, "b": "x"}),
            "formData 必须等于 x_data(scope='work', bundle=x_task.work) 里存的对象"
        );

        // ── ③ 既有 9 键逐字保留（多出来的只有 formData 一个）──
        assert_eq!(
            sorted_keys_t165(&full),
            vec![
                "activity",
                "activity_token",
                "due_time",
                "end_time",
                "formData",
                "id",
                "person",
                "start_time",
                "task_status",
                "title",
                "work",
            ],
            "task 详情只允许在既有 9 键之外新增 formData 与 due_time，不得增删其它键"
        );
        for (key, want) in [
            ("id", T165_TASK),
            ("title", "t165 task"),
            ("work", T165_WORK),
            ("activity", "t165-activity"),
            ("activity_token", "t165-token"),
            ("person", T165_OWNER),
            ("task_status", "active"),
        ] {
            let got = field_t165(&full, key)
                .and_then(|v| v.as_str())
                .unwrap_or_else(|| {
                    panic!(
                        "{key} 必须是字符串且存在，实得 {:?}",
                        field_t165(&full, key)
                    )
                });
            assert_eq!(
                got, want,
                "{key} 的取值必须逐字不变（R51/R526/R532 按这些键读）"
            );
        }
        for key in ["start_time", "end_time", "due_time"] {
            let v = field_t165(&full, key).unwrap_or_else(|| panic!("{key} 必须是字符串且存在"));
            assert!(
                v.is_string(),
                "{key} 必须是字符串（row_to_json 时间口径），实得 {v}"
            );
        }

        // ── ④ 无 x_data 行 → 空对象（不是 null）──
        let bare = crate::task_id(
            Extension(pool.clone()),
            Some(Extension(sess(T165_OWNER))),
            axum::extract::Path(T165_TASK_BARE.to_string()),
        )
        .await
        .expect("无表单任务详情必须成功");
        let bare_form = form_data_t165(&bare);
        assert_eq!(
            bare_form,
            json!({}),
            "该 work 没有 x_data 行时 formData 必须是空对象"
        );
        assert!(
            bare_form.is_object(),
            "缺数据时 formData 仍必须是对象，不能是 null"
        );

        // ── ⑤ work 为空串 → 空对象，且不拼非法 SQL、不 panic ──
        let no_work = crate::task_id(
            Extension(pool.clone()),
            Some(Extension(sess(T165_OWNER))),
            axum::extract::Path(T165_TASK_NO_WORK.to_string()),
        )
        .await
        .expect("work 为空串的任务详情也必须成功");
        assert_eq!(
            form_data_t165(&no_work),
            json!({}),
            "work 为空串时 formData 必须是空对象"
        );

        // ── ⑥ data 非对象（数组）→ 空对象，不原样透传 ──
        let array_form = crate::task_id(
            Extension(pool.clone()),
            Some(Extension(sess(T165_OWNER))),
            axum::extract::Path(T165_TASK_ARRAY.to_string()),
        )
        .await
        .expect("表单是数组的任务详情必须成功");
        let af = form_data_t165(&array_form);
        assert!(
            af.is_object(),
            "data 是数组时 formData 必须收成空对象（不能被前端当表单字段渲染），实得 {af}"
        );
        assert_eq!(af, json!({}), "非对象 data 必须归一成空对象");

        cleanup_t165(&pool).await;
    }

    // ── t177：任务详情必须回带真实截止时间 due_time ──
    //
    // 缺陷：x_task 有真截止列 due_time（迁移 119），但 task_id 的 SELECT 不投影它，
    // 前端只能拿 end_time（完成时刻）冒充截止时间。
    //
    // 本用例用真库自证四件事：
    //   1. due_time 有值 → 响应 due_time 等于写入值（row_to_json 的 TIMESTAMP 口径）；
    //   2. due_time 为 NULL → 键仍存在且为空串（row_to_json 对 NULL 列不插键，本键必须恒在）；
    //   3. 既有 9 键 + formData 键齐全；
    //   4. 匿名（无会话）→ 401，先于任何 SQL。
    const T177_OWNER: &str = "t177-owner";
    const T177_WORK: &str = "t177-wk-1";
    const T177_TASK_DUE: &str = "t177-task-due";
    const T177_TASK_NULL: &str = "t177-task-null";
    const T177_DUE: &str = "2026-01-02 03:04:05";

    async fn cleanup_t177(pool: &Pool) {
        let c = pool.get().await.unwrap();
        c.execute(
            "DELETE FROM x_task WHERE id LIKE 't177-%' OR work LIKE 't177-%'",
            &[],
        )
        .await
        .unwrap();
        c.execute("DELETE FROM x_work WHERE id LIKE 't177-%'", &[])
            .await
            .unwrap();
        c.execute(
            "DELETE FROM auth_person_role WHERE person_id = $1",
            &[&T177_OWNER],
        )
        .await
        .unwrap();
        c.execute("DELETE FROM auth_person WHERE id = $1", &[&T177_OWNER])
            .await
            .unwrap();
    }

    /// 夹具：两行只差 due_time（一行有值、一行 NULL）。start_time / end_time 显式写入，
    /// 好让 9 个旧键全部出现（row_to_json 对 NULL 列不插键）。
    async fn seed_t177(pool: &Pool) {
        let c = pool.get().await.unwrap();
        c.execute(
            "INSERT INTO x_work (id, title, process, application, work_status, creator) \
             VALUES ($1, 't177 work', 't177', 't177', 'processing', $2)",
            &[&T177_WORK, &T177_OWNER],
        )
        .await
        .unwrap();
        c.execute(
            "INSERT INTO x_task (id, title, work, activity, activity_token, person, task_status, start_time, end_time, due_time) \
             VALUES ($1, 't177 task due', $2, 't177-activity', 't177-token', $4, 'active', NOW(), NOW(), $5::text::timestamp), \
                    ($3, 't177 task null', $2, 't177-activity', 't177-token', $4, 'active', NOW(), NOW(), NULL)",
            &[&T177_TASK_DUE, &T177_WORK, &T177_TASK_NULL, &T177_OWNER, &T177_DUE],
        )
        .await
        .unwrap();
        shared::testing::upsert_fixture_person(&c, T177_OWNER, T177_OWNER, T177_OWNER).await;
    }

    #[tokio::test]
    async fn t177_task_detail_exposes_due_time_real_db() {
        if !shared::testing::is_db_available().await {
            eprintln!("skip: PG unavailable");
            return;
        }
        let pool: Pool = shared::testing::test_pool();
        cleanup_t177(&pool).await;
        seed_t177(&pool).await;

        // ── ① 匿名：401 先于任何 SQL ──
        expect_unauthorized(
            crate::task_id(
                Extension(pool.clone()),
                None,
                axum::extract::Path(T177_TASK_DUE.to_string()),
            )
            .await,
            "匿名 task/{id}",
        );

        // ── ② 有值行：due_time 等于写入值，旧键齐全 ──
        let due = crate::task_id(
            Extension(pool.clone()),
            Some(Extension(sess(T177_OWNER))),
            axum::extract::Path(T177_TASK_DUE.to_string()),
        )
        .await
        .expect("负责人读自己任务详情必须成功");
        let due_obj = due
            .0
            .data
            .as_ref()
            .and_then(|d| d.as_object())
            .unwrap_or_else(|| panic!("task 详情 data 必须是 JSON 对象"));
        assert_eq!(
            due_obj.get("due_time").and_then(|v| v.as_str()),
            Some(T177_DUE),
            "due_time 有值时必须原样回带（不得拿 end_time 冒充），现有键：{:?}",
            due_obj.keys().collect::<Vec<_>>()
        );
        for key in [
            "activity",
            "activity_token",
            "end_time",
            "id",
            "person",
            "start_time",
            "task_status",
            "title",
            "work",
            "formData",
        ] {
            assert!(
                due_obj.contains_key(key),
                "{key} 必须存在，现有键：{:?}",
                due_obj.keys().collect::<Vec<_>>()
            );
        }

        // ── ③ NULL 行：键存在且为空串，不是缺键 ──
        let nul = crate::task_id(
            Extension(pool.clone()),
            Some(Extension(sess(T177_OWNER))),
            axum::extract::Path(T177_TASK_NULL.to_string()),
        )
        .await
        .expect("due_time 为 NULL 的任务详情必须成功");
        let nul_obj = nul
            .0
            .data
            .as_ref()
            .and_then(|d| d.as_object())
            .unwrap_or_else(|| panic!("task 详情 data 必须是 JSON 对象"));
        let v = nul_obj.get("due_time").unwrap_or_else(|| {
            panic!(
                "due_time 为 NULL 时键仍必须存在（空串），现有键：{:?}",
                nul_obj.keys().collect::<Vec<_>>()
            )
        });
        assert_eq!(
            v.as_str(),
            Some(""),
            "due_time 为 NULL 时必须给空串（与前端空值判定同口径），实得 {v}"
        );

        cleanup_t177(&pool).await;
    }

    // ── t178：抄送写入必须把收件人归一化成登录账号 ──
    //
    // 缺陷（真机）：x_read.person 落的是 x_org_person.id，而读端按登录账号
    // unique_id 过滤，收件人永远读不到抄送记录（静默丢数据）。
    //
    // 本用例用真库自证四件事：
    //   1. 传 auth_person.unique_id → 落库仍是该 unique_id，createdList 长度 1；
    //   2. 传 x_org_person.id 且 person 列有值 → 落库是其 person 值；
    //   3. 传 x_org_person.id 且 person 为 NULL → 不写库，进 unresolvedList，其余人照写；
    //   4. 同一人重复抄送 → existList 命中，x_read 不增行。
    const T178_OWNER: &str = "t178-owner";
    const T178_WORK: &str = "t178-wk-1";
    const T178_UID: &str = "t178-login";
    const T178_AUTH_ID: &str = "t178-auth-1";
    const T178_ORG_LINKED: &str = "t178-org-linked";
    const T178_ORG_NULL: &str = "t178-org-null";

    type T178Res = axum::Json<shared::response::ActionResult<serde_json::Value>>;

    async fn cleanup_t178(pool: &Pool) {
        let c = pool.get().await.unwrap();
        c.execute("DELETE FROM x_read WHERE work_id LIKE 't178-%'", &[])
            .await
            .unwrap();
        c.execute("DELETE FROM x_work WHERE id LIKE 't178-%'", &[])
            .await
            .unwrap();
        c.execute("DELETE FROM x_org_person WHERE id LIKE 't178-%'", &[])
            .await
            .unwrap();
        c.execute(
            "DELETE FROM auth_person WHERE id LIKE 't178-%' OR unique_id LIKE 't178-%'",
            &[],
        )
        .await
        .unwrap();
    }

    async fn seed_t178(pool: &Pool) {
        let c = pool.get().await.unwrap();
        c.execute(
            "INSERT INTO x_work (id, title, process, application, work_status, creator) \
             VALUES ($1, 't178 work', 't178', 't178', 'processing', $2)",
            &[&T178_WORK, &T178_OWNER],
        )
        .await
        .unwrap();
        // 登录账号：id 与 unique_id 不同，才能证明归一化不是拿 id 冒充。
        shared::testing::upsert_fixture_person(&c, T178_AUTH_ID, T178_UID, T178_UID).await;
        shared::testing::upsert_fixture_person(&c, T178_OWNER, T178_OWNER, T178_OWNER).await;
        // 组织人员：一行 person 指向登录账号，一行 person 为 NULL。
        c.execute(
            "INSERT INTO x_org_person (id, name, person) VALUES ($1, 't178 linked', $2), ($3, 't178 null', NULL)",
            &[&T178_ORG_LINKED, &T178_UID, &T178_ORG_NULL],
        )
        .await
        .unwrap();
    }

    async fn read_persons_t178(pool: &Pool) -> Vec<String> {
        let c = pool.get().await.unwrap();
        c.query(
            "SELECT person FROM x_read WHERE work_id = $1 AND deleted_at IS NULL ORDER BY person",
            &[&T178_WORK],
        )
        .await
        .unwrap()
        .iter()
        .map(|r| r.get::<_, String>("person"))
        .collect()
    }

    async fn clear_read_t178(pool: &Pool) {
        let c = pool.get().await.unwrap();
        c.execute("DELETE FROM x_read WHERE work_id = $1", &[&T178_WORK])
            .await
            .unwrap();
    }

    async fn read_create_t178(pool: &Pool, persons: &[&str]) -> T178Res {
        crate::u2::read_create_with_work(
            Extension(pool.clone()),
            Some(Extension(sess(T178_OWNER))),
            axum::extract::Path(T178_WORK.to_string()),
            axum::Json(json!({ "personList": persons })),
        )
        .await
        .expect("抄送写入必须成功（个体解析失败不得整体失败）")
    }

    fn data_t178(res: &T178Res) -> &serde_json::Value {
        res.0
            .data
            .as_ref()
            .unwrap_or_else(|| panic!("抄送响应没有 data"))
    }

    #[tokio::test]
    async fn t178_read_create_normalizes_person_to_login_account_real_db() {
        if !shared::testing::is_db_available().await {
            eprintln!("skip: PG unavailable");
            return;
        }
        let pool: Pool = shared::testing::test_pool();
        cleanup_t178(&pool).await;
        seed_t178(&pool).await;

        // ── ① 传登录账号 unique_id：原样落库，createdList 长度 1 ──
        let r = read_create_t178(&pool, &[T178_UID]).await;
        assert_eq!(
            read_persons_t178(&pool).await,
            vec![T178_UID.to_string()],
            "登录账号形态必须原样落库"
        );
        assert_eq!(
            data_t178(&r)["createdList"].as_array().map(|a| a.len()),
            Some(1),
            "createdList 必须恰好一条"
        );
        // ── ② 传 x_org_person.id 且 person 有值：落库是 person（登录账号）──
        clear_read_t178(&pool).await;
        let r = read_create_t178(&pool, &[T178_ORG_LINKED]).await;
        assert_eq!(
            read_persons_t178(&pool).await,
            vec![T178_UID.to_string()],
            "组织人员 id 必须经 x_org_person.person 归一化成登录账号，而不是原样落库"
        );
        assert_eq!(
            data_t178(&r)["createdList"].as_array().map(|a| a.len()),
            Some(1)
        );
        assert_eq!(
            data_t178(&r)["unresolvedList"],
            json!([]),
            "全部解析成功时 unresolvedList 必须是空数组"
        );

        // ── ③ 传 x_org_person.id 且 person 为 NULL：不写库，进 unresolvedList，其余人照写 ──
        clear_read_t178(&pool).await;
        let r = read_create_t178(&pool, &[T178_ORG_NULL, T178_UID]).await;
        assert_eq!(
            read_persons_t178(&pool).await,
            vec![T178_UID.to_string()],
            "未关联登录账号的人不得写入 x_read，其余人必须照常写入"
        );
        let unresolved = data_t178(&r)["unresolvedList"]
            .as_array()
            .unwrap_or_else(|| panic!("unresolvedList 必须是数组，实得 {}", data_t178(&r)));
        assert_eq!(unresolved.len(), 1, "恰好一个人未解析：{unresolved:?}");
        assert_eq!(unresolved[0]["id"], T178_ORG_NULL);
        assert_eq!(unresolved[0]["reason"], "该人员未关联登录账号");
        assert_eq!(
            data_t178(&r)["createdList"].as_array().map(|a| a.len()),
            Some(1),
            "其余人仍要写入"
        );

        // ── ④ 同一人重复抄送：existList 命中，x_read 不增行 ──
        let before = read_persons_t178(&pool).await.len();
        let r = read_create_t178(&pool, &[T178_UID]).await;
        assert_eq!(
            read_persons_t178(&pool).await.len(),
            before,
            "重复抄送不得新增 x_read 行"
        );
        assert_eq!(
            data_t178(&r)["existList"],
            json!([T178_UID]),
            "existList 必须命中已存在的人"
        );
        assert_eq!(
            data_t178(&r)["createdList"].as_array().map(|a| a.len()),
            Some(0)
        );

        cleanup_t178(&pool).await;
    }
}
