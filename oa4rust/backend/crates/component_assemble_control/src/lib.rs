// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

#[allow(dead_code, non_snake_case)]
use axum::{Json, Router, extract::Extension};
use deadpool_postgres::Pool;
use serde_json::Value;
use shared::{error::AppError, response::ActionResult};

pub const API_BASE: &str = "/component_assemble_control";
pub mod routes;

#[cfg(test)]
mod security_gate_tests;
#[cfg(test)]
mod security_gate_tests_idor_b7;
#[cfg(test)]
#[allow(clippy::module_inception)]
mod tests;
#[cfg(test)]
mod tests_generated;

/// 组件管理写门禁（安全审计 2026-10 二轮）：x_component 内容与系统配置此前
/// 无角色校验，任一登录用户可增删改或全表软删组件、改组件控制配置。
#[allow(non_snake_case)]
async fn require_admin(pool: &Pool, session: &shared::session::Session) -> Result<(), AppError> {
    if shared::middleware::is_admin(pool, &session.person_unique).await {
        Ok(())
    } else {
        Err(AppError::Forbidden)
    }
}

/// 读面归属谓词（批次 7）：自定义组件按 `creator` 校归属（本人或管理员）；
/// `type = 'system'` 与 `visible = true` 是共享给全员的内置组件，保留可读。
/// 归属为空且非共享时仅管理员（fail-closed）。`actor_ph` = 会话 person_unique 占位符。
fn component_read_owner_predicate(actor_ph: &str) -> String {
    format!(
        "(NULLIF(BTRIM(creator), '') = {actor_ph} \
          OR type = 'system' \
          OR visible = true \
          OR EXISTS(SELECT 1 FROM auth_person p \
                      JOIN auth_person_role pr ON pr.person_id = p.id \
                      JOIN auth_role r ON r.id = pr.role_id \
                     WHERE {} \
                       AND r.name = 'admin' AND r.deleted_at IS NULL AND r.disable = false))",
        shared::identity::caller_id_is("p", actor_ph)
    )
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn get_control_config(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_one(
            "SELECT enabled, max_component_count, allow_custom_components FROM x_component_assemble_control_config WHERE id = 'default'",
            &[],
        )
        .await
        .ok();

    let (enabled, max_component_count, allow_custom_components) = match row {
        Some(r) => (
            // enabled/allow_custom_components 可空 BOOLEAN，且此处无 turbofish/标注，
            // bool 是靠 None 分支与 Value::Bool 推断的：NULL 会 panic，按缺行默认 true。
            r.get::<_, Option<bool>>("enabled").unwrap_or(true),
            // max_component_count 可空 BIGINT：非 Option 解码遇 NULL 会 panic，
            // NULL 与缺行同义，按 500 兜底。
            r.get::<_, Option<i64>>("max_component_count")
                .unwrap_or(500),
            r.get::<_, Option<bool>>("allow_custom_components")
                .unwrap_or(true),
        ),
        None => (true, 500i64, true),
    };

    let data = Value::Object(serde_json::Map::from_iter([
        ("enabled".to_string(), Value::Bool(enabled)),
        (
            "maxComponentCount".to_string(),
            Value::Number(serde_json::Number::from(max_component_count)),
        ),
        (
            "allowCustomComponents".to_string(),
            Value::Bool(allow_custom_components),
        ),
    ]));

    Ok(Json(ActionResult::success(data)))
}

/// Build category objects from grouped `(type, count)` rows. Extracted as a
/// pure fn so the N+1→GROUP BY collapse is unit-testable without a live DB.
pub(crate) fn fold_control_categories(
    rows: impl IntoIterator<Item = (Option<String>, i64)>,
) -> Vec<Value> {
    rows.into_iter()
        .map(|(comp_type, cnt)| {
            let comp_type = comp_type.unwrap_or_default();
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(comp_type.clone())),
                (
                    "name".to_string(),
                    Value::String(if comp_type == "system" {
                        "System Components".to_string()
                    } else {
                        "Custom Components".to_string()
                    }),
                ),
                ("enabled".to_string(), Value::Bool(cnt > 0)),
            ]))
        })
        .collect()
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn list_control_categories(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    // Single GROUP BY instead of DISTINCT type + per-type COUNT (textbook N+1).
    let rows = client
        .query(
            "SELECT type, COUNT(*) AS cnt FROM CPT_COMPONENT \
             WHERE deleted_at IS NULL GROUP BY type ORDER BY type",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let categories = fold_control_categories(
        rows.iter()
            .map(|r| (r.get::<_, Option<String>>("type"), r.get::<_, i64>("cnt"))),
    );

    let total_categories = categories.len();
    Ok(Json(ActionResult::legacy_success(
        Value::Array(categories),
        total_categories as i64,
        0,
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn update_control_config(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 组件控制配置写仅 admin（安全审计 2026-10 二轮）。
    require_admin(&pool, &session).await?;
    let config = body.0;
    let client = shared::db::acquire(&pool).await?;

    let enabled = config
        .get("enabled")
        .and_then(|v| v.as_bool())
        .unwrap_or(true);
    let max_component_count = config
        .get("maxComponentCount")
        .and_then(|v| v.as_i64())
        .unwrap_or(500);
    let allow_custom_components = config
        .get("allowCustomComponents")
        .and_then(|v| v.as_bool())
        .unwrap_or(true);

    let config_value = serde_json::json!({
        "enabled": enabled,
        "maxComponentCount": max_component_count,
        "allowCustomComponents": allow_custom_components,
    });

    let result = client
        .execute(
            "INSERT INTO x_component_assemble_control_config (id, enabled, max_component_count, allow_custom_components) \
             VALUES ($1, $2, $3, $4) \
             ON CONFLICT (id) DO UPDATE SET enabled = $2, max_component_count = $3, allow_custom_components = $4",
            &[&"default", &enabled, &max_component_count, &allow_custom_components],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let updated = result > 0;

    tracing::info!(
        "Updated component assemble control config: {:?}",
        config_value
    );

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("updated".to_string(), Value::Bool(updated)),
            ("config".to_string(), config_value),
        ]),
    ))))
}

pub fn component_assemble_control_router(pool: Pool) -> Router {
    routes::router(pool)
}

pub fn router(pool: deadpool_postgres::Pool) -> axum::Router {
    crate::component_assemble_control_router(pool)
}

#[derive(Debug, serde::Deserialize)]
pub struct ComponentRequest {
    pub name: Option<String>,
    #[serde(rename = "type")]
    pub component_type: Option<String>,
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn list_components(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, name, type, creator, create_time::text FROM x_component WHERE deleted_at IS NULL ORDER BY create_time::timestamp DESC LIMIT 100",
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
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "type".to_string(),
                    Value::String(row.get::<_, Option<String>>("type").unwrap_or_default()),
                ),
                (
                    "creator".to_string(),
                    row.get::<_, Option<String>>("creator").into(),
                ),
                (
                    "createTime".to_string(),
                    row.get::<_, Option<String>>("create_time").into(),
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
pub async fn get_component(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 批次 7：组件详情按 creator / system / visible 校读权限，无会话 401 先于读库。
    let Some(Extension(sess)) = session else {
        return Err(AppError::Unauthorized);
    };
    let client = shared::db::acquire(&pool).await?;
    let sql = format!(
        "SELECT id, name, type, creator, create_time::text FROM x_component \
         WHERE id = $1 AND deleted_at IS NULL AND {}",
        component_read_owner_predicate("$2")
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
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "type".to_string(),
                    Value::String(row.get::<_, Option<String>>("type").unwrap_or_default()),
                ),
                (
                    "creator".to_string(),
                    row.get::<_, Option<String>>("creator").into(),
                ),
                (
                    "createTime".to_string(),
                    row.get::<_, Option<String>>("create_time").into(),
                ),
            ]));
            Ok(Json(ActionResult::success(result)))
        }
        None => {
            // 存在性读不参与授权：行存在但无权 → 403，行不存在保留原错误体。
            let exists: bool = client
                .query_one(
                    "SELECT EXISTS(SELECT 1 FROM x_component WHERE id = $1 AND deleted_at IS NULL) AS row_exists",
                    &[&id],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
                .get("row_exists");
            if exists {
                Err(AppError::Forbidden)
            } else {
                Ok(Json(ActionResult::error("component not found")))
            }
        }
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn create_component(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Json(req): Json<ComponentRequest>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 组件创建仅 admin（安全审计 2026-10 二轮）。
    require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;

    let id = uuid::Uuid::new_v4().to_string();
    let name = req.name.unwrap_or_default();
    let component_type = req.component_type.unwrap_or_default();
    // 属主以会话登录人为事实源（原恒写 "system"，安全审计 2026-10 二轮）。
    let creator = session.person_unique.clone();

    client
        .execute(
            "INSERT INTO x_component (id, name, type, creator, create_time) VALUES ($1, $2, $3, $4, NOW())",
            &[&id, &name, &component_type, &creator],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let result = Value::Object(serde_json::Map::from_iter([
        ("id".to_string(), Value::String(id)),
        ("name".to_string(), Value::String(name)),
        ("type".to_string(), Value::String(component_type)),
    ]));

    Ok(Json(ActionResult::success(result)))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn save_component(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
    axum::extract::Json(req): Json<ComponentRequest>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 组件写仅 admin（安全审计 2026-10 二轮）。
    require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;

    let name = req.name.unwrap_or_default();
    let component_type = req.component_type.unwrap_or_default();

    let result = client
        .execute(
            "UPDATE x_component SET name = $1, type = $2 WHERE id = $3 AND deleted_at IS NULL",
            &[&name, &component_type, &id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("component not found")));
    }

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("saved".to_string(), Value::Bool(result > 0)),
            ("name".to_string(), Value::String(name)),
            ("type".to_string(), Value::String(component_type)),
        ]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn delete_component(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 组件删除仅 admin（安全审计 2026-10 二轮）。
    require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;

    let result = client
        .execute(
            "UPDATE x_component SET deleted_at = NOW() WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error(
            "component not found or already deleted",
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
pub async fn component_delete_all(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 组件全表软删仅 admin（安全审计 2026-10 二轮）。
    require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;

    let result = client
        .execute(
            "UPDATE x_component SET deleted_at = NOW() WHERE deleted_at IS NULL",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("deleted".to_string(), Value::Bool(result > 0)),
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(result as i64)),
            ),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn status_list(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_one(
            "SELECT COUNT(*) as total, COUNT(CASE WHEN deleted_at IS NULL THEN 1 END) as active FROM x_component",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let total: i64 = row.get("total");
    let active: i64 = row.get("active");

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "total".to_string(),
                Value::Number(serde_json::Number::from(total)),
            ),
            (
                "active".to_string(),
                Value::Number(serde_json::Number::from(active)),
            ),
            (
                "deleted".to_string(),
                Value::Number(serde_json::Number::from(total - active)),
            ),
        ]),
    ))))
}
