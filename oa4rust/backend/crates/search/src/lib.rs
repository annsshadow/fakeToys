// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use axum::{
    extract::{Extension, Path},
    routing::{delete, get, post, put},
    Json, Router,
};
use deadpool_postgres::Pool;
use serde::Serialize;
use serde_json::Value;
use shared::error::AppError;
use shared::response::ActionResult;

#[derive(Debug, Serialize, Clone)]
pub struct Document {
    pub id: String,
    pub title: Option<String>,
    pub content: Option<String>,
    pub rank: Option<f64>,
}

#[derive(Debug, Serialize, Clone)]
pub struct Subject {
    pub id: String,
    pub title: Option<String>,
    pub content: Option<String>,
    pub rank: Option<f64>,
}

#[derive(Debug, Serialize, Clone)]
pub struct Message {
    pub id: String,
    pub content: Option<String>,
    pub rank: Option<f64>,
}

pub async fn search_documents(
    pool: &Pool,
    query: &str,
    limit: i32,
) -> Result<Vec<Document>, AppError> {
    let client = shared::db::acquire(pool).await?;

    let rows = client
        .query(
            r#"
            SELECT
                id,
                title,
                content,
                ts_rank(
                    to_tsvector('simple', COALESCE(title, '') || ' ' || COALESCE(content, '')),
                    websearch_to_tsquery('simple', $1)
                ) AS rank
            FROM x_cms_document
            WHERE to_tsvector('simple', COALESCE(title, '') || ' ' || COALESCE(content, '')) @@ websearch_to_tsquery('simple', $1)
            ORDER BY rank DESC
            LIMIT $2
            "#,
            &[&query, &limit],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(rows
        .iter()
        .map(|row| Document {
            id: row.get("id"),
            title: row.get("title"),
            content: row.get("content"),
            rank: row.get("rank"),
        })
        .collect())
}

pub async fn search_subjects(
    pool: &Pool,
    query: &str,
    limit: i32,
) -> Result<Vec<Subject>, AppError> {
    let client = shared::db::acquire(pool).await?;

    let rows = client
        .query(
            r#"
            SELECT
                id,
                title,
                content,
                ts_rank(
                    to_tsvector('simple', COALESCE(title, '') || ' ' || COALESCE(content, '')),
                    websearch_to_tsquery('simple', $1)
                ) AS rank
            FROM bbs_subject_info
            WHERE to_tsvector('simple', COALESCE(title, '') || ' ' || COALESCE(content, '')) @@ websearch_to_tsquery('simple', $1)
            ORDER BY rank DESC
            LIMIT $2
            "#,
            &[&query, &limit],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(rows
        .iter()
        .map(|row| Subject {
            id: row.get("id"),
            title: row.get("title"),
            content: row.get("content"),
            rank: row.get("rank"),
        })
        .collect())
}

pub async fn search_messages(
    pool: &Pool,
    query: &str,
    limit: i32,
) -> Result<Vec<Message>, AppError> {
    let client = shared::db::acquire(pool).await?;

    let rows = client
        .query(
            r#"
            SELECT
                id,
                content,
                ts_rank(
                    to_tsvector('simple', COALESCE(content, '')),
                    websearch_to_tsquery('simple', $1)
                ) AS rank
            FROM x_message
            WHERE to_tsvector('simple', COALESCE(content, '')) @@ websearch_to_tsquery('simple', $1)
            ORDER BY rank DESC
            LIMIT $2
            "#,
            &[&query, &limit],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(rows
        .iter()
        .map(|row| Message {
            id: row.get("id"),
            content: row.get("content"),
            rank: row.get("rank"),
        })
        .collect())
}

#[cfg(test)]
#[allow(clippy::module_inception)]
mod tests {
    use crate::{search_documents, search_messages, search_subjects, Document, Message, Subject};
    use deadpool_postgres::{Manager, Pool};

    fn build_test_pool() -> Pool {
        let mgr = Manager::new(
            deadpool_postgres::tokio_postgres::Config::new(),
            deadpool_postgres::tokio_postgres::NoTls,
        );
        Pool::builder(mgr).max_size(1).build().unwrap()
    }

    #[tokio::test]
    async fn test_search_documents_returns_error_without_db() {
        let pool = build_test_pool();
        let result = search_documents(&pool, "测试", 10).await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_search_documents_smart_falls_back_to_empty_without_db() {
        let pool = build_test_pool();
        let result = crate::search_documents_smart(&pool, "测试", 10).await;
        assert!(result.is_empty());
    }

    #[tokio::test]
    async fn test_search_subjects_returns_error_without_db() {
        let pool = build_test_pool();
        let result = search_subjects(&pool, "测试", 10).await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_search_messages_returns_error_without_db() {
        let pool = build_test_pool();
        let result = search_messages(&pool, "测试", 10).await;
        assert!(result.is_err());
    }

    #[test]
    fn test_document_struct_serialization() {
        let doc = Document {
            id: "doc-1".to_string(),
            title: Some("测试标题".to_string()),
            content: Some("测试内容".to_string()),
            rank: Some(0.5),
        };
        let json = serde_json::to_value(&doc).unwrap();
        assert_eq!(json["id"], "doc-1");
        assert_eq!(json["title"], "测试标题");
        assert_eq!(json["rank"], 0.5);
    }

    #[test]
    fn test_subject_struct_serialization() {
        let subject = Subject {
            id: "subj-1".to_string(),
            title: Some("主题标题".to_string()),
            content: Some("主题内容".to_string()),
            rank: Some(0.8),
        };
        let json = serde_json::to_value(&subject).unwrap();
        assert_eq!(json["id"], "subj-1");
        assert_eq!(json["title"], "主题标题");
    }

    #[test]
    fn test_message_struct_serialization() {
        let msg = Message {
            id: "msg-1".to_string(),
            content: Some("消息内容".to_string()),
            rank: Some(0.3),
        };
        let json = serde_json::to_value(&msg).unwrap();
        assert_eq!(json["id"], "msg-1");
        assert_eq!(json["content"], "消息内容");
    }

    /// 第 36 批回归臂：ftsearch 写面（create/save/delete）收 admin 门（A3-N9）。
    /// 离线：无会话 → 401（先于读库）；非 admin（mock pool fail-closed）→ 403。
    #[tokio::test]
    async fn test_ftsearch_writes_require_admin() {
        use axum::extract::Extension;
        use shared::error::AppError;
        let dead = build_test_pool();
        let path = || axum::extract::Path("x".to_string());
        let body = || axum::Json(serde_json::json!({}));

        // 无会话：三把全 401（门先于 crud 的 pool.get()）
        assert!(matches!(
            crate::ftsearch_create(Extension(dead.clone()), None, body()).await,
            Err(AppError::Unauthorized)
        ));
        assert!(matches!(
            crate::ftsearch_save(Extension(dead.clone()), None, path(), body()).await,
            Err(AppError::Unauthorized)
        ));
        assert!(matches!(
            crate::ftsearch_delete(Extension(dead.clone()), None, path()).await,
            Err(AppError::Unauthorized)
        ));

        // 非 admin（mock pool 下 is_admin fail-closed）：三把全 403
        let s = || {
            Some(Extension(shared::testing::test_session(
                "u-ftsearch-nobody",
            )))
        };
        assert!(matches!(
            crate::ftsearch_create(Extension(dead.clone()), s(), body()).await,
            Err(AppError::Forbidden)
        ));
        assert!(matches!(
            crate::ftsearch_save(Extension(dead.clone()), s(), path(), body()).await,
            Err(AppError::Forbidden)
        ));
        assert!(matches!(
            crate::ftsearch_delete(Extension(dead.clone()), s(), path()).await,
            Err(AppError::Forbidden)
        ));
    }

    // 公告域真实数据库安全门禁回归。
    //
    // ann_create / ann_delete 是 H5 首页公告区唯一的写入面（此前全仓无写入端）：
    // 匿名 401、非 admin 403、admin 才真正落库；删除必须软删且 ann_list 不再返回。
    // 与 ftsearch 家族同口径（A3-N9：搜索文档索引为系统数据）。

    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use axum::Extension;
    use serde_json::{json, Value};
    use tower::util::ServiceExt;

    fn admin_session() -> shared::session::Session {
        shared::testing::test_session("t145-admin-uid")
    }

    fn plain_session() -> shared::session::Session {
        shared::testing::test_session("t145-plain-uid")
    }

    async fn send(
        app: axum::Router,
        method: &str,
        uri: &str,
        body: Option<Value>,
    ) -> (StatusCode, Value) {
        let mut builder = Request::builder().method(method).uri(uri);
        if body.is_some() {
            builder = builder.header("content-type", "application/json");
        }
        let request = builder
            .body(
                body
                    .map(|b| Body::from(serde_json::to_vec(&b).unwrap()))
                    .unwrap_or_else(Body::empty),
            )
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), 64 * 1024)
            .await
            .unwrap();
        (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
    }

    async fn cleanup(client: &deadpool_postgres::Client) {
        for sql in [
            "DELETE FROM x_ai_ann WHERE title LIKE 't145-%'",
            "DELETE FROM auth_person_role WHERE person_id IN ('t145-admin-pid', 't145-plain-pid')",
            "DELETE FROM auth_person WHERE id IN ('t145-admin-pid', 't145-plain-pid')",
            "DELETE FROM auth_role WHERE id = 't145-admin-role'",
        ] {
            let _ = client.execute(sql, &[]).await;
        }
    }

    #[tokio::test]
    async fn ann_create_delete_requires_admin() {
        if !shared::testing::is_db_available().await {
            eprintln!("skip ann_create_delete_requires_admin: DATABASE_URL 不可达");
            return;
        }
        let pool = shared::testing::test_pool();
        let client = pool.get().await.expect("test db");
        cleanup(&client).await;
        shared::testing::upsert_fixture_person(&client, "t145-admin-pid", "t145-admin-uid", "t145 管理员").await;
        shared::testing::upsert_fixture_person(&client, "t145-plain-pid", "t145-plain-uid", "t145 普通用户").await;
        client
            .execute(
                "INSERT INTO auth_role (id, name) VALUES ('t145-admin-role', 'admin') ON CONFLICT (id) DO NOTHING",
                &[],
            )
            .await
            .expect("admin role fixture");
        client
            .execute(
                "INSERT INTO auth_person_role (person_id, role_id, unit_id) VALUES ('t145-admin-pid', 't145-admin-role', '') ON CONFLICT DO NOTHING",
                &[],
            )
            .await
            .expect("admin link fixture");

        let create_uri = "/ai/assemble/control/ann/create";
        let body = json!({ "title": "t145-公告-门禁", "content": "t145 公告正文" });

        // 匿名：无会话 → 401
        let (status, _) = send(crate::router(pool.clone()), "POST", create_uri, Some(body.clone())).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "匿名发布公告必须 401");

        // 非 admin → 403
        let plain = crate::router(pool.clone()).layer(Extension(plain_session()));
        let (status, _) = send(plain, "POST", create_uri, Some(body.clone())).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "非管理员发布公告必须 403");

        // admin → 200 且行落库（creator 取会话人）
        let admin = crate::router(pool.clone()).layer(Extension(admin_session()));
        let (status, payload) = send(admin.clone(), "POST", create_uri, Some(body.clone())).await;
        assert_eq!(status, StatusCode::OK, "管理员发布公告应成功: {payload}");
        let id = payload["data"]["id"].as_str().expect("create 必须返回新行 id").to_string();
        let row = client
            .query_opt(
                "SELECT creator, title FROM x_ai_ann WHERE id = $1 AND deleted_at IS NULL",
                &[&id],
            )
            .await
            .expect("select ann")
            .expect("公告必须落库");
        assert_eq!(row.get::<_, String>("creator"), "t145-admin-uid");
        assert_eq!(row.get::<_, String>("title"), "t145-公告-门禁");

        // 非 admin 删除 → 403；admin 删除 → 200 软删，ann_list 不再返回
        let plain = crate::router(pool.clone()).layer(Extension(plain_session()));
        let delete_uri = format!("/ai/assemble/control/ann/delete/{id}");
        let (status, _) = send(plain, "POST", &delete_uri, None).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "非管理员删除公告必须 403");
        let (status, payload) = send(admin.clone(), "POST", &delete_uri, None).await;
        assert_eq!(status, StatusCode::OK, "管理员删除公告应成功: {payload}");
        assert_eq!(payload["data"]["deleted"], json!(true));
        let still_live: bool = client
            .query_one("SELECT deleted_at IS NOT NULL AS del FROM x_ai_ann WHERE id = $1", &[&id])
            .await
            .unwrap()
            .get("del");
        assert!(still_live, "删除必须是软删（deleted_at 非空）");
        let (status, list) = send(admin, "GET", "/ai/assemble/control/ann/list", None).await;
        assert_eq!(status, StatusCode::OK);
        let ids: Vec<String> = list["data"]
            .as_array()
            .map(|rows| rows.iter().filter_map(|r| r["id"].as_str().map(str::to_string)).collect())
            .unwrap_or_default();
        assert!(!ids.contains(&id), "ann_list 不得返回已删公告");
        cleanup(&client).await;
    }
}

/// PostgreSQL full-text document search that preserves the endpoint's
/// historical empty-list fallback when the database query is unavailable.
pub async fn search_documents_smart(pool: &Pool, query: &str, limit: i32) -> Vec<Document> {
    search_documents(pool, query, limit)
        .await
        .unwrap_or_default()
}

// ── ftsearch/list（桌面 FtSearchApp「全文搜索引擎」配置串引用，查 x_ftsearch_document 096）──
#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn ftsearch_list(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, title, source, score::text AS score, creator, create_time::text AS create_time \
             FROM x_ftsearch_document WHERE deleted_at IS NULL ORDER BY create_time DESC LIMIT 200",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "title".to_string(),
                    Value::String(row.get::<_, Option<String>>("title").unwrap_or_default()),
                ),
                (
                    "source".to_string(),
                    Value::String(row.get::<_, Option<String>>("source").unwrap_or_default()),
                ),
                (
                    "score".to_string(),
                    Value::String(row.get::<_, Option<String>>("score").unwrap_or_default()),
                ),
                (
                    "creator".to_string(),
                    Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default()),
                ),
                (
                    "createTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]))
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// H5 首页公告列表：x_ai_ann（096），供 /ai/assemble/control/ann/list。
/// 与 ftsearch_list 同口径：软删过滤 + 时间倒序 + ActionResult 信封。
/// 表当前为空 → 返回空数组 → 前端展示专业空态（而非 404 飘红）。
#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn ann_list(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, title, content, category, status, creator,              create_time::text AS create_time, update_time::text AS update_time              FROM x_ai_ann WHERE deleted_at IS NULL AND status = 'active'              ORDER BY create_time DESC LIMIT 200",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            let mut m = serde_json::Map::new();
            for col in [
                "id",
                "title",
                "content",
                "category",
                "status",
                "creator",
                "create_time",
                "update_time",
            ] {
                let v = row.get::<_, Option<String>>(col).unwrap_or_default();
                m.insert(col.to_string(), Value::String(v));
            }
            Value::Object(m)
        })
        .collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// 公告写端点（x_ai_ann，096）：管理员发布公告。
/// H5 首页公告区读 ann_list；本端点补上唯一的写入面（此前全仓无 INSERT INTO x_ai_ann）。
/// 会话门 + admin 门与 ftsearch 家族同口径（无会话 401 / 非 admin 403）。
#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn ann_create(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    body: Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let Some(Extension(sess)) = session else {
        return Err(AppError::Unauthorized);
    };
    if !shared::middleware::is_admin(&pool, &sess.person_unique).await {
        return Err(AppError::Forbidden);
    }
    let title = body.0.get("title").and_then(|v| v.as_str()).unwrap_or("").trim();
    if title.is_empty() {
        return Err(AppError::BadRequest("公告标题不能为空".to_string()));
    }
    let content = body.0.get("content").and_then(|v| v.as_str()).unwrap_or("").trim();
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_one(
            "INSERT INTO x_ai_ann (id, title, content, category, status, creator, create_time, update_time)              VALUES (gen_random_uuid()::text, $1, $2, '', 'active', $3, NOW(), NOW()) RETURNING id",
            &[&title, &content, &sess.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let id: String = row.get("id");
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("id".to_string(), Value::String(id))]),
    ))))
}

/// 公告删除端点：软删（x_ai_ann.deleted_at，096 有该列），ann_list 立即不再返回。
#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn ann_delete(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let Some(Extension(sess)) = session else {
        return Err(AppError::Unauthorized);
    };
    if !shared::middleware::is_admin(&pool, &sess.person_unique).await {
        return Err(AppError::Forbidden);
    }
    let client = shared::db::acquire(&pool).await?;
    let n = client
        .execute(
            "UPDATE x_ai_ann SET deleted_at = NOW(), update_time = NOW() WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("deleted".to_string(), Value::Bool(n > 0)),
        ]),
    ))))
}

// ── ftsearch 家族 CRUD（x_ftsearch_document 096，通用参数化写；score 为 DOUBLE 不映射）──
fn ftsearch_spec() -> shared::crud::CrudSpec {
    shared::crud::CrudSpec {
        table: "x_ftsearch_document",
        columns: &[("title", "title"), ("body", "body"), ("source", "source")],
        soft_delete: true,
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn ftsearch_create(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    body: Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // A3-N9：搜索文档索引为系统数据，写入收 admin 门（无会话 401 / 非 admin 403）。
    let Some(Extension(sess)) = session else {
        return Err(AppError::Unauthorized);
    };
    if !shared::middleware::is_admin(&pool, &sess.person_unique).await {
        return Err(AppError::Forbidden);
    }
    let id = shared::crud_create(&pool, &ftsearch_spec(), &body.0).await?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("created".to_string(), Value::Bool(true)),
        ]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn ftsearch_save(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
    body: Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // A3-N9：搜索文档索引为系统数据，写入收 admin 门。
    let Some(Extension(sess)) = session else {
        return Err(AppError::Unauthorized);
    };
    if !shared::middleware::is_admin(&pool, &sess.person_unique).await {
        return Err(AppError::Forbidden);
    }
    let saved = shared::crud_save(&pool, &ftsearch_spec(), &id, &body.0).await?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("saved".to_string(), Value::Bool(saved)),
        ]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn ftsearch_delete(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // A3-N9：搜索文档索引为系统数据，写入收 admin 门。
    let Some(Extension(sess)) = session else {
        return Err(AppError::Unauthorized);
    };
    if !shared::middleware::is_admin(&pool, &sess.person_unique).await {
        return Err(AppError::Forbidden);
    }
    let deleted = shared::crud_delete(&pool, &ftsearch_spec(), &id).await?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("deleted".to_string(), Value::Bool(deleted)),
        ]),
    ))))
}

/// 全文检索 HTTP 路由（供 create_app 挂载；此前 search crate 无 HTTP 面）。
pub fn router(pool: Pool) -> Router {
    Router::new()
        .route("/ftsearch/list", get(ftsearch_list))
        .route("/ai/assemble/control/ann/list", get(ann_list))
        .route("/ai/assemble/control/ann/create", post(ann_create))
        .route("/ai/assemble/control/ann/delete/{id}", post(ann_delete))
        // ── ftsearch 家族 CRUD ──
        .route("/ftsearch/create", post(ftsearch_create))
        .route("/ftsearch/save/{id}", put(ftsearch_save))
        .route("/ftsearch/save/{id}", post(ftsearch_save))
        .route("/ftsearch/delete/{id}", delete(ftsearch_delete))
        .route("/ftsearch/delete/{id}", post(ftsearch_delete))
        .layer(Extension(pool))
}

#[cfg(test)]
mod tests_generated;
