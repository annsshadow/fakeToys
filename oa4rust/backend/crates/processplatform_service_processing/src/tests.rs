// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

// t8：投影列（application_name/activity_name/due_time）由迁移 119 提供；测试库首次
// 运行需自举。多测试并发执行真实 DDL 会触发 PostgreSQL 锁/schema cache 竞争
// （42703 列不存在 / 500），故用进程级 OnceCell 保证三列 DDL 全进程只执行一次。
#[cfg(test)]
static PROJECTION_DDL: tokio::sync::OnceCell<()> = tokio::sync::OnceCell::const_new();

#[cfg(test)]
async fn ensure_projection_columns(pool: &deadpool_postgres::Pool) {
    PROJECTION_DDL
        .get_or_try_init(|| async {
            let c = pool.get().await.map_err(|e| e.to_string())?;
            for ddl in [
                "ALTER TABLE x_task ADD COLUMN IF NOT EXISTS application_name TEXT",
                "ALTER TABLE x_task ADD COLUMN IF NOT EXISTS activity_name TEXT",
                "ALTER TABLE x_task ADD COLUMN IF NOT EXISTS due_time TIMESTAMP",
            ] {
                c.execute(ddl, &[]).await.map_err(|e| e.to_string())?;
            }
            Ok::<(), String>(())
        })
        .await
        .unwrap();
}

// t94：建单幂等键列与部分唯一索引由迁移 127 提供；部分测试库（如共享 oa4rust）
// 仍停在迁移 124，生产代码 work_start_impl 已无条件写 x_work.idempotency_key。
// 与 t8 的 ensure_projection_columns 同理，用进程级 OnceCell 幂等自举迁移 127 的
// DDL，避免并发测试重复 DDL 触发锁/schema cache 竞争（42703 → 500）。
#[cfg(test)]
static IDEMPOTENCY_DDL: tokio::sync::OnceCell<()> = tokio::sync::OnceCell::const_new();

#[cfg(test)]
async fn ensure_idempotency_key_column(pool: &deadpool_postgres::Pool) {
    IDEMPOTENCY_DDL
        .get_or_try_init(|| async {
            let c = pool.get().await.map_err(|e| e.to_string())?;
            for ddl in [
                "ALTER TABLE x_work ADD COLUMN IF NOT EXISTS idempotency_key VARCHAR(255)",
                "CREATE UNIQUE INDEX IF NOT EXISTS uq_x_work_creator_idempotency_key ON x_work (creator, idempotency_key) WHERE idempotency_key IS NOT NULL",
            ] {
                c.execute(ddl, &[]).await.map_err(|e| e.to_string())?;
            }
            Ok::<(), String>(())
        })
        .await
        .unwrap();
}

#[cfg(test)]
mod tests {

    use axum::body::Body;
    use axum::http::{Method, Request, StatusCode};
    use deadpool_postgres::tokio_postgres::{Config, NoTls};
    use deadpool_postgres::{Manager, Pool};
    use serde_json::json;
    use shared::response::ActionResult;
    use shared::testing::test_pool;
    use tower::util::ServiceExt;

    fn build_test_pool() -> Pool {
        let mgr = Manager::new(Config::new(), NoTls);
        Pool::builder(mgr).max_size(1).build().unwrap()
    }

    #[test]
    fn test_create_process_action_result_format() {
        let result: ActionResult<serde_json::Value> = ActionResult::success(json!({
            "created": true,
            "id": "proc-1",
            "name": "My Process",
            "status": "draft"
        }));
        let json = serde_json::to_value(&result).unwrap();
        assert_eq!(json["type"], "success");
        assert_eq!(json["data"]["created"], true);
    }

    #[test]
    fn test_get_process_action_result_format() {
        let result: ActionResult<serde_json::Value> = ActionResult::success(json!({
            "id": "proc-1",
            "name": "Process Flow",
            "status": "active"
        }));
        let json = serde_json::to_value(&result).unwrap();
        assert_eq!(json["type"], "success");
        assert_eq!(json["data"]["id"], "proc-1");
    }

    #[test]
    fn test_list_processes_action_result_format() {
        let result: ActionResult<serde_json::Value> = ActionResult::success(json!({
            "count": 1,
            "data": [{"id": "proc-1", "status": "active"}]
        }));
        let json = serde_json::to_value(&result).unwrap();
        assert_eq!(json["type"], "success");
        assert_eq!(json["data"]["count"], 1);
    }

    #[test]
    fn test_cancel_process_action_result_format() {
        let result: ActionResult<serde_json::Value> = ActionResult::success(json!({
            "id": "proc-1",
            "cancelled": true
        }));
        let json = serde_json::to_value(&result).unwrap();
        assert_eq!(json["type"], "success");
        assert_eq!(json["data"]["cancelled"], true);
    }

    #[tokio::test]
    async fn test_create_process_route_exists() {
        let pool = build_test_pool();
        let app = crate::router(pool);

        let req = serde_json::to_string(&json!({
            "name": "My Process",
            "description": "A new process",
            "category": "default"
        }))
        .unwrap();

        let response = app
            .oneshot(
                Request::builder()
                    .uri("/processplatform/service/processing/create")
                    .method(Method::POST)
                    .header("content-type", "application/json")
                    .body(Body::from(req))
                    .unwrap(),
            )
            .await
            .unwrap();

        // 第五十三批：create_process 收会话门后无会话返 401（原 500）。
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn test_get_process_route_exists() {
        let pool = build_test_pool();
        let app = crate::router(pool);

        let response = app
            .oneshot(
                Request::builder()
                    .uri("/processplatform/service/processing/get/proc-1")
                    .method(Method::GET)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        // B-b4：get_process 收会话门后无会话返 401（原死池 503）。
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn test_list_processes_route_exists() {
        let pool = build_test_pool();
        let app = crate::router(pool);

        let response = app
            .oneshot(
                Request::builder()
                    .uri("/processplatform/service/processing/list/default")
                    .method(Method::GET)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    }

    #[tokio::test]
    async fn test_execute_process_route_exists() {
        let pool = build_test_pool();
        let app = crate::router(pool);

        let response = app
            .oneshot(
                Request::builder()
                    .uri("/processplatform/service/processing/execute/proc-1")
                    .method(Method::POST)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        // 路由存在且已先过会话门（四轮 R4-1）：无会话 401，不再直穿到 DB 层报 500。
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn test_cancel_process_instance_route_exists() {
        let pool = build_test_pool();
        let app = crate::router(pool);

        let response = app
            .oneshot(
                Request::builder()
                    .uri("/processplatform/service/processing/cancel/proc-1")
                    .method(Method::POST)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        // 同 execute：取消他人实例是归属写，路由存在且先过会话门 → 无会话 401。
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn test_get_process_instance_route_exists() {
        let pool = build_test_pool();
        let app = crate::router(pool);

        let response = app
            .oneshot(
                Request::builder()
                    .uri("/processplatform/service/processing/instance/proc-1")
                    .method(Method::GET)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        // 查询他人实例是归属读，路由存在且先过会话门 → 无会话 401（与 execute/cancel 同口径）。
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }
    #[tokio::test]
    async fn test_get_processplatform_service_processing() {
        let pool = build_test_pool();
        let app = crate::router(pool);
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/processplatform/service/processing/get/test-id")
                    .method(Method::GET)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_ne!(response.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn test_post_processplatform_service_processing() {
        let pool = build_test_pool();
        let app = crate::router(pool);
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/processplatform/service/processing/cancel/test-id")
                    .method(Method::POST)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_ne!(response.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn test_post_work_id_retract() {
        let pool = build_test_pool();
        let app = crate::router(pool);
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/work/test-id/retract")
                    .method(Method::POST)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_ne!(response.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn test_post_work_id_terminate() {
        let pool = build_test_pool();
        let app = crate::router(pool);
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/work/test-id/terminate")
                    .method(Method::POST)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_ne!(response.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn test_put_work_id_processing() {
        let pool = build_test_pool();
        let app = crate::router(pool);
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/work/test-id/processing")
                    .method(Method::PUT)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_ne!(response.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn test_work_start_status_transition_db_connected() {
        use shared::testing::is_db_available;

        if !is_db_available().await {
            eprintln!("skipping test_work_start_status_transition: DATABASE_URL not reachable");
            return;
        }

        let pool = test_pool();
        // t8：本用例直调 work_start（会写 application_name 列），不依赖其他测试的
        // ensure_schema 调用顺序；并发跑测试时须自举 schema 才能稳定通过。
        super::ensure_projection_columns(&pool).await;
        let work_id = "work-it-start-test";
        let client = pool.get().await.ok();

        // Seed a work record with pending status
        if let Some(c) = &client {
            let _ = c
                .execute(
                    "INSERT INTO x_work (id, title, process, application, work_status, creator, create_time, start_time) \
                     VALUES ($1, $2, $3, $4, $5, $6, NOW(), NOW()) \
                     ON CONFLICT (id) DO UPDATE SET work_status = EXCLUDED.work_status",
                    &[&work_id, &"Test Work Start", &"default", &"default", &"pending", &"system"],
                )
                .await;
        }

        // 四轮 R4-1 之后 work 启动要过「会话 + 发起人」双门：router 只 layer 了 Pool，
        // 走 HTTP 臂必然 401，故此处按 handler 直调，会话人与 seed 的 creator 同名以取放行分支。
        let resp = crate::work_start(
            axum::extract::Extension(pool.clone()),
            Some(axum::extract::Extension(shared::testing::test_session(
                "system",
            ))),
            axum::extract::Path(work_id.to_string()),
        )
        .await
        .expect("发起人启动自己的 work 应放行");
        let json = serde_json::to_value(&resp.0).unwrap();
        assert_eq!(json["type"], "success");
        assert_eq!(json["data"]["status"], "processing");

        let client = client.expect("db client");
        let status: String = client
            .query_one("SELECT work_status FROM x_work WHERE id = $1", &[&work_id])
            .await
            .unwrap()
            .get("work_status");
        assert_eq!(status, "processing", "启动状态必须落库");

        // 启动会建 Start Event 任务，收尾删净避免重复运行时任务无限堆积
        let removed = client
            .execute("DELETE FROM x_task WHERE work = $1", &[&work_id])
            .await
            .unwrap();
        assert!(
            removed >= 1,
            "启动必须创建 Start Event 任务，实删 {removed} 行"
        );
    }
}

// ═══════════════════════════════════════════════════════════════════
// plan002 U2：契约端点（u2 模块）行为测试
//
// 这些测试编码业务意图而非仅行为：
//  1. 归一化查重——同主键/同内容重复创建不产生新行（review/read/record/attachment/documentversion）；
//  2. IDOR 门禁——跨引用参数不匹配归属时必须拒绝而非静默删除（attachment/taskcompleted）；
//  3. 状态机事务性——read processing 迁移、snap suspend、task expire、v3 retract 均在事务内迁移状态；
//  4. JSONB 路径寻址——applicationdict/data 的 create/update/delete 遵循既定异常语义。
// ═══════════════════════════════════════════════════════════════════

#[cfg(test)]
mod u2_contract {

    use axum::body::Body;
    use axum::http::{Method, Request, StatusCode};
    use deadpool_postgres::Pool;
    use serde_json::{Value, json};
    use shared::testing::is_db_available;

    use shared::testing::test_pool;
    use tower::util::ServiceExt;

    /// 与 migration 079/020 等价的幂等 DDL 子集（测试自举，不污染其他用例）
    async fn ensure_schema(pool: &Pool) {
        let c = pool.get().await.unwrap();
        let ddl = [
            "CREATE TABLE IF NOT EXISTS x_application_dict (id VARCHAR(255) PRIMARY KEY, name VARCHAR(255), category VARCHAR(255), data JSONB DEFAULT '{}'::jsonb, creator VARCHAR(255), create_time TIMESTAMP DEFAULT NOW(), update_time TIMESTAMP DEFAULT NOW())",
            "CREATE TABLE IF NOT EXISTS x_data (scope VARCHAR(50) NOT NULL, bundle VARCHAR(255) NOT NULL, data JSONB DEFAULT '{}'::jsonb, create_time TIMESTAMP DEFAULT NOW(), update_time TIMESTAMP DEFAULT NOW(), PRIMARY KEY (scope, bundle))",
            "CREATE TABLE IF NOT EXISTS x_work (id VARCHAR(255) PRIMARY KEY, title VARCHAR(500) NOT NULL DEFAULT '', process VARCHAR(255) NOT NULL DEFAULT '', application VARCHAR(255), work_status VARCHAR(50) DEFAULT 'pending', creator VARCHAR(255), create_time TIMESTAMP DEFAULT NOW(), start_time TIMESTAMP, end_time TIMESTAMP, deleted_at TIMESTAMP)",
            "CREATE TABLE IF NOT EXISTS x_task (id VARCHAR(255) PRIMARY KEY, title VARCHAR(500), work VARCHAR(255) NOT NULL DEFAULT '', activity VARCHAR(255), activity_token VARCHAR(255), person VARCHAR(255), start_time TIMESTAMP, end_time TIMESTAMP, task_status VARCHAR(50) DEFAULT 'pending', create_time TIMESTAMP DEFAULT NOW(), deleted_at TIMESTAMP)",
            "CREATE TABLE IF NOT EXISTS x_review (id VARCHAR(255) PRIMARY KEY, work_id VARCHAR(255) NOT NULL DEFAULT '', reviewer VARCHAR(255), comment TEXT, status VARCHAR(50) DEFAULT 'pending', create_time TIMESTAMP DEFAULT NOW(), deleted_at TIMESTAMP)",
            "CREATE TABLE IF NOT EXISTS x_snap (id VARCHAR(255) PRIMARY KEY, work_id VARCHAR(255) NOT NULL DEFAULT '', snap_type VARCHAR(50) NOT NULL DEFAULT 'snap', snap_data JSONB, create_time TIMESTAMP DEFAULT NOW())",
            "CREATE TABLE IF NOT EXISTS x_record (id VARCHAR(255) PRIMARY KEY, work_id VARCHAR(255), task_id VARCHAR(255), record_type VARCHAR(50), content TEXT, creator VARCHAR(255), create_time TIMESTAMP DEFAULT NOW())",
            "CREATE TABLE IF NOT EXISTS x_workcompleted (id VARCHAR(255) PRIMARY KEY, work_id VARCHAR(255) NOT NULL DEFAULT '', completed_time TIMESTAMP DEFAULT NOW(), creator VARCHAR(255), create_time TIMESTAMP DEFAULT NOW())",
            "CREATE TABLE IF NOT EXISTS x_draft (id VARCHAR(255) PRIMARY KEY, work_id VARCHAR(255) NOT NULL DEFAULT '', content JSONB, creator VARCHAR(255), create_time TIMESTAMP DEFAULT NOW(), deleted_at TIMESTAMP)",
            "CREATE TABLE IF NOT EXISTS x_read (id VARCHAR(255) PRIMARY KEY, work_id VARCHAR(255) NOT NULL DEFAULT '', person VARCHAR(255) NOT NULL DEFAULT '', scope VARCHAR(50) NOT NULL DEFAULT 'work', read_time TIMESTAMP DEFAULT NOW(), deleted_at TIMESTAMP)",
            "CREATE TABLE IF NOT EXISTS x_readcompleted (id VARCHAR(255) PRIMARY KEY, work_id VARCHAR(255) NOT NULL DEFAULT '', person VARCHAR(255) NOT NULL DEFAULT '', completed_time TIMESTAMP DEFAULT NOW())",
            "CREATE TABLE IF NOT EXISTS x_attachment (id VARCHAR(255) PRIMARY KEY, work_id VARCHAR(255), workcompleted_id VARCHAR(255), name VARCHAR(255), content TEXT, creator VARCHAR(255), create_time TIMESTAMP DEFAULT NOW(), deleted_at TIMESTAMP)",
            "CREATE TABLE IF NOT EXISTS x_document_version (id VARCHAR(255) PRIMARY KEY, work_id VARCHAR(255) NOT NULL DEFAULT '', version INTEGER DEFAULT 1, content JSONB, creator VARCHAR(255), create_time TIMESTAMP DEFAULT NOW())",
            "CREATE TABLE IF NOT EXISTS x_job (id VARCHAR(255) PRIMARY KEY, work_id VARCHAR(255) NOT NULL DEFAULT '', person VARCHAR(255) NOT NULL DEFAULT '', activity_token VARCHAR(255), job_status VARCHAR(50) DEFAULT 'pending', create_time TIMESTAMP DEFAULT NOW(), start_time TIMESTAMP, end_time TIMESTAMP)",
            "CREATE TABLE IF NOT EXISTS x_process_definition (id VARCHAR(255) PRIMARY KEY, name VARCHAR(255) NOT NULL DEFAULT '', category VARCHAR(255), process_definition TEXT, version INTEGER DEFAULT 1, creator VARCHAR(255) DEFAULT 'system', status VARCHAR(50) DEFAULT 'disabled', create_time TIMESTAMP DEFAULT NOW(), update_time TIMESTAMP DEFAULT NOW())",
        ];
        for sql in ddl {
            c.execute(sql, &[]).await.unwrap();
        }
        c.execute(
            "ALTER TABLE x_read ADD COLUMN IF NOT EXISTS scope VARCHAR(50) NOT NULL DEFAULT 'work'",
            &[],
        )
        .await
        .unwrap();
        c.execute(
            "ALTER TABLE x_task ADD COLUMN IF NOT EXISTS next_task_identity VARCHAR(255)",
            &[],
        )
        .await
        .unwrap();
        // t8：镜像迁移 119 的投影列，进程级只自举一次；并发 DDL 会造成 42703/500。
        super::ensure_projection_columns(pool).await;
        // t94：镜像迁移 127 的 x_work.idempotency_key 与唯一索引，兼容未升到 127 的测试库。
        super::ensure_idempotency_key_column(pool).await;
    }

    fn app() -> axum::Router {
        crate::router(test_pool())
    }

    async fn send(method: Method, uri: &str, body: Option<Value>) -> (StatusCode, Value) {
        let req = match body {
            Some(v) => Request::builder()
                .uri(uri)
                .method(method)
                .header("content-type", "application/json")
                .body(Body::from(v.to_string()))
                .unwrap(),
            None => Request::builder()
                .uri(uri)
                .method(method)
                .body(Body::empty())
                .unwrap(),
        };
        let resp = app().oneshot(req).await.unwrap();
        let status = resp.status();
        let raw = axum::body::to_bytes(resp.into_body(), usize::MAX)
            .await
            .unwrap()
            .to_vec();
        assert_eq!(
            status,
            StatusCode::OK,
            "business errors are HTTP 200 per ActionResult contract; body={}",
            String::from_utf8_lossy(&raw)
        );
        let v: Value = serde_json::from_slice(&raw).unwrap();
        // 9-field envelope contract: type/data/message must exist at top level
        assert!(v.get("type").is_some(), "missing envelope field: type");
        assert!(
            v.get("message").is_some(),
            "missing envelope field: message"
        );
        assert!(v.get("date").is_some(), "missing envelope field: date");
        (status, v)
    }

    /// 2026-10 R4-2：以指定 person 注入会话后发请求，且**不**预断言 HTTP 200
    /// ——门禁收紧后要读 401 / 403，业务错误仍是 200 信封。
    async fn send_raw_as(
        method: Method,
        uri: &str,
        body: Option<Value>,
        person: &str,
    ) -> (StatusCode, Value) {
        let session = shared::session::Session {
            token: "test-token".to_string(),
            person_unique: person.to_string(),
            created_at: chrono::Utc::now().naive_utc(),
            expires_at: chrono::Utc::now().naive_utc() + chrono::Duration::hours(1),
        };
        let req = match body {
            Some(v) => Request::builder()
                .uri(uri)
                .method(method)
                .header("content-type", "application/json")
                .body(Body::from(v.to_string()))
                .unwrap(),
            None => Request::builder()
                .uri(uri)
                .method(method)
                .body(Body::empty())
                .unwrap(),
        };
        let resp = app()
            .layer(axum::Extension(session))
            .oneshot(req)
            .await
            .unwrap();
        let status = resp.status();
        let raw = axum::body::to_bytes(resp.into_body(), usize::MAX)
            .await
            .unwrap()
            .to_vec();
        let v: Value = serde_json::from_slice(&raw).unwrap_or_else(|_| json!({}));
        (status, v)
    }

    async fn count(pool: &Pool, sql: &str) -> i64 {
        let c = pool.get().await.unwrap();
        c.query_one(sql, &[]).await.unwrap().get::<_, i64>("c")
    }

    #[tokio::test]
    async fn u2_dict_path_set_then_delete_roundtrip() {
        if !is_db_available().await {
            eprintln!(
                "skipping u2_dict_path_set_then_delete_roundtrip: DATABASE_URL not reachable"
            );
            return;
        }
        if !is_db_available().await {
            eprintln!(
                "skipping u2_dict_path_set_then_delete_roundtrip: DATABASE_URL not reachable"
            );
            return;
        }
        let pool = test_pool();
        ensure_schema(&pool).await;
        let base = "/processplatform/service/processing/applicationdict";
        let body = json!({"k1": {"k2": "v"}});
        // 四轮 §三.9：dict_set_N / dict_del_N 宏生成体收 admin（x_application_dict 属系统级数据）。
        // 本臂改用真实 admin 会话，钉「admin 放行 + 路径寻址写入」；
        // 无会话 401 / 非 admin 403 由 security_gate_tests::dict_depth_writes_reject_without_admin 钉。
        let admin = seed_u2_admin().await;
        let (status, v) = send_raw_as(
            Method::PUT,
            &format!("{base}/dic-rt/p0/data"),
            Some(body),
            &admin,
        )
        .await;
        assert_eq!(
            status,
            StatusCode::OK,
            "admin 写深度路径字典应放行，实际 {status}"
        );
        assert_eq!(v["type"], "success");
        assert_eq!(
            v["data"]["value"]["p0"]["k1"]["k2"], "v",
            "\u{8def}\u{5f84}\u{5bfb}\u{5740}\u{5199}\u{5165}\u{5e94}\u{6302}\u{5728} p0 \u{952e}\u{4e0b}"
        );
        // R4-2：PUT applicationdict/{id}（写 name / 整只 data）收紧为仅 admin。
        // 本臂钉住「非 admin 会话 403」；admin 放行侧与真实落库见
        // security_gate_tests::dict_edit_allowed_for_admin_and_lands。
        let (status, _) = send_raw_as(
            Method::PUT,
            &format!("{base}/dic-rt"),
            Some(json!({"name": "n"})),
            "test-person",
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN, "非 admin 写字典名必须 403");
        let (status, v) = send_raw_as(
            Method::DELETE,
            &format!("{base}/dic-rt/p0/data"),
            None,
            &admin,
        )
        .await;
        assert_eq!(
            status,
            StatusCode::OK,
            "admin 删深度路径字典段应放行，实际 {status}"
        );
        assert_eq!(v["type"], "success");
        let n = count(&pool, "SELECT COUNT(*) AS c FROM x_application_dict WHERE id='dic-rt' AND data::text LIKE '%p0%' OR data::text LIKE '%k1%'").await;
        assert_eq!(n, 0, "删除后键 k1 不得残留");
        let c = pool.get().await.unwrap();
        c.execute("DELETE FROM x_application_dict WHERE id='dic-rt'", &[])
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn u2_data_work_create_then_update_conflict_semantics() {
        if !is_db_available().await {
            eprintln!(
                "skipping u2_data_work_create_then_update_conflict_semantics: DATABASE_URL not reachable"
            );
            return;
        }
        if !is_db_available().await {
            eprintln!(
                "skipping u2_data_work_create_then_update_conflict_semantics: DATABASE_URL not reachable"
            );
            return;
        }
        let pool = test_pool();
        ensure_schema(&pool).await;
        {
            let c = pool.get().await.unwrap();
            c.execute(
                "DELETE FROM x_data WHERE scope='work' AND bundle='dw-1'",
                &[],
            )
            .await
            .unwrap();
            c.execute("DELETE FROM x_work WHERE id='dw-1'", &[])
                .await
                .unwrap();
            c.execute(
                "INSERT INTO x_work (id,title,process,creator) VALUES ('dw-1','t','p','system')",
                &[],
            )
            .await
            .unwrap();
        }
        let base = "/processplatform/service/processing/data/work/dw-1";
        // dw-1 的 creator 种子为 'system'，调用方同样用 'system' 身份即属主，门禁放行。
        // 第四十三批给 data/work/* 数据面收 `x_work.creator` 归属门后，裸 `send`（无会话）
        // 会回 401，这里改用注入属主会话的 `send_raw_as`。
        let (s, v) = send_raw_as(Method::POST, base, Some(json!({"a":1})), "system").await;
        assert_eq!(s, StatusCode::OK, "属主建数据应放行");
        assert_eq!(v["type"], "success");
        let (s, v) = send_raw_as(Method::POST, base, Some(json!({"a":2})), "system").await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(v["type"], "error", "ExceptionDataAlreadyExist 语义");
        let (s, v) = send_raw_as(
            Method::POST,
            &format!("{base}/b"),
            Some(json!(true)),
            "system",
        )
        .await;
        assert_eq!(s, StatusCode::OK, "新键创建应放行");
        assert_eq!(v["type"], "success", "新键创建应成功");
        let (s, v) = send_raw_as(Method::PUT, &format!("{base}/a"), Some(json!(9)), "system").await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(v["data"]["value"]["a"], 9);
        let (s, v) = send_raw_as(Method::POST, &format!("{base}/delete"), None, "system").await;
        assert_eq!(s, StatusCode::OK, "属主删数据应放行");
        assert_eq!(v["type"], "success");
        let n = count(
            &pool,
            "SELECT COUNT(*) AS c FROM x_data WHERE scope='work' AND bundle='dw-1'",
        )
        .await;
        assert_eq!(n, 0);
        let c = pool.get().await.unwrap();
        c.execute("DELETE FROM x_work WHERE id='dw-1'", &[])
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn u2_attachment_copy_dedups_by_name() {
        if !is_db_available().await {
            eprintln!("skipping u2_attachment_copy_dedups_by_name: DATABASE_URL not reachable");
            return;
        }
        if !is_db_available().await {
            eprintln!("skipping u2_attachment_copy_dedups_by_name: DATABASE_URL not reachable");
            return;
        }
        let pool = test_pool();
        ensure_schema(&pool).await;
        {
            let c = pool.get().await.unwrap();
            c.execute("DELETE FROM x_attachment WHERE work_id IN ('att-src-w','att-dst-w') OR id LIKE 'att-copy-%'", &[]).await.unwrap();
            for w in ["att-src-w", "att-dst-w"] {
                c.execute("DELETE FROM x_work WHERE id=$1", &[&w])
                    .await
                    .unwrap();
                c.execute(
                    "INSERT INTO x_work (id,title,process,creator) VALUES ($1,'t','p','system')",
                    &[&w],
                )
                .await
                .unwrap();
            }
            c.execute("INSERT INTO x_attachment (id, work_id, name) VALUES ('att-src-a','att-src-w','doc.pdf')", &[]).await.unwrap();
        }
        let url = "/processplatform/service/processing/attachment/copy/work/att-dst-w";
        let body = json!({"attachmentList": ["att-src-a"]});
        // R4-2：往他人工作复制附件按目标 work 的发起人判定（本臂 seed 为 system）
        let (status, v1) = send_raw_as(Method::POST, url, Some(body.clone()), "system").await;
        assert_eq!(status, StatusCode::OK, "发起人向自己的 work 复制附件应放行");
        assert_eq!(v1["data"]["successList"][0]["copied"], true);
        let (s_stranger, _) =
            send_raw_as(Method::POST, url, Some(body.clone()), "att-stranger").await;
        assert_eq!(
            s_stranger,
            StatusCode::FORBIDDEN,
            "非目标 work 发起人不得往里复制附件"
        );
        let (_, v2) = send_raw_as(Method::POST, url, Some(body), "system").await;
        assert_eq!(v2["data"]["successList"][0]["copied"], false);
        assert_eq!(v2["data"]["successList"][0]["reason"], "already exist");
        let n = count(
            &pool,
            "SELECT COUNT(*) AS c FROM x_attachment WHERE work_id='att-dst-w' AND name='doc.pdf'",
        )
        .await;
        assert_eq!(n, 1, "目标 work 下同名附件不得重复");
        let c = pool.get().await.unwrap();
        c.execute(
            "DELETE FROM x_attachment WHERE work_id IN ('att-src-w','att-dst-w')",
            &[],
        )
        .await
        .unwrap();
        c.execute(
            "DELETE FROM x_work WHERE id IN ('att-src-w','att-dst-w')",
            &[],
        )
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn u2_attachment_delete_with_wrong_work_is_idor_rejected() {
        if !is_db_available().await {
            eprintln!(
                "skipping u2_attachment_delete_with_wrong_work_is_idor_rejected: DATABASE_URL not reachable"
            );
            return;
        }
        if !is_db_available().await {
            eprintln!(
                "skipping u2_attachment_delete_with_wrong_work_is_idor_rejected: DATABASE_URL not reachable"
            );
            return;
        }
        let pool = test_pool();
        ensure_schema(&pool).await;
        {
            let c = pool.get().await.unwrap();
            c.execute("DELETE FROM x_attachment WHERE id='att-x'", &[])
                .await
                .unwrap();
            c.execute(
                "INSERT INTO x_attachment (id, work_id, name) VALUES ('att-x','w-owner','f.txt')",
                &[],
            )
            .await
            .unwrap();
        }
        let url = "/processplatform/service/processing/attachment/att-x/work/w-other";
        // 附件×work 的 IDOR 门排在上传者门之前：跨 work 引用仍以业务错误拒绝（200 信封）
        let (status, v) = send_raw_as(Method::DELETE, url, None, "att-other-person").await;
        assert_eq!(
            status,
            StatusCode::OK,
            "业务错误按 ActionResult 契约仍走 200"
        );
        assert_eq!(v["type"], "error", "附件不属于该 work 时必须拒绝");
        let n = count(
            &pool,
            "SELECT COUNT(*) AS c FROM x_attachment WHERE id='att-x' AND deleted_at IS NULL",
        )
        .await;
        assert_eq!(n, 1, "被拒绝的删除不得落盘");
        let c = pool.get().await.unwrap();
        c.execute("DELETE FROM x_attachment WHERE id='att-x'", &[])
            .await
            .unwrap();
    }

    /// 按 `is_admin` 的真实口径（auth_role.name='admin' ∧ 未删未禁，经 auth_person_role
    /// 关联）幂等造一个 admin，返回其 unique_id 供 `send_raw_as` 注入会话。
    async fn seed_u2_admin() -> String {
        let person = "u-r48-review-admin";
        let c = test_pool().get().await.unwrap();
        c.execute(
            "INSERT INTO auth_role (id, name, disable) VALUES ('r48-role-admin', 'admin', false) ON CONFLICT (id) DO NOTHING",
            &[],
        )
        .await
        .unwrap();
        shared::testing::upsert_fixture_person(&c, person, person, "r48 admin").await;
        c.execute(
            "INSERT INTO auth_person_role (person_id, role_id, unit_id) VALUES ($1, 'r48-role-admin', 'r48-unit') ON CONFLICT DO NOTHING",
            &[&person.to_string()],
        )
        .await
        .unwrap();
        person.to_string()
    }

    /// review/create/work 的 upsert 去重语义：同 (work, reviewer) 第二次调用必须进
    /// failureList 而不是重复建行。四轮 N-01 收 admin 后本用例先钉授权口径。
    #[tokio::test]
    async fn u2_review_create_dedups_same_reviewer_per_work() {
        if !is_db_available().await {
            eprintln!(
                "skipping u2_review_create_dedups_same_reviewer_per_work: DATABASE_URL not reachable"
            );
            return;
        }
        if !is_db_available().await {
            eprintln!(
                "skipping u2_review_create_dedups_same_reviewer_per_work: DATABASE_URL not reachable"
            );
            return;
        }
        let pool = test_pool();
        ensure_schema(&pool).await;
        {
            let c = pool.get().await.unwrap();
            c.execute("DELETE FROM x_review WHERE work_id='rev-w'", &[])
                .await
                .unwrap();
            c.execute("DELETE FROM x_work WHERE id='rev-w'", &[])
                .await
                .unwrap();
            c.execute(
                "INSERT INTO x_work (id,title,process,creator) VALUES ('rev-w','t','p','system')",
                &[],
            )
            .await
            .unwrap();
        }
        let url = "/processplatform/service/processing/review/create/work";
        let body = json!({"work": "rev-w", "personList": ["alice@P"]});

        // 四轮 N-01 活口：`x_review` 审批链写收 admin（reviewer 由请求体任意指定，
        // 且同 (work,person) 一旦写入便永久去重）。先钉住授权口径，再谈 upsert 语义。
        let (forbidden, _) = send_raw_as(
            Method::POST,
            url,
            Some(body.clone()),
            "u-r48-review-nonadmin",
        )
        .await;
        assert_eq!(
            forbidden,
            StatusCode::FORBIDDEN,
            "非 admin 给他人 work 挂评审人必须 403"
        );
        assert_eq!(
            count(
                &pool,
                "SELECT COUNT(*) AS c FROM x_review WHERE work_id='rev-w' AND reviewer='alice@P'",
            )
            .await,
            0,
            "拒绝路径不得建出评审行"
        );

        let admin = seed_u2_admin().await;
        let (status, v1) = send_raw_as(Method::POST, url, Some(body.clone()), &admin).await;
        assert_eq!(status, StatusCode::OK, "admin 放行后才是业务 200 信封");
        assert_eq!(v1["data"]["successList"].as_array().unwrap().len(), 1);
        let (_, v2) = send_raw_as(Method::POST, url, Some(body), &admin).await;
        assert_eq!(v2["data"]["failureList"][0]["reason"], "already exist");
        let n = count(
            &pool,
            "SELECT COUNT(*) AS c FROM x_review WHERE work_id='rev-w' AND reviewer='alice@P'",
        )
        .await;
        assert_eq!(n, 1, "同 (work,reviewer) 不得重复建评");
        let c = pool.get().await.unwrap();
        c.execute("DELETE FROM x_review WHERE work_id='rev-w'", &[])
            .await
            .unwrap();
        c.execute("DELETE FROM x_work WHERE id='rev-w'", &[])
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn u2_read_processing_moves_row_into_completed_exactly_once() {
        if !is_db_available().await {
            eprintln!(
                "skipping u2_read_processing_moves_row_into_completed_exactly_once: DATABASE_URL not reachable"
            );
            return;
        }
        if !is_db_available().await {
            eprintln!(
                "skipping u2_read_processing_moves_row_into_completed_exactly_once: DATABASE_URL not reachable"
            );
            return;
        }
        let pool = test_pool();
        ensure_schema(&pool).await;
        {
            let c = pool.get().await.unwrap();
            c.execute("DELETE FROM x_read WHERE id='read-mv'", &[])
                .await
                .unwrap();
            c.execute(
                "DELETE FROM x_readcompleted WHERE work_id='read-w' AND person='bob@P'",
                &[],
            )
            .await
            .unwrap();
            c.execute(
                "INSERT INTO x_read (id, work_id, person) VALUES ('read-mv','read-w','bob@P')",
                &[],
            )
            .await
            .unwrap();
        }
        let url = "/processplatform/service/processing/read/read-mv/processing";
        // R4-2：标记已读按该待阅记录的阅读人判定，需本人会话（bob@P）
        let (status, v) = send_raw_as(Method::PUT, url, None, "bob@P").await;
        assert_eq!(status, StatusCode::OK, "阅读人标记自己的待阅应放行");
        assert_eq!(v["type"], "success");
        assert!(v["data"]["readCompletedId"].as_str().is_some());
        let active = count(
            &pool,
            "SELECT COUNT(*) AS c FROM x_read WHERE id='read-mv' AND deleted_at IS NULL",
        )
        .await;
        assert_eq!(active, 0, "已读后源记录必须退出待阅");
        let done = count(
            &pool,
            "SELECT COUNT(*) AS c FROM x_readcompleted WHERE work_id='read-w' AND person='bob@P'",
        )
        .await;
        assert_eq!(done, 1);
        let c = pool.get().await.unwrap();
        c.execute("DELETE FROM x_read WHERE id='read-mv'", &[])
            .await
            .unwrap();
        c.execute(
            "DELETE FROM x_readcompleted WHERE work_id='read-w' AND person='bob@P'",
            &[],
        )
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn u2_record_create_is_content_deduped() {
        if !is_db_available().await {
            eprintln!("skipping u2_record_create_is_content_deduped: DATABASE_URL not reachable");
            return;
        }
        if !is_db_available().await {
            eprintln!("skipping u2_record_create_is_content_deduped: DATABASE_URL not reachable");
            return;
        }
        let pool = test_pool();
        ensure_schema(&pool).await;
        // 第十二批起 record create 收「会话 + work 发起人」双门（`u4_require_work_owner`）：
        // 必须先有这份 work 与它的发起人，再以发起人身份发请求（原用例裸调 send，收 401）。
        const REC_OWNER: &str = "u2-rec-job-owner";
        {
            let c = pool.get().await.unwrap();
            c.execute(
                "DELETE FROM x_record WHERE work_id='rec-job' AND record_type='info'",
                &[],
            )
            .await
            .unwrap();
            c.execute("DELETE FROM x_work WHERE id='rec-job'", &[])
                .await
                .unwrap();
            c.execute(
                "INSERT INTO x_work (id, title, process, creator) VALUES ('rec-job', 't', 'p', $1)",
                &[&REC_OWNER.to_string()],
            )
            .await
            .unwrap();
        }
        let url = "/processplatform/service/processing/record/job/rec-job";
        let body = json!({"recordType": "Info", "content": 424242});
        let (st1, v1) = send_raw_as(Method::POST, url, Some(body.clone()), REC_OWNER).await;
        assert_eq!(st1, StatusCode::OK, "发起人提交记录必须 200: {v1}");
        assert_ne!(v1["data"]["duplicated"], true);
        let (st2, v2) = send_raw_as(Method::POST, url, Some(body), REC_OWNER).await;
        assert_eq!(st2, StatusCode::OK, "发起人重复提交仍是 200 信封: {v2}");
        assert_eq!(v2["data"]["duplicated"], true, "同内容重复提交必须去重");
        let n = count(&pool, "SELECT COUNT(*) AS c FROM x_record WHERE work_id='rec-job' AND record_type='info' AND content = '424242'").await;
        assert_eq!(n, 1);
        let c = pool.get().await.unwrap();
        c.execute(
            "DELETE FROM x_record WHERE work_id='rec-job' AND record_type='info'",
            &[],
        )
        .await
        .unwrap();
        c.execute("DELETE FROM x_work WHERE id='rec-job'", &[])
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn u2_documentversion_versions_increment_monotonically() {
        if !is_db_available().await {
            eprintln!(
                "skipping u2_documentversion_versions_increment_monotonically: DATABASE_URL not reachable"
            );
            return;
        }
        if !is_db_available().await {
            eprintln!(
                "skipping u2_documentversion_versions_increment_monotonically: DATABASE_URL not reachable"
            );
            return;
        }
        let pool = test_pool();
        ensure_schema(&pool).await;
        {
            let c = pool.get().await.unwrap();
            c.execute("DELETE FROM x_document_version WHERE work_id='dv-w'", &[])
                .await
                .unwrap();
            c.execute("DELETE FROM x_work WHERE id='dv-w'", &[])
                .await
                .unwrap();
            c.execute(
                "INSERT INTO x_work (id,title,process,creator) VALUES ('dv-w','t','p','system')",
                &[],
            )
            .await
            .unwrap();
        }
        let url = "/processplatform/service/processing/documentversion/work/dv-w";
        // R4-2：文档版本写按父 work 发起人判定，且版本作者取会话权威（不再取请求体 / system）
        let (status, v1) = send_raw_as(
            Method::POST,
            url,
            Some(json!({ "creator": "u42-spoof" })),
            "system",
        )
        .await;
        assert_eq!(
            status,
            StatusCode::OK,
            "发起人给自己的 work 建文档版本应放行"
        );
        let (s_stranger, _) = send_raw_as(Method::POST, url, Some(json!({})), "dv-stranger").await;
        assert_eq!(
            s_stranger,
            StatusCode::FORBIDDEN,
            "非发起人不得为他人 work 建版本"
        );
        let (_, v2) = send_raw_as(Method::POST, url, Some(json!({})), "system").await;
        let s1 = v1["data"]["version"].as_i64().unwrap();
        let s2 = v2["data"]["version"].as_i64().unwrap();
        assert_eq!(s2, s1 + 1, "版本号必须严格递增");
        let creator: String = pool
            .get()
            .await
            .unwrap()
            .query_one(
                "SELECT creator FROM x_document_version WHERE work_id='dv-w' ORDER BY version LIMIT 1",
                &[],
            )
            .await
            .unwrap()
            .get("creator");
        assert_eq!(
            creator, "system",
            "版本作者必须是会话身份，不能是请求体传值"
        );
        let c = pool.get().await.unwrap();
        c.execute("DELETE FROM x_document_version WHERE work_id='dv-w'", &[])
            .await
            .unwrap();
        c.execute("DELETE FROM x_work WHERE id='dv-w'", &[])
            .await
            .unwrap();
    }

    // 轮59 回归：MAX(version)+1 无锁时两并发创建读到相同 MAX 而重复版本号；
    // 父 work 行 FOR UPDATE 串行化后必须互异。
    #[tokio::test]
    async fn u2_documentversion_concurrent_creates_no_duplicate_versions() {
        if !is_db_available().await {
            eprintln!(
                "skipping u2_documentversion_concurrent_creates_no_duplicate_versions: DATABASE_URL not reachable"
            );
            return;
        }
        let pool = test_pool();
        ensure_schema(&pool).await;
        {
            let c = pool.get().await.unwrap();
            c.execute(
                "DELETE FROM x_document_version WHERE work_id='dv-race'",
                &[],
            )
            .await
            .unwrap();
            c.execute("DELETE FROM x_work WHERE id='dv-race'", &[])
                .await
                .unwrap();
            c.execute(
                "INSERT INTO x_work (id,title,process,creator) VALUES ('dv-race','t','p','system')",
                &[],
            )
            .await
            .unwrap();
        }
        // 共享同一 pool（max_size=5）使两请求真正并发执行
        // R4-2：该写现按父 work 发起人（seed 为 system）判定，两并发请求带同一会话
        let session = shared::session::Session {
            token: "test-token".to_string(),
            person_unique: "system".to_string(),
            created_at: chrono::Utc::now().naive_utc(),
            expires_at: chrono::Utc::now().naive_utc() + chrono::Duration::hours(1),
        };
        let app = crate::router(pool.clone()).layer(axum::Extension(session));
        let make_req = || {
            Request::builder()
                .uri("/processplatform/service/processing/documentversion/work/dv-race")
                .method(Method::POST)
                .header("content-type", "application/json")
                .body(Body::from(json!({}).to_string()))
                .unwrap()
        };
        let (r1, r2) = tokio::join!(
            app.clone().oneshot(make_req()),
            app.clone().oneshot(make_req())
        );
        let parse = |resp: axum::response::Response| async {
            assert_eq!(resp.status(), StatusCode::OK);
            let raw = axum::body::to_bytes(resp.into_body(), usize::MAX)
                .await
                .unwrap();
            let v: Value = serde_json::from_slice(&raw).unwrap();
            v["data"]["version"].as_i64().expect("version must exist")
        };
        let s1 = parse(r1.unwrap()).await;
        let s2 = parse(r2.unwrap()).await;
        assert_ne!(s1, s2, "并发创建不得产生重复版本号（FOR UPDATE 串行化）");
        let distinct = count(
            &pool,
            "SELECT COUNT(DISTINCT version) AS c FROM x_document_version WHERE work_id='dv-race'",
        )
        .await;
        assert_eq!(distinct, 2, "落库版本号必须互异");
        let c = pool.get().await.unwrap();
        c.execute(
            "DELETE FROM x_document_version WHERE work_id='dv-race'",
            &[],
        )
        .await
        .unwrap();
        c.execute("DELETE FROM x_work WHERE id='dv-race'", &[])
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn u2_snap_suspend_snapshots_and_sets_status() {
        if !is_db_available().await {
            eprintln!(
                "skipping u2_snap_suspend_snapshots_and_sets_status: DATABASE_URL not reachable"
            );
            return;
        }
        if !is_db_available().await {
            eprintln!(
                "skipping u2_snap_suspend_snapshots_and_sets_status: DATABASE_URL not reachable"
            );
            return;
        }
        let pool = test_pool();
        ensure_schema(&pool).await;
        {
            let c = pool.get().await.unwrap();
            c.execute("DELETE FROM x_snap WHERE work_id='sus-w'", &[])
                .await
                .unwrap();
            c.execute("DELETE FROM x_work WHERE id='sus-w'", &[])
                .await
                .unwrap();
            c.execute("INSERT INTO x_work (id,title,process,work_status,creator) VALUES ('sus-w','t','p','processing','system')", &[]).await.unwrap();
        }
        let url = "/processplatform/service/processing/snap/work/sus-w/type/suspend";
        // 第十六批：本把 GET 上挂快照写，收紧为「发起人或 admin」；种子行 creator='system'，
        // 故以 system 会话调用。无会话 401 / 陌生会话 403 由 security_gate_tests 取证。
        let (status, v) = send_raw_as(Method::GET, url, None, "system").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(v["type"], "success");
        let n = count(
            &pool,
            "SELECT COUNT(*) AS c FROM x_snap WHERE work_id='sus-w' AND snap_type='suspend'",
        )
        .await;
        assert_eq!(n, 1, "挂起必须产生快照");
        let st: String = {
            let c = pool.get().await.unwrap();
            c.query_one("SELECT work_status FROM x_work WHERE id='sus-w'", &[])
                .await
                .unwrap()
                .get("work_status")
        };
        assert_eq!(st, "suspended");
        let c = pool.get().await.unwrap();
        c.execute("DELETE FROM x_snap WHERE work_id='sus-w'", &[])
            .await
            .unwrap();
        c.execute("DELETE FROM x_work WHERE id='sus-w'", &[])
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn u2_taskcompleted_press_cross_work_rejected_then_dedup() {
        if !is_db_available().await {
            eprintln!(
                "skipping u2_taskcompleted_press_cross_work_rejected_then_dedup: DATABASE_URL not reachable"
            );
            return;
        }
        if !is_db_available().await {
            eprintln!(
                "skipping u2_taskcompleted_press_cross_work_rejected_then_dedup: DATABASE_URL not reachable"
            );
            return;
        }
        let pool = test_pool();
        ensure_schema(&pool).await;
        {
            let c = pool.get().await.unwrap();
            c.execute("DELETE FROM x_readcompleted WHERE id='tc-press'", &[])
                .await
                .unwrap();
            c.execute(
                "DELETE FROM x_record WHERE work_id IN ('tc-w','tc-other') AND record_type='press'",
                &[],
            )
            .await
            .unwrap();
            for w in ["tc-w", "tc-other"] {
                c.execute("DELETE FROM x_work WHERE id = $1", &[&w.to_string()])
                    .await
                    .unwrap();
            }
            // 两把 work 同属 p@P：让「跨 work 催办」这一支先过归属门、再由 IDOR 等值校验拒绝。
            // 若 tc-other 不存在或属他人，读到的 403 会被误当成 IDOR 的读数——两道门各自可证。
            for w in ["tc-w", "tc-other"] {
                c.execute(
                    "INSERT INTO x_work (id,title,process,work_status,creator) VALUES ($1,'t','p','completed','p@P')",
                    &[&w.to_string()],
                )
                .await
                .unwrap();
            }
            c.execute("INSERT INTO x_readcompleted (id, work_id, person) VALUES ('tc-press','tc-w','p@P')", &[]).await.unwrap();
        }
        let wrong =
            "/processplatform/service/processing/taskcompleted/tc-press/press/work/tc-other";
        let (status, v) = send_raw_as(Method::GET, wrong, None, "p@P").await;
        assert_eq!(
            status,
            StatusCode::OK,
            "归属门放行后，跨 work 由业务错误信封返回"
        );
        assert_eq!(v["type"], "error", "IDOR：记录不属于该 work 时必须拒绝催办");
        let right = "/processplatform/service/processing/taskcompleted/tc-press/press/work/tc-w";
        // 第十六批：流程之外的会话按 ID 催办他人已完成项，归属门 403 且零留痕。
        let (s403, _) = send_raw_as(Method::GET, right, None, "x@X").await;
        assert_eq!(s403, StatusCode::FORBIDDEN, "非发起人催办必须 403");
        let after_intruder = count(
            &pool,
            "SELECT COUNT(*) AS c FROM x_record WHERE work_id='tc-w' AND record_type='press'",
        )
        .await;
        assert_eq!(after_intruder, 0, "403 之后不得留下任何催办记录");
        let (status1, v1) = send_raw_as(Method::GET, right, None, "p@P").await;
        assert_eq!(status1, StatusCode::OK);
        assert_ne!(v1["data"]["duplicated"], true);
        let (_, v2) = send_raw_as(Method::GET, right, None, "p@P").await;
        assert_eq!(v2["data"]["duplicated"], true);
        let n = count(
            &pool,
            "SELECT COUNT(*) AS c FROM x_record WHERE work_id='tc-w' AND record_type='press'",
        )
        .await;
        assert_eq!(n, 1);
        let c = pool.get().await.unwrap();
        c.execute("DELETE FROM x_readcompleted WHERE id='tc-press'", &[])
            .await
            .unwrap();
        c.execute(
            "DELETE FROM x_record WHERE work_id IN ('tc-w','tc-other') AND record_type='press'",
            &[],
        )
        .await
        .unwrap();
        for w in ["tc-w", "tc-other"] {
            c.execute("DELETE FROM x_work WHERE id = $1", &[&w.to_string()])
                .await
                .unwrap();
        }
    }

    #[tokio::test]
    async fn u2_touch_clean_event_removes_only_stale_events() {
        if !is_db_available().await {
            eprintln!(
                "skipping u2_touch_clean_event_removes_only_stale_events: DATABASE_URL not reachable"
            );
            return;
        }
        if !is_db_available().await {
            eprintln!(
                "skipping u2_touch_clean_event_removes_only_stale_events: DATABASE_URL not reachable"
            );
            return;
        }
        let pool = test_pool();
        ensure_schema(&pool).await;
        {
            let c = pool.get().await.unwrap();
            c.execute("DELETE FROM x_record WHERE id IN ('ev-old','ev-new')", &[])
                .await
                .unwrap();
            c.execute("INSERT INTO x_record (id, work_id, record_type, content, create_time) VALUES ('ev-old','w','event','x', NOW() - INTERVAL '48 hours')", &[]).await.unwrap();
            c.execute("INSERT INTO x_record (id, work_id, record_type, content) VALUES ('ev-new','w','event','x')", &[]).await.unwrap();
        }
        let url = "/processplatform/service/processing/touch/cleanevent";
        // 2026-11 授权缺陷修复：touch/* 统一改为 POST + admin 门禁
        let admin = seed_u2_admin().await;
        let (status, v) = send_raw_as(Method::POST, url, None, &admin).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(v["type"], "success");
        let old_gone = count(
            &pool,
            "SELECT COUNT(*) AS c FROM x_record WHERE id='ev-old'",
        )
        .await;
        let new_kept = count(
            &pool,
            "SELECT COUNT(*) AS c FROM x_record WHERE id='ev-new'",
        )
        .await;
        assert_eq!(old_gone, 0, "超 24h 的陈旧事件必须清理");
        assert_eq!(new_kept, 1, "24h 内的事件不得误删");
        let c = pool.get().await.unwrap();
        c.execute("DELETE FROM x_record WHERE id IN ('ev-old','ev-new')", &[])
            .await
            .unwrap();
    }

    const TOUCH_PATHS: [&str; 8] = [
        "cleanevent",
        "deletedraft",
        "handoverjob",
        "loglongdetained",
        "merge",
        "mergeitem",
        "touchdelay",
        "urge",
    ];

    /// 2026-11 授权缺陷：touch/* 不得再由 GET 触发写；GET 必须 405。
    #[tokio::test]
    async fn u2_touch_routes_reject_get() {
        for path in TOUCH_PATHS {
            let uri = format!("/processplatform/service/processing/touch/{path}");
            let req = Request::builder()
                .uri(&uri)
                .method(Method::GET)
                .body(Body::empty())
                .unwrap();
            let resp = app().oneshot(req).await.unwrap();
            assert_eq!(
                resp.status(),
                StatusCode::METHOD_NOT_ALLOWED,
                "{uri} GET 必须 405（不再允许 GET 触发写）"
            );
        }
    }

    /// 路由级门禁：匿名 POST 401，非 admin POST 403。
    #[tokio::test]
    async fn u2_touch_routes_require_admin() {
        for path in TOUCH_PATHS {
            let uri = format!("/processplatform/service/processing/touch/{path}");
            let req = Request::builder()
                .uri(&uri)
                .method(Method::POST)
                .body(Body::empty())
                .unwrap();
            let resp = app().oneshot(req).await.unwrap();
            assert_eq!(
                resp.status(),
                StatusCode::UNAUTHORIZED,
                "{uri} 匿名 POST 必须 401"
            );
            let (status, _) = send_raw_as(Method::POST, &uri, None, "u-nonadmin").await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "{uri} 非 admin POST 必须 403"
            );
        }
    }

    /// 业务日界 = 北京自然日 00:00，与存量 UTC 裸时间列比较前必须换算到 UTC。
    /// 全部用固定时刻，与真实钟点无关；并校验 Rust 实现与 SQL 等价表达式一致
    /// （实现只换边界、不改写入时基）。
    #[tokio::test]
    async fn u2_business_day_bucket_is_utc8_in_early_morning_window() {
        if !is_db_available().await {
            eprintln!(
                "skipping u2_business_day_bucket_is_utc8_in_early_morning_window: DATABASE_URL not reachable"
            );
            return;
        }
        let pool = test_pool();
        let c = pool.get().await.unwrap();
        // (输入时刻, 期望的业务日界 = UTC 裸时间)
        let cases = [
            ("2026-11-04T16:30:00Z", "2026-11-04 16:00:00"), // 北京 11-05 00:30（早窗）
            ("2026-11-04T15:59:59Z", "2026-11-03 16:00:00"), // 北京 11-04 23:59:59（前一自然日）
            ("2026-11-05T00:00:00Z", "2026-11-04 16:00:00"), // 北京 11-05 08:00（早窗出口）
        ];
        for (input, expect) in cases {
            let now = chrono::DateTime::parse_from_rfc3339(input)
                .unwrap()
                .with_timezone(&chrono::Utc);
            let rust = crate::u2::business_day_start_utc(now);
            assert_eq!(rust.to_string(), expect, "Rust 业务日界 {input}");
            let sql: chrono::NaiveDateTime = c
                .query_one(
                    "SELECT (date_trunc('day', ($1::timestamptz AT TIME ZONE 'Asia/Shanghai')) \
                     AT TIME ZONE 'Asia/Shanghai') AT TIME ZONE 'UTC'",
                    &[&now],
                )
                .await
                .unwrap()
                .get(0);
            assert_eq!(sql.to_string(), expect, "SQL 业务日界 {input}");
        }
    }

    #[tokio::test]
    async fn u2_work_v3_retract_cancels_active_tasks_transactionally() {
        if !is_db_available().await {
            eprintln!(
                "skipping u2_work_v3_retract_cancels_active_tasks_transactionally: DATABASE_URL not reachable"
            );
            return;
        }
        let pool = test_pool();
        ensure_schema(&pool).await;
        {
            let c = pool.get().await.unwrap();
            c.execute("DELETE FROM x_task WHERE work='ret-w'", &[])
                .await
                .unwrap();
            c.execute(
                "DELETE FROM x_record WHERE work_id='ret-w' AND record_type='retract'",
                &[],
            )
            .await
            .unwrap();
            c.execute("DELETE FROM x_work WHERE id='ret-w'", &[])
                .await
                .unwrap();
            c.execute(
                "INSERT INTO x_work (id,title,process,creator) VALUES ('ret-w','t','p','u42-retract-owner')",
                &[],
            )
            .await
            .unwrap();
            c.execute("INSERT INTO x_task (id,title,work,person,task_status) VALUES ('ret-t1','t','ret-w','p@P','active')", &[]).await.unwrap();
        }
        let url = "/processplatform/service/processing/work/v3/retract";
        // R4-2 后该写按 x_work.creator 判归属：以发起人会话发送（拒绝侧见
        // security_gate_tests 的 work_delete / task_delete 归属臂）
        let (status, v) = send_raw_as(
            Method::POST,
            url,
            Some(json!({"work": "ret-w"})),
            "u42-retract-owner",
        )
        .await;
        assert_eq!(status, StatusCode::OK, "发起人撤回自己的 work 应放行");
        assert_eq!(v["type"], "success");
        let cancelled = count(
            &pool,
            "SELECT COUNT(*) AS c FROM x_task WHERE work='ret-w' AND task_status='cancelled'",
        )
        .await;
        assert_eq!(cancelled, 1, "撤回必须取消活动任务");
        let rec = count(
            &pool,
            "SELECT COUNT(*) AS c FROM x_record WHERE work_id='ret-w' AND record_type='retract'",
        )
        .await;
        assert_eq!(rec, 1, "撤回必须留痕");
        let record_creator: String = pool
            .get()
            .await
            .unwrap()
            .query_one(
                "SELECT creator FROM x_record WHERE work_id='ret-w' AND record_type='retract'",
                &[],
            )
            .await
            .unwrap()
            .get("creator");
        assert_eq!(
            record_creator, "u42-retract-owner",
            "R4-2 后留痕 creator 取会话权威，不再硬写 system"
        );
        let c = pool.get().await.unwrap();
        c.execute("DELETE FROM x_task WHERE work='ret-w'", &[])
            .await
            .unwrap();
        c.execute(
            "DELETE FROM x_record WHERE work_id='ret-w' AND record_type='retract'",
            &[],
        )
        .await
        .unwrap();
        c.execute("DELETE FROM x_work WHERE id='ret-w'", &[])
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn u2_wc_merge_keeps_flag_collapses_duplicates() {
        if !is_db_available().await {
            eprintln!(
                "skipping u2_wc_merge_keeps_flag_collapses_duplicates: DATABASE_URL not reachable"
            );
            return;
        }
        if !is_db_available().await {
            eprintln!(
                "skipping u2_wc_merge_keeps_flag_collapses_duplicates: DATABASE_URL not reachable"
            );
            return;
        }
        let pool = test_pool();
        ensure_schema(&pool).await;
        {
            let c = pool.get().await.unwrap();
            c.execute("DELETE FROM x_workcompleted WHERE work_id='mrg-w'", &[])
                .await
                .unwrap();
            c.execute("DELETE FROM x_work WHERE id='mrg-w'", &[])
                .await
                .unwrap();
            // 第十六批：合并是「按 work 物理删 x_workcompleted 其余重复项」的 destructive 写。
            // 完成记录行本身 creator 为空，归属从 x_work.creator hop 取得，故必须建出该 work。
            c.execute(
                "INSERT INTO x_work (id,title,process,work_status,creator) VALUES ('mrg-w','t','p','completed','p@P')",
                &[],
            )
            .await
            .unwrap();
            for id in ["mrg-keep", "mrg-drop"] {
                c.execute(
                    "INSERT INTO x_workcompleted (id, work_id) VALUES ($1,'mrg-w')",
                    &[&id],
                )
                .await
                .unwrap();
            }
        }
        let url = "/processplatform/service/processing/workcompleted/mrg-keep/merge";
        let (status, v) = send_raw_as(Method::GET, url, None, "p@P").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(v["type"], "success");
        assert_eq!(v["data"]["merged"], 1);
        let kept = count(
            &pool,
            "SELECT COUNT(*) AS c FROM x_workcompleted WHERE id='mrg-keep'",
        )
        .await;
        let dropped = count(
            &pool,
            "SELECT COUNT(*) AS c FROM x_workcompleted WHERE id='mrg-drop'",
        )
        .await;
        assert_eq!((kept, dropped), (1, 0), "合并后仅保留 flag 指定项");
        let c = pool.get().await.unwrap();
        c.execute("DELETE FROM x_workcompleted WHERE work_id='mrg-w'", &[])
            .await
            .unwrap();
        c.execute("DELETE FROM x_work WHERE id='mrg-w'", &[])
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn u2_taskcompleted_next_identity_updates_task() {
        if !is_db_available().await {
            eprintln!(
                "skipping u2_taskcompleted_next_identity_updates_task: DATABASE_URL not reachable"
            );
            return;
        }
        if !is_db_available().await {
            eprintln!(
                "skipping u2_taskcompleted_next_identity_updates_task: DATABASE_URL not reachable"
            );
            return;
        }
        let pool = test_pool();
        ensure_schema(&pool).await;
        {
            let c = pool.get().await.unwrap();
            c.execute("DELETE FROM x_task WHERE id='nti-t'", &[])
                .await
                .unwrap();
            c.execute("INSERT INTO x_task (id,title,work,person,task_status) VALUES ('nti-t','t','nti-w','p@P','active')", &[]).await.unwrap();
        }
        let url = "/processplatform/service/processing/taskcompleted/next/task/identity";
        // 第十二批起该面收「会话 + task 参与者（task.person / work.creator）」双门：
        // 上面 seed 的任务 person 是 `p@P`，故以 `p@P` 注入会话（原用例裸调 send，收 401）。
        let (st, v) = send_raw_as(
            Method::PUT,
            url,
            Some(json!({"id": "nti-t", "nextTaskIdentity": "manager@I"})),
            "p@P",
        )
        .await;
        assert_eq!(st, StatusCode::OK, "任务参与者改 next 身份必须 200: {v}");
        assert_eq!(v["type"], "success");
        let ident: Option<String> = {
            let c = pool.get().await.unwrap();
            c.query_one(
                "SELECT next_task_identity FROM x_task WHERE id='nti-t'",
                &[],
            )
            .await
            .unwrap()
            .get("next_task_identity")
        };
        assert_eq!(ident.as_deref(), Some("manager@I"));
        let c = pool.get().await.unwrap();
        c.execute("DELETE FROM x_task WHERE id='nti-t'", &[])
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn u2_work_create_via_process_path_bootstraps_instance() {
        if !is_db_available().await {
            eprintln!(
                "skipping u2_work_create_via_process_path_bootstraps_instance: DATABASE_URL not reachable"
            );
            return;
        }
        if !is_db_available().await {
            eprintln!(
                "skipping u2_work_create_via_process_path_bootstraps_instance: DATABASE_URL not reachable"
            );
            return;
        }
        let pool = test_pool();
        ensure_schema(&pool).await;
        {
            let c = pool.get().await.unwrap();
            c.execute(
                "DELETE FROM x_task WHERE work IN (SELECT id FROM x_work WHERE process='pd-boot')",
                &[],
            )
            .await
            .unwrap();
            c.execute("DELETE FROM x_work WHERE process='pd-boot'", &[])
                .await
                .unwrap();
            c.execute("DELETE FROM x_process_definition WHERE id='pd-boot'", &[])
                .await
                .unwrap();
            c.execute("INSERT INTO x_process_definition (id,name) VALUES ('pd-boot','pd-boot-name') ON CONFLICT (id) DO NOTHING", &[]).await.unwrap();
        }
        let url = "/processplatform/service/processing/work/process/pd-boot/name/boot/serial";
        // R4-2：发起人以会话为权威——请求体里的 creator / person 不再能决定 x_work.creator
        let (status, v) = send_raw_as(
            Method::POST,
            url,
            Some(json!({ "creator": "u42-victim" })),
            "u42-booter",
        )
        .await;
        assert_eq!(status, StatusCode::OK, "有效会话创建工作应放行");
        assert_eq!(v["type"], "success");
        let as_own = count(
            &pool,
            "SELECT COUNT(*) AS c FROM x_work WHERE process='pd-boot' AND creator='u42-booter'",
        )
        .await;
        assert_eq!(
            as_own, 1,
            "新建 work 的 creator 必须是会话本人，不得替他人建单"
        );
        assert!(
            v["data"]["taskId"].as_str().is_some(),
            "创建工作必须同步产生首个任务"
        );
        let _n = count(
            &pool,
            "SELECT COUNT(*) AS c FROM x_work WHERE process='pd-boot' AND title LIKE 'boot-%'",
        )
        .await;
        let c = pool.get().await.unwrap();
        c.execute(
            "DELETE FROM x_task WHERE work IN (SELECT id FROM x_work WHERE process='pd-boot')",
            &[],
        )
        .await
        .unwrap();
        c.execute("DELETE FROM x_work WHERE process='pd-boot'", &[])
            .await
            .unwrap();
        c.execute("DELETE FROM x_process_definition WHERE id='pd-boot'", &[])
            .await
            .unwrap();
    }

    // workcompleted_flag_rollback 事务化 (优化二轮 32): 回滚须原子地「work→pending」
    // +「删除完成记录」。本测试验证事务版产出的终态一致：work_status=pending 且
    // x_workcompleted 行已删（二写同事务提交后的可观测终态）。
    #[tokio::test]
    async fn u2_workcompleted_rollback_is_atomic_endstate() {
        if !is_db_available().await {
            return;
        }
        let pool = test_pool();
        ensure_schema(&pool).await;
        {
            let c = pool.get().await.unwrap();
            c.execute("DELETE FROM x_workcompleted WHERE id='r32-wc'", &[])
                .await
                .unwrap();
            c.execute("DELETE FROM x_work WHERE id='r32-work'", &[])
                .await
                .unwrap();
            c.execute(
                "INSERT INTO x_work (id, title, process, work_status, creator) VALUES ('r32-work','t','p','completed','p@P')",
                &[],
            )
            .await
            .unwrap();
            c.execute(
                "INSERT INTO x_workcompleted (id, work_id) VALUES ('r32-wc','r32-work')",
                &[],
            )
            .await
            .unwrap();
        }
        let url = "/processplatform/service/processing/workcompleted/rollback/r32-wc";
        // 第十六批：回滚会删完成记录并把 work 拉回 pending，按发起人放行。
        let (status, v) = send_raw_as(Method::GET, url, None, "p@P").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(v["type"], "success");
        // 终态：work 已恢复 pending
        let pending = count(
            &pool,
            "SELECT COUNT(*) AS c FROM x_work WHERE id='r32-work' AND work_status='pending'",
        )
        .await;
        assert_eq!(pending, 1, "work 必须回滚为 pending");
        // 终态：完成记录已删（同事务）
        let wc_left = count(
            &pool,
            "SELECT COUNT(*) AS c FROM x_workcompleted WHERE id='r32-wc'",
        )
        .await;
        assert_eq!(wc_left, 0, "完成记录必须随回滚删除");

        let c = pool.get().await.unwrap();
        c.execute("DELETE FROM x_work WHERE id='r32-work'", &[])
            .await
            .unwrap();
    }
}
