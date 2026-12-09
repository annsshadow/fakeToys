// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

#[allow(dead_code, non_snake_case)]
use axum::{
    extract::{Extension, Path},
    routing::get,
    routing::post,
    Json, Router,
};
use deadpool_postgres::Pool;
use serde::Deserialize;
use serde_json::Value;
use shared::{error::AppError, response::ActionResult};

pub const API_BASE: &str = "/correlation_service_processing";
pub mod routes;
pub mod u2;

#[derive(Debug, Deserialize)]
pub struct LinkRequest {
    pub source_type: Option<String>,
    pub source_id: Option<String>,
    pub target_type: Option<String>,
    pub target_id: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CorrelationRequest {
    pub person_id: Option<String>,
    pub target_id: Option<String>,
    pub r#type: Option<String>,
}

#[derive(utoipa::ToSchema, Debug, Deserialize)]
pub struct CorrelationUpdateRequest {
    pub target_id: Option<String>,
    pub r#type: Option<String>,
}

#[allow(non_snake_case)]
pub async fn link_service(
    pool: Extension<Pool>,
    axum::extract::Json(req): Json<LinkRequest>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let source_type = req.source_type.unwrap_or_default();
    let source_id = req.source_id.unwrap_or_default();
    let target_type = req.target_type.unwrap_or_default();
    let target_id = req.target_id.unwrap_or_default();

    let row = client
        .query_opt(
            r#"SELECT id FROM x_correlation WHERE "type" = $1 AND person_id = $2 AND target_id = $3 LIMIT 1"#,
            &[&source_type, &source_id, &target_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let linked = row.is_some();

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("linked".to_string(), Value::Bool(linked)),
            ("source_type".to_string(), Value::String(source_type)),
            ("source_id".to_string(), Value::String(source_id)),
            ("target_type".to_string(), Value::String(target_type)),
            ("target_id".to_string(), Value::String(target_id)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn get_link(
    pool: Extension<Pool>,
    axum::extract::Path((source_type, source_id)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            r#"SELECT id, target_id, "type" FROM x_correlation WHERE "type" = $1 AND person_id = $2 LIMIT 1"#,
            &[&source_type, &source_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                ("sourceType".to_string(), Value::String(source_type)),
                ("sourceId".to_string(), Value::String(source_id)),
                (
                    "targetType".to_string(),
                    Value::String(row.get::<_, Option<String>>("type").unwrap_or_default()),
                ),
                (
                    "targetId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("target_id")
                            .unwrap_or_default(),
                    ),
                ),
            ]),
        )))),
        None => Ok(Json(ActionResult::error("link not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn list_correlations(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(person_id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // R649a：列表端点此前无会话、按路径 person_id 盲读他人全部关联。
    // 对齐 get_correlation：无会话 401 先于读库；归属谓词本人/creator/admin，空归属仅 admin（fail-closed）。
    let Some(Extension(sess)) = session else {
        return Err(AppError::Unauthorized);
    };
    let client = shared::db::acquire(&pool).await?;
    let sql = format!(
        r#"SELECT id, person_id, target_id, "type", creator, create_time FROM x_correlation
             WHERE person_id = $1 AND {CORRELATION_READ_OWNER_PREDICATE} ORDER BY create_time DESC"#
    );
    let rows = client
        .query(&sql, &[&person_id, &sess.person_unique])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "personId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("person_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "targetId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("target_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "type".to_string(),
                    Value::String(row.get::<_, Option<String>>("type").unwrap_or_default()),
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

/// 读面归属谓词（批次 7）：关联记录以 `person_id`（主体人）为准，兼容
/// 早期 `creator` 落库；命中本人或管理员。归属列为空 → 仅管理员（fail-closed）。
/// `$2` = 会话 person_unique。
const CORRELATION_READ_OWNER_PREDICATE: &str = "(NULLIF(BTRIM(person_id), '') = $2 \
      OR NULLIF(BTRIM(creator), '') = $2 \
      OR EXISTS(SELECT 1 FROM auth_person p \
                  JOIN auth_person_role pr ON pr.person_id = p.id \
                  JOIN auth_role r ON r.id = pr.role_id \
                 WHERE (p.unique_id = $2 OR p.id = $2) \
                   AND r.name = 'admin' AND r.deleted_at IS NULL AND r.disable = false))";

#[allow(non_snake_case)]
pub async fn get_correlation(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 批次 7：关联详情按 person_id/creator 校归属（本人或管理员），
    // 无会话 401 先于读库；归属为空时仅管理员（fail-closed）。
    let Some(Extension(sess)) = session else {
        return Err(AppError::Unauthorized);
    };
    let client = shared::db::acquire(&pool).await?;
    let sql = format!(
        r#"SELECT id, person_id, target_id, "type", creator, create_time FROM x_correlation
             WHERE id = $1 AND {CORRELATION_READ_OWNER_PREDICATE}"#
    );
    let row = client
        .query_opt(&sql, &[&id, &sess.person_unique])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "personId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("person_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "targetId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("target_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "type".to_string(),
                    Value::String(row.get::<_, Option<String>>("type").unwrap_or_default()),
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
            ]));
            Ok(Json(ActionResult::success(result)))
        }
        None => {
            // 存在性读不参与授权：行存在但无权 → 403，行不存在保留原错误体。
            let exists: bool = client
                .query_one(
                    "SELECT EXISTS(SELECT 1 FROM x_correlation WHERE id = $1) AS row_exists",
                    &[&id],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
                .get("row_exists");
            if exists {
                Err(AppError::Forbidden)
            } else {
                Ok(Json(ActionResult::error("correlation not found")))
            }
        }
    }
}

#[allow(non_snake_case)]
pub async fn create_correlation(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Json(req): Json<CorrelationRequest>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    crate::require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;
    let id = uuid::Uuid::new_v4().to_string();
    let person_id = req.person_id.unwrap_or_default();
    let target_id = req.target_id.unwrap_or_default();
    let r#type = req.r#type.unwrap_or_default();
    let creator = "system";

    client
        .execute(
            r#"INSERT INTO x_correlation (id, person_id, target_id, "type", creator, create_time)
             VALUES ($1, $2, $3, $4, $5, NOW())"#,
            &[&id, &person_id, &target_id, &r#type, &creator],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let result = Value::Object(serde_json::Map::from_iter([
        ("id".to_string(), Value::String(id)),
        ("personId".to_string(), Value::String(person_id)),
        ("targetId".to_string(), Value::String(target_id)),
        ("type".to_string(), Value::String(r#type)),
    ]));

    Ok(Json(ActionResult::success(result)))
}

#[allow(non_snake_case)]
pub async fn save_correlation(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
    axum::extract::Json(req): Json<CorrelationUpdateRequest>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    crate::require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;
    let target_id = req.target_id.unwrap_or_default();
    let r#type = req.r#type.unwrap_or_default();

    let result = client
        .execute(
            r#"UPDATE x_correlation SET target_id = $1, "type" = $2 WHERE id = $3"#,
            &[&target_id, &r#type, &id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("correlation not found")));
    }

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("saved".to_string(), Value::Bool(result > 0)),
            ("targetId".to_string(), Value::String(target_id)),
            ("type".to_string(), Value::String(r#type)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn delete_correlation(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    crate::require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;
    let result = client
        .execute("DELETE FROM x_correlation WHERE id = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error(
            "correlation not found or already deleted",
        )));
    }

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("deleted".to_string(), Value::Bool(result > 0)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn unlink_service(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path((source_type, source_id, target_type, target_id)): axum::extract::Path<(
        String,
        String,
        String,
        String,
    )>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    crate::require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;
    let result = client
        .execute(
            r#"DELETE FROM x_correlation WHERE "type" = $1 AND person_id = $2 AND target_id = $3"#,
            &[&source_type, &source_id, &target_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error(
            "correlation not found or already deleted",
        )));
    }

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("unlinked".to_string(), Value::Bool(result > 0)),
            ("sourceType".to_string(), Value::String(source_type)),
            ("sourceId".to_string(), Value::String(source_id)),
            ("targetType".to_string(), Value::String(target_type)),
            ("targetId".to_string(), Value::String(target_id)),
        ]),
    ))))
}

/// 四轮审计 N-06：身份关联写（create/save/delete/unlink + u2 pp/cms 族）无属主
/// （creator 恒 system），任一登录用户可关联/解除任意 person 的外部身份（SSO/账号
/// 体系身份劫持面）。系统级数据统一 admin 门（无会话 401 由中间件兜底，非 admin 403）。
pub(crate) async fn require_admin(
    pool: &deadpool_postgres::Pool,
    session: &shared::session::Session,
) -> Result<(), shared::error::AppError> {
    if shared::middleware::is_admin(pool, &session.person_unique).await {
        Ok(())
    } else {
        Err(shared::error::AppError::Forbidden)
    }
}

pub fn correlation_service_processing_router() -> Router {
    Router::new()
        .route("/correlation/service/processing/list/{personId}", get(list_correlations))
        .route("/correlation/service/processing/{id}", get(get_correlation))
        .route("/correlation/service/processing/create", post(create_correlation))
        // 前端（packages/apis index.ts:374-379）以 PUT save、DELETE delete/unlink
        // 调用；o2server 同一能力另有 POST。同一 handler 注册两种方法，避免 405。
        .route(
            "/correlation/service/processing/save/{id}",
            post(save_correlation).put(save_correlation),
        )
        .route(
            "/correlation/service/processing/delete/{id}",
            post(delete_correlation).delete(delete_correlation),
        )
        .route("/correlation/service/processing/link/{sourceType}/{sourceId}", get(get_link))
        .route("/correlation/service/processing/link", post(link_service))
        .route(
            "/correlation/service/processing/unlink/{sourceType}/{sourceId}/{targetType}/{targetId}",
            post(unlink_service).delete(unlink_service),
        )
        // ── o2server CorrelationAction 契约（u2）────────────────────────────────
        // GET 为仓库既有扩展（单条查询），POST 对齐 o2server 创建语义
        .route(
            "/correlation/service/processing/correlation/type/processplatform/job/{job}",
            get(correlation_type_processplatform_job_job).post(u2::create_pp),
        )
        .route(
            "/correlation/service/processing/correlation/type/cms/document/{document}",
            get(correlation_type_cms_document_document).post(u2::create_cms),
        )
        .route(
            "/correlation/service/processing/correlation/update/type/processplatform/job/{job}",
            post(u2::update_pp),
        )
        .route(
            "/correlation/service/processing/correlation/update/type/cms/document/{document}",
            post(u2::update_cms),
        )
        .route(
            "/correlation/service/processing/correlation/delete/type/processplatform/job/{job}",
            post(u2::delete_pp),
        )
        .route(
            "/correlation/service/processing/correlation/delete/type/cms/document/{document}",
            post(u2::delete_cms),
        )
        .route(
            "/correlation/service/processing/correlation/readable/type/processplatform",
            post(u2::readable_pp),
        )
        .route(
            "/correlation/service/processing/correlation/readable/type/cms",
            post(u2::readable_cms),
        )
        .route(
            "/correlation/service/processing/correlation/list/type/processplatform/job/{job}",
            get(u2::list_pp),
        )
        .route(
            "/correlation/service/processing/correlation/list/type/processplatform/job/{job}/site/{site}",
            get(u2::list_pp_site),
        )
        .route(
            "/correlation/service/processing/correlation/list/type/cms/document/{document}",
            get(u2::list_cms),
        )
        .route(
            "/correlation/service/processing/correlation/list/type/cms/document/{document}/site/{site}",
            get(u2::list_cms_site),
        )
}

#[cfg(test)]
mod security_gate_tests;
#[cfg(test)]
mod security_gate_tests_idor_b7;
#[cfg(test)]
#[allow(clippy::module_inception)]
mod tests;
#[cfg(test)]
mod tests_generated;

pub fn router(pool: deadpool_postgres::Pool) -> axum::Router {
    correlation_service_processing_router().layer(axum::extract::Extension(pool))
}

/// GET correlation/type/cms/document/{document}（仓库既有扩展：按目标取单条关联）
#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn correlation_type_cms_document_document(
    pool: Extension<Pool>,
    Path(document): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            r#"SELECT id FROM x_correlation WHERE "type" = 'cms/document' AND target_id = $1 LIMIT 1"#,
            &[&document],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("document".to_string(), Value::String(document)),
            ]));
            Ok(Json(ActionResult::success(result)))
        }
        None => Ok(Json(ActionResult::error("correlation not found"))),
    }
}

/// GET correlation/type/processplatform/job/{job}（仓库既有扩展：按目标取单条关联）
#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn correlation_type_processplatform_job_job(
    pool: Extension<Pool>,
    Path(job): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            r#"SELECT id FROM x_correlation WHERE "type" = 'processplatform/job' AND target_id = $1 LIMIT 1"#,
            &[&job],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("job".to_string(), Value::String(job)),
            ]));
            Ok(Json(ActionResult::success(result)))
        }
        None => Ok(Json(ActionResult::error("correlation not found"))),
    }
}
