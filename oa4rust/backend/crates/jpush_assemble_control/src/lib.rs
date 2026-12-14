// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use async_trait::async_trait;
#[allow(dead_code)]
use axum::{
    Json, Router,
    extract::{Extension, Path},
};
use base64::Engine;
use chrono::Utc;
use deadpool_postgres::Pool;
use reqwest::Client;
use serde_json::Value;
use shared::{error::AppError, response::ActionResult};
use std::sync::{Arc, Mutex};
use thiserror::Error;
use uuid::Uuid;

pub const API_BASE: &str = "/jpush_assemble_control";
pub mod routes;

/// 写面会话存在档：无会话先 401，在任何 `pool.get()` 之前（离线可证）。
fn require_session(
    session: Option<Extension<shared::session::Session>>,
) -> Result<shared::session::Session, AppError> {
    session.map(|Extension(s)| s).ok_or(AppError::Unauthorized)
}

/// 读面归属谓词（批次 7）：推送配置归属列 `creator` 命中本人，或管理员；
/// `target = 'all'` 是面向全体用户的广播，保留全员可读（共享语义）。
/// 归属列为空且非广播时只有管理员可读（fail-closed）。`$2` = 会话 person_unique。
const JPUSH_READ_OWNER_PREDICATE: &str = "(NULLIF(BTRIM(creator), '') = $2 \
      OR target = 'all' \
      OR EXISTS(SELECT 1 FROM auth_person p \
                  JOIN auth_person_role pr ON pr.person_id = p.id \
                  JOIN auth_role r ON r.id = pr.role_id \
                 WHERE (p.unique_id = $2 OR p.id = $2) \
                   AND r.name = 'admin' AND r.deleted_at IS NULL AND r.disable = false))";

#[cfg(test)]
mod security_gate_tests;
#[cfg(test)]
mod security_gate_tests_idor_b7;
#[cfg(test)]
#[allow(clippy::module_inception)]
mod tests;
#[cfg(test)]
mod tests_generated;

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn get_control_config(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT COUNT(*) as cnt FROM x_jpush WHERE deleted_at IS NULL",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let count: i64 = row.map(|r| r.get("cnt")).unwrap_or(0);
    let enabled = count > 0;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("enabled".to_string(), Value::Bool(enabled)),
            (
                "defaultAppKey".to_string(),
                Value::String("default".to_string()),
            ),
            (
                "maxPushCount".to_string(),
                Value::Number(serde_json::Number::from(10000i64)),
            ),
        ]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn list_control_apps(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT target as id, COUNT(*) as cnt FROM x_jpush WHERE deleted_at IS NULL GROUP BY target ORDER BY target ASC",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "enabled".to_string(),
                    Value::Bool(row.get::<_, i64>("cnt") > 0),
                ),
            ]))
        })
        .collect();

    let total_data = data.len();
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        total_data as i64,
        0,
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn update_control_config(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 极光推送广播写（往 x_jpush 建 target='all' 的推送，creator 硬编码 system）属管理面：
    // 无会话 401、非 admin 403。
    match session.as_deref() {
        None => return Err(AppError::Unauthorized),
        Some(s) if !shared::middleware::is_admin(&pool, &s.person_unique).await => {
            return Err(AppError::Forbidden);
        }
        Some(_) => {}
    }
    let client = shared::db::acquire(&pool).await?;
    let config = body.0;
    tracing::info!("Updating jpush assemble control config: {:?}", config);

    let id = uuid::Uuid::new_v4().to_string();
    let title = config
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("default")
        .to_string();

    let result = client
        .execute(
            "INSERT INTO x_jpush (id, title, content, target, creator, create_time) VALUES ($1, $2, $3, $4, $5, NOW())",
            &[&id, &title, &"", &"all", &"system"],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("updated".to_string(), Value::Bool(result > 0)),
            ("config".to_string(), config),
        ]),
    ))))
}

pub fn jpush_assemble_control_router(pool: Pool) -> Router {
    routes::router(pool)
}

pub fn router(pool: deadpool_postgres::Pool) -> axum::Router {
    crate::jpush_assemble_control_router(pool)
}

#[derive(Debug, serde::Deserialize)]
pub struct JpushRequest {
    pub title: Option<String>,
    pub content: Option<String>,
    pub target: Option<String>,
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn list_jpushs(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, title, content, target, creator, create_time FROM x_jpush WHERE deleted_at IS NULL ORDER BY create_time DESC LIMIT 100",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "title".to_string(),
                    Value::String(row.get::<_, Option<String>>("title").unwrap_or_default()),
                ),
                (
                    "content".to_string(),
                    Value::String(row.get::<_, Option<String>>("content").unwrap_or_default()),
                ),
                (
                    "target".to_string(),
                    Value::String(row.get::<_, Option<String>>("target").unwrap_or_default()),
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

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn get_jpush(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 批次 7：推送配置详情按 `creator` 校归属（本人/管理员/广播），
    // 无会话 401 先于任何读库；归属为空且非广播时仅管理员（fail-closed）。
    let sess = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let sql = format!(
        "SELECT id, title, content, target, creator, create_time FROM x_jpush \
         WHERE id = $1 AND deleted_at IS NULL AND {JPUSH_READ_OWNER_PREDICATE}"
    );
    let row = client
        .query_opt(&sql, &[&id, &sess.person_unique])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "title".to_string(),
                    Value::String(row.get::<_, Option<String>>("title").unwrap_or_default()),
                ),
                (
                    "content".to_string(),
                    Value::String(row.get::<_, Option<String>>("content").unwrap_or_default()),
                ),
                (
                    "target".to_string(),
                    Value::String(row.get::<_, Option<String>>("target").unwrap_or_default()),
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
                    "SELECT EXISTS(SELECT 1 FROM x_jpush WHERE id = $1 AND deleted_at IS NULL) AS row_exists",
                    &[&id],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
                .get("row_exists");
            if exists {
                Err(AppError::Forbidden)
            } else {
                Ok(Json(ActionResult::error("jpush not found")))
            }
        }
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn create_jpush(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Json(req): Json<JpushRequest>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 广播推送创建属管理面：无会话 401、非 admin 403。
    match session {
        None => return Err(AppError::Unauthorized),
        Some(Extension(s)) if !shared::middleware::is_admin(&pool, &s.person_unique).await => {
            return Err(AppError::Forbidden);
        }
        Some(_) => {}
    }
    let client = shared::db::acquire(&pool).await?;
    let id = uuid::Uuid::new_v4().to_string();
    let title = req.title.unwrap_or_default();
    let content = req.content.unwrap_or_default();
    let target = req.target.unwrap_or_default();
    let creator = "system";

    client
        .execute(
            "INSERT INTO x_jpush (id, title, content, target, creator, create_time) VALUES ($1, $2, $3, $4, $5, NOW())",
            &[&id, &title, &content, &target, &creator],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let result = Value::Object(serde_json::Map::from_iter([
        ("id".to_string(), Value::String(id)),
        ("title".to_string(), Value::String(title)),
        ("content".to_string(), Value::String(content)),
        ("target".to_string(), Value::String(target)),
    ]));

    Ok(Json(ActionResult::success(result)))
}

/// 第五十四批：x_jpush 归属门——行存在按 `creator` 本人或 admin；行不存在返回 false
/// （交由调用方保留原 not-found 语义）。无会话 401 先于任何读库。
async fn jpush_owner_gate(
    pool: &Pool,
    session: Option<Extension<shared::session::Session>>,
    id: &str,
) -> Result<bool, AppError> {
    let Some(Extension(sess)) = session else {
        return Err(AppError::Unauthorized);
    };
    let client = shared::db::acquire(pool).await?;
    let row = client
        .query_opt(
            "SELECT creator FROM x_jpush WHERE id = $1 AND deleted_at IS NULL LIMIT 1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(row) = row else {
        return Ok(false);
    };
    let creator: String = row.get::<_, Option<String>>("creator").unwrap_or_default();
    if creator.trim().is_empty() {
        if shared::middleware::is_admin(pool, &sess.person_unique).await {
            return Ok(true);
        }
        return Err(AppError::Forbidden);
    }
    shared::middleware::require_owner(pool, &sess, &creator).await?;
    Ok(true)
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn save_jpush(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
    axum::extract::Json(req): Json<JpushRequest>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 第五十四批：改推送配置按 x_jpush.creator 校归属（无会话 401）。
    if !jpush_owner_gate(&pool.0, session, &id).await? {
        return Ok(Json(ActionResult::error("jpush not found")));
    }
    let client = shared::db::acquire(&pool).await?;
    let title = req.title.unwrap_or_default();
    let content = req.content.unwrap_or_default();
    let target = req.target.unwrap_or_default();

    let result = client
        .execute(
            "UPDATE x_jpush SET title = $1, content = $2, target = $3 WHERE id = $4 AND deleted_at IS NULL",
            &[&title, &content, &target, &id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("jpush not found")));
    }

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("saved".to_string(), Value::Bool(result > 0)),
            ("title".to_string(), Value::String(title)),
            ("content".to_string(), Value::String(content)),
            ("target".to_string(), Value::String(target)),
        ]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn delete_jpush(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 第五十四批：软删推送配置按 x_jpush.creator 校归属（无会话 401）。
    if !jpush_owner_gate(&pool.0, session, &id).await? {
        return Ok(Json(ActionResult::error(
            "jpush not found or already deleted",
        )));
    }
    let client = shared::db::acquire(&pool).await?;
    let result = client
        .execute(
            "UPDATE x_jpush SET deleted_at = NOW() WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error(
            "jpush not found or already deleted",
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
pub async fn device_admin_unbind_all_person(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Json(req): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 按 personId 批量解绑属管理面（名字即 admin）：无会话 401、非 admin 403。
    match session {
        None => return Err(AppError::Unauthorized),
        Some(Extension(s)) if !shared::middleware::is_admin(&pool, &s.person_unique).await => {
            return Err(AppError::Forbidden);
        }
        Some(_) => {}
    }
    let client = shared::db::acquire(&pool).await?;
    let person_id = req
        .get("personId")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    if person_id.is_empty() {
        return Ok(Json(ActionResult::error("personId is required")));
    }

    let result = client
        .execute(
            "DELETE FROM x_jpush WHERE creator = $1 AND deleted_at IS NULL",
            &[&person_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("personId".to_string(), Value::String(person_id)),
            ("unbound".to_string(), Value::Bool(result > 0)),
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(result as i64)),
            ),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn device_bind(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Json(req): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 第五十四批：绑定设备要求有效会话（无会话 401）；creator 仍取 body.personId（冒名残留记 §五）。
    require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let device_name = req
        .get("deviceName")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let device_type = req
        .get("deviceType")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let push_type = req
        .get("pushType")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let creator = req
        .get("personId")
        .and_then(|v| v.as_str())
        .unwrap_or("system")
        .to_string();

    let id = uuid::Uuid::new_v4().to_string();

    let _result = client
        .execute(
            "INSERT INTO x_jpush (id, title, content, target, creator, create_time) VALUES ($1, $2, $3, $4, $5, NOW())",
            &[&id, &device_name, &device_type, &push_type, &creator],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::new(),
    ))))
}

#[allow(non_snake_case)]
pub async fn device_check_deviceName_deviceType_pushType(
    pool: Extension<Pool>,
    Path((device_name, device_type, push_type)): Path<(String, String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, title, content, target, creator, create_time FROM x_jpush WHERE title = $1 AND content = $2 AND target = $3 AND deleted_at IS NULL LIMIT 1",
            &[&device_name, &device_type, &push_type],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let exists = row.is_some();
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("value".to_string(), Value::Bool(exists))]),
    ))))
}

#[allow(non_snake_case)]
pub async fn device_config_push_type(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_one(
            "SELECT COUNT(*) as cnt, MAX(target) as target FROM x_jpush WHERE deleted_at IS NULL",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let count: i64 = row.get("cnt");
    let push_type: String = row.get::<_, Option<String>>("target").unwrap_or_default();
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("pushType".to_string(), Value::String(push_type)),
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(count)),
            ),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn device_list_pushType(
    pool: Extension<Pool>,
    Path(push_type): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, title, content, target, creator, create_time FROM x_jpush WHERE target = $1 AND deleted_at IS NULL ORDER BY create_time DESC",
            &[&push_type],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "title".to_string(),
                    Value::String(row.get::<_, Option<String>>("title").unwrap_or_default()),
                ),
                (
                    "content".to_string(),
                    Value::String(row.get::<_, Option<String>>("content").unwrap_or_default()),
                ),
                (
                    "target".to_string(),
                    Value::String(row.get::<_, Option<String>>("target").unwrap_or_default()),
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

#[allow(non_snake_case)]
pub async fn device_unbind_new_deviceName_deviceType_pushType(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path((device_name, device_type, push_type)): Path<(String, String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 归属门：解绑前先取该设备绑定的属主（creator），仅属主或 admin 可解绑，
    // 否则任意登录用户可按设备名解绑他人设备。
    let Some(Extension(sess)) = session else {
        return Err(AppError::Unauthorized);
    };
    let client = shared::db::acquire(&pool).await?;
    let owner: Option<String> = client
        .query_opt(
            "SELECT creator FROM x_jpush WHERE title = $1 AND content = $2 AND target = $3 AND deleted_at IS NULL",
            &[&device_name, &device_type, &push_type],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .map(|r| r.get::<_, Option<String>>("creator").unwrap_or_default());
    let owner = match owner {
        Some(o) if !o.is_empty() => o,
        _ => {
            return Ok(Json(ActionResult::error(
                "device not found or already unbound",
            )));
        }
    };
    shared::middleware::require_owner(&pool, &sess, &owner).await?;
    let result = client
        .execute(
            "UPDATE x_jpush SET deleted_at = NOW() WHERE title = $1 AND content = $2 AND target = $3 AND deleted_at IS NULL",
            &[&device_name, &device_type, &push_type],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error(
            "device not found or already unbound",
        )));
    }

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("deviceName".to_string(), Value::String(device_name)),
            ("deviceType".to_string(), Value::String(device_type)),
            ("pushType".to_string(), Value::String(push_type)),
            ("unbound".to_string(), Value::Bool(result > 0)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn device_unbind_deviceName_deviceType(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path((device_name, device_type)): Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // R644: 归属门——解绑前先取该设备绑定的属主（creator），仅属主或 admin 可解绑，
    // 否则任意登录用户可按设备名软删他人设备。对齐三参数兄弟端点。
    let Some(Extension(sess)) = session else {
        return Err(AppError::Unauthorized);
    };
    let client = shared::db::acquire(&pool).await?;
    let owner: Option<String> = client
        .query_opt(
            "SELECT creator FROM x_jpush WHERE title = $1 AND content = $2 AND deleted_at IS NULL",
            &[&device_name, &device_type],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .map(|r| r.get::<_, Option<String>>("creator").unwrap_or_default());
    let owner = match owner {
        Some(o) if !o.is_empty() => o,
        _ => {
            return Ok(Json(ActionResult::error(
                "device not found or already unbound",
            )));
        }
    };
    shared::middleware::require_owner(&pool, &sess, &owner).await?;
    let result = client
        .execute(
            "UPDATE x_jpush SET deleted_at = NOW() WHERE title = $1 AND content = $2 AND deleted_at IS NULL",
            &[&device_name, &device_type],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error(
            "device not found or already unbound",
        )));
    }

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("deviceName".to_string(), Value::String(device_name)),
            ("deviceType".to_string(), Value::String(device_type)),
            ("unbound".to_string(), Value::Bool(result > 0)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn message_test_send(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, title, content, target, creator FROM x_jpush WHERE deleted_at IS NULL ORDER BY create_time DESC LIMIT 10",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let messages: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "title".to_string(),
                    Value::String(row.get::<_, Option<String>>("title").unwrap_or_default()),
                ),
                (
                    "content".to_string(),
                    Value::String(row.get::<_, Option<String>>("content").unwrap_or_default()),
                ),
                (
                    "target".to_string(),
                    Value::String(row.get::<_, Option<String>>("target").unwrap_or_default()),
                ),
            ]))
        })
        .collect();

    let gateway: Arc<dyn PushGateway> = Arc::new(MockPushGateway::new());
    let mut push_sent = false;

    for msg in &messages {
        let title = msg.get("title").and_then(|v| v.as_str()).unwrap_or("test");
        let content = msg.get("content").and_then(|v| v.as_str()).unwrap_or("");
        let target = msg.get("target").and_then(|v| v.as_str()).unwrap_or("all");

        match gateway.send_push(title, content, target).await {
            Ok(_) => push_sent = true,
            Err(_) => continue,
        }
    }

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("pushed".to_string(), Value::Bool(push_sent)),
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(messages.len() as i64)),
            ),
            ("messages".to_string(), Value::Array(messages)),
        ]),
    ))))
}

// ──────────────────────────────────────────────────────────────────────────────
// Push Gateway Abstraction
// ──────────────────────────────────────────────────────────────────────────────

#[async_trait]
pub trait PushGateway: Send + Sync {
    async fn send_push(
        &self,
        title: &str,
        content: &str,
        target: &str,
    ) -> Result<PushResult, PushError>;
}

#[derive(Debug, Clone)]
pub struct PushResult {
    pub message_id: String,
    pub sent_at: String,
    pub status: PushStatus,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PushStatus {
    Sent,
    Failed,
}

impl PushStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            PushStatus::Sent => "sent",
            PushStatus::Failed => "failed",
        }
    }
}

#[derive(Debug, Error)]
pub enum PushError {
    #[error("gateway error: {0}")]
    Gateway(String),
    #[error("network error")]
    Network,
    #[error("bad request: {0}")]
    BadRequest(String),
}

#[derive(Debug, Default)]
pub struct MockPushGateway {
    pub sent_messages: Mutex<Vec<(String, String, String)>>,
}

impl MockPushGateway {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn sent_count(&self) -> usize {
        self.sent_messages.lock().unwrap().len()
    }

    pub fn reset(&self) {
        self.sent_messages.lock().unwrap().clear();
    }
}

#[async_trait]
impl PushGateway for MockPushGateway {
    async fn send_push(
        &self,
        title: &str,
        content: &str,
        target: &str,
    ) -> Result<PushResult, PushError> {
        let result = PushResult {
            message_id: Uuid::new_v4().to_string(),
            sent_at: Utc::now().to_rfc3339(),
            status: PushStatus::Sent,
        };
        self.sent_messages.lock().unwrap().push((
            title.to_string(),
            content.to_string(),
            target.to_string(),
        ));
        tracing::info!(
            "[Push:mock] title={} content={} target={} status=sent",
            title,
            content,
            target
        );
        Ok(result)
    }
}

#[derive(Debug, Default)]
pub struct ConsolePushGateway;

#[async_trait]
impl PushGateway for ConsolePushGateway {
    async fn send_push(
        &self,
        title: &str,
        content: &str,
        target: &str,
    ) -> Result<PushResult, PushError> {
        let result = PushResult {
            message_id: Uuid::new_v4().to_string(),
            sent_at: Utc::now().to_rfc3339(),
            status: PushStatus::Sent,
        };
        eprintln!(
            "[Push:console] title={} content={} target={} status=sent",
            title, content, target
        );
        Ok(result)
    }
}

pub struct JPushGateway {
    app_key: String,
    app_secret: String,
    client: Client,
}

impl JPushGateway {
    pub fn new(app_key: String, app_secret: String) -> Self {
        Self {
            app_key,
            app_secret,
            client: Client::new(),
        }
    }
}

#[async_trait]
impl PushGateway for JPushGateway {
    async fn send_push(
        &self,
        title: &str,
        content: &str,
        target: &str,
    ) -> Result<PushResult, PushError> {
        let auth = base64::engine::general_purpose::STANDARD
            .encode(format!("{}:{}", self.app_key, self.app_secret));

        let payload = serde_json::json!({
            "platform": ["ios", "android"],
            "audience": {
                "alias": [target]
            },
            "notification": {
                "ios": {
                    "alert": content,
                    "sound": "default",
                    "title": title,
                },
                "android": {
                    "alert": content,
                    "title": title,
                    "sound": "default",
                },
            },
            "options": {
                "time_to_live": 86400,
                "apns_production": false,
            },
        });

        let resp = self
            .client
            .post("https://api.jpush.cn/v3/push")
            .header("Authorization", format!("Basic {}", auth))
            .header("Content-Type", "application/json")
            .json(&payload)
            .send()
            .await
            .map_err(|_| PushError::Network)?;

        let status = resp.status();
        let body: Value = resp.json().await.map_err(|_| PushError::Network)?;

        if !status.is_success() {
            let err_msg = body["error"]["message"]
                .as_str()
                .unwrap_or("unknown error")
                .to_string();
            return Err(PushError::BadRequest(err_msg));
        }

        let message_id = body["msg_id"]
            .as_str()
            .or_else(|| body["data"][0]["msg_id"].as_str())
            .unwrap_or_default()
            .to_string();

        Ok(PushResult {
            message_id,
            sent_at: Utc::now().to_rfc3339(),
            status: PushStatus::Sent,
        })
    }
}

#[allow(non_snake_case)]
pub async fn message_send(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Json(req): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 第五十四批：群发推送=管理面（与 device_admin_unbind_all_person 同档），无会话 401、非 admin 403。
    match session {
        None => return Err(AppError::Unauthorized),
        Some(Extension(s)) if !shared::middleware::is_admin(&pool, &s.person_unique).await => {
            return Err(AppError::Forbidden);
        }
        Some(_) => {}
    }
    let client = shared::db::acquire(&pool).await?;
    let id = uuid::Uuid::new_v4().to_string();
    let title = req
        .get("title")
        .and_then(|v| v.as_str())
        .unwrap_or_default();
    let content = req
        .get("content")
        .and_then(|v| v.as_str())
        .unwrap_or_default();
    let target = req
        .get("target")
        .and_then(|v| v.as_str())
        .unwrap_or_default();
    let creator = req
        .get("creator")
        .and_then(|v| v.as_str())
        .unwrap_or("system");
    client
        .execute(
            "INSERT INTO x_jpush (id, title, content, target, creator, create_time) VALUES ($1, $2, $3, $4, $5, NOW())",
            &[&id, &title, &content, &target, &creator],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::new(),
    ))))
}
