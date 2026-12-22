// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! t8 回归门禁：新建任务 applicationName / activityName 投影补列。
//! 生产写入共 7 处（lib.rs 5 + u2.rs 2），全部写 application_name；fork 另写 activity_name；
//! due_time 一律不写（无来源不伪造，交给读侧投影 fallback）。测试夹具（u2.rs run_log_long_detained_at）
//! 的精简列 INSERT 不含 activity_token，静态门禁按列特征自动豁免。

#[cfg(test)]
mod tests {
    // ---- 纯函数：流程定义活动业务名解析 ----

    #[test]
    fn activity_name_prefers_definition_name() {
        let def = r#"{"activities":[{"id":"a1","name":"审批节点"},{"id":"a2"}]}"#;
        assert_eq!(
            crate::resolve_activity_name_from_definition(Some(def), "a1").as_deref(),
            Some("审批节点")
        );
    }

    #[test]
    fn activity_name_falls_back_to_id_when_name_blank() {
        let def = r#"{"activities":[{"id":"a2","name":"   "}]}"#;
        assert_eq!(
            crate::resolve_activity_name_from_definition(Some(def), "a2").as_deref(),
            Some("a2")
        );
    }

    #[test]
    fn activity_name_none_on_missing_or_bad_definition() {
        assert_eq!(
            crate::resolve_activity_name_from_definition(None, "a1"),
            None
        );
        assert_eq!(
            crate::resolve_activity_name_from_definition(Some("not-json"), "a1"),
            None
        );
        assert_eq!(
            crate::resolve_activity_name_from_definition(Some(r#"{"activities":[]}"#), "a1"),
            None
        );
    }

    // ---- F-P2-1 静态门禁：get_process 按 work 精确取 tasks 且投影 task_status ----
    #[test]
    fn get_process_tasks_projection_has_task_status_without_limit() {
        let src = include_str!("lib.rs");
        let marker = "let task_list: Vec<Value> = tasks";
        let start = src
            .find(marker)
            .expect("get_process task_list projection missing");
        let query_start = src[..start]
            .rfind("let tasks = client")
            .expect("get_process tasks query missing");
        let block = &src[query_start..start];
        assert!(
            block.contains("FROM x_task WHERE work = $1"),
            "tasks must be queried by exact work id"
        );
        assert!(
            !block.contains("LIMIT"),
            "get_process tasks query must not truncate early tasks"
        );
        assert!(
            block.contains("task_status"),
            "tasks query must select task_status for urge ranking"
        );
        let tail = &src[start..];
        let end = tail.find(".collect();").expect("task_list collect missing");
        let projection = &tail[..end];
        assert!(
            // 原始字符串：这里是断言源码里的 JSON 键字面量，不是 row.get 的列别名。
            projection.contains(r#""taskStatus""#),
            "task projection must expose taskStatus"
        );
        assert!(
            projection.contains("row.get::<_, Option<String>>(\"task_status\")"),
            "taskStatus must read real task_status"
        );
    }

    // ---- 静态门禁：8 处生产 INSERT 全写 application_name ----
    /// 取源码中所有生产 x_task INSERT 的列清单片段。生产 INSERT 均含 activity_token；
    /// 测试夹具的精简列 INSERT（如 u2.rs 维护夹具）不含 activity_token，自动豁免。
    fn production_task_inserts(src: &str) -> Vec<String> {
        src.match_indices("INSERT INTO x_task")
            .map(|(i, _)| {
                let tail = &src[i..];
                let end = tail.find("VALUES").unwrap_or(tail.len());
                tail[..end].to_string()
            })
            .filter(|s| s.contains("activity_token"))
            .collect()
    }

    #[test]
    fn all_production_inserts_set_application_name() {
        let inserts = [
            production_task_inserts(include_str!("lib.rs")),
            production_task_inserts(include_str!("u2.rs")),
        ]
        .concat();
        assert_eq!(
            inserts.len(),
            8,
            "应有 8 处生产 x_task INSERT（lib.rs 6 + u2.rs 2；t474 新增 rollback 的上二节点任务），实得 {}",
            inserts.len()
        );
        for (i, sql) in inserts.iter().enumerate() {
            assert!(
                sql.contains("application_name"),
                "第 {} 处生产 INSERT 未写 application_name: {}",
                i + 1,
                sql
            );
        }
    }

    #[test]
    fn fork_insert_sets_activity_name_and_no_insert_sets_due_time() {
        let inserts = [
            production_task_inserts(include_str!("lib.rs")),
            production_task_inserts(include_str!("u2.rs")),
        ]
        .concat();
        assert!(
            inserts.iter().any(|s| s.contains("activity_name")),
            "fork 路径应写 activity_name（业务名解析）"
        );
        for sql in &inserts {
            assert!(
                !sql.contains("due_time"),
                "无来源不得伪造 due_time: {}",
                sql
            );
        }
    }

    // ---- DB 集成：resolve_application_name 双优先级（有 DATABASE_URL 才跑）----

    #[tokio::test]
    async fn resolve_application_name_prefers_work_column_then_process_name() {
        if !shared::testing::is_db_available().await {
            eprintln!("skipping resolve_application_name DB test: DATABASE_URL not reachable");
            return;
        }
        let pool = shared::testing::test_pool();
        let c = pool.get().await.unwrap();
        let tag = format!("t8-app-{}", uuid::Uuid::new_v4());
        let (work_id, def_id) = (format!("{tag}-w"), format!("{tag}-d"));
        for ddl in [
            "CREATE TABLE IF NOT EXISTS x_work (id VARCHAR(255) PRIMARY KEY, title VARCHAR(500), process VARCHAR(255), application VARCHAR(255), work_status VARCHAR(50), creator VARCHAR(255), create_time TIMESTAMP DEFAULT NOW(), start_time TIMESTAMP, end_time TIMESTAMP, deleted_at TIMESTAMP)",
            "CREATE TABLE IF NOT EXISTS x_process_definition (id VARCHAR(255) PRIMARY KEY, name VARCHAR(255) NOT NULL DEFAULT '', category VARCHAR(255), process_definition TEXT, version INTEGER DEFAULT 1, creator VARCHAR(255) DEFAULT 'system', status VARCHAR(50) DEFAULT 'disabled', create_time TIMESTAMP DEFAULT NOW(), update_time TIMESTAMP DEFAULT NOW())",
        ] {
            c.execute(ddl, &[]).await.unwrap();
        }
        c.execute(
            "INSERT INTO x_process_definition (id, name) VALUES ($1, $2)",
            &[&def_id, &format!("{tag}-proc-name")],
        )
        .await
        .unwrap();
        c.execute(
            "INSERT INTO x_work (id, title, process, application) VALUES ($1, '', $2, '')",
            &[&work_id, &def_id],
        )
        .await
        .unwrap();

        // application 为空 → 经 process → 定义 name 兜底
        let via_process = crate::resolve_application_name(&c, &work_id).await.unwrap();
        assert_eq!(
            via_process.as_deref(),
            Some(format!("{tag}-proc-name").as_str())
        );

        // application 非空 → 优先直取
        c.execute(
            "UPDATE x_work SET application = $1 WHERE id = $2",
            &[&format!("{tag}-app-name"), &work_id],
        )
        .await
        .unwrap();
        let via_column = crate::resolve_application_name(&c, &work_id).await.unwrap();
        assert_eq!(
            via_column.as_deref(),
            Some(format!("{tag}-app-name").as_str())
        );

        // 不存在的 work → None，不伪造
        let missing = crate::resolve_application_name(&c, &format!("{tag}-none"))
            .await
            .unwrap();
        assert_eq!(missing, None);

        c.execute("DELETE FROM x_work WHERE id = $1", &[&work_id])
            .await
            .unwrap();
        c.execute("DELETE FROM x_process_definition WHERE id = $1", &[&def_id])
            .await
            .unwrap();
    }
}
