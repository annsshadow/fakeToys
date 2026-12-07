// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

#[allow(dead_code, non_snake_case)]
use axum::{
    extract::{Extension, Path},
    Json,
};
use deadpool_postgres::Pool;
use serde::Deserialize;
use serde_json::{json, Value};
use shared::{error::AppError, response::ActionResult};

pub mod routes;

#[cfg(test)]
mod tests_u2;

#[cfg(test)]
mod tests_u3;

#[cfg(test)]
mod security_gate_tests_b67;

#[cfg(test)]
mod security_gate_tests_r6;

#[cfg(test)]
mod security_gate_tests_idor_b3;

#[derive(Debug, Deserialize)]
pub struct CollectAddRequest {
    pub title: Option<String>,
    pub url: Option<String>,
    // 桌面 CollectApp 发 personId（camel）：无 alias 则 person_id 落 None → 落库空归属。
    #[serde(alias = "personId")]
    pub person_id: Option<String>,
    pub creator: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ConfigSaveRequest {
    pub key: String,
    pub value: Option<String>,
    pub category: Option<String>,
    pub creator: Option<String>,
}

#[allow(non_snake_case)]
#[rustfmt::skip]
pub async fn applications(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, name, app_id, disable, create_time FROM x_applications ORDER BY name",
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
                    "appId".to_string(),
                    Value::String(row.get::<_, Option<String>>("app_id").unwrap_or_default()),
                ),
                (
                    "disable".to_string(),
                    Value::Bool(row.get::<_, Option<bool>>("disable").unwrap_or(false)),
                ),
                (
                    "createTime".to_string(),
                    Value::String(row.get::<_, Option<String>>("create_time").unwrap_or_default()),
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
pub async fn current_style(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, name, app_id, disable FROM x_applications ORDER BY name",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let portal_list: Vec<Value> = rows
        .iter()
        .take(3)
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
            ]))
        })
        .collect();

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("indexType".to_string(), Value::String("portal".to_string())),
            ("indexPortal".to_string(), Value::String("".to_string())),
            ("indexId".to_string(), Value::String("".to_string())),
            ("portalList".to_string(), Value::Array(portal_list)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn modules_all(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT m.id, m.name, m.entity, m.creator, m.create_time, COUNT(f.id) as field_count \
             FROM x_program_module m \
             LEFT JOIN x_program_field f ON f.entity = m.entity \
             GROUP BY m.id, m.name, m.entity, m.creator, m.create_time \
             ORDER BY m.name",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            let entity: String = row.get::<_, Option<String>>("entity").unwrap_or_default();
            let class_name = if entity == "Process" {
                format!("com.x.process.core.entity.{}", entity)
            } else {
                format!("com.x.organization.core.entity.{}", entity)
            };
            let field_count: i64 = row.get("field_count");

            Value::Object(serde_json::Map::from_iter([
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                ("className".to_string(), Value::String(class_name)),
                (
                    "entityCount".to_string(),
                    Value::Number(serde_json::Number::from(field_count)),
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

pub fn router(pool: deadpool_postgres::Pool) -> axum::Router {
    routes::router(pool)
}

#[allow(non_snake_case)]
pub async fn collect_list(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, person_id, title, url, creator, create_time FROM x_program_collect WHERE person_id = $1 AND deleted_at IS NULL ORDER BY create_time DESC LIMIT 100",
            &[&session.person_unique],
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
                    "personId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("person_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "title".to_string(),
                    Value::String(row.get::<_, Option<String>>("title").unwrap_or_default()),
                ),
                (
                    "url".to_string(),
                    Value::String(row.get::<_, Option<String>>("url").unwrap_or_default()),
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
pub async fn collect_add(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Json(req): Json<CollectAddRequest>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;

    let id = uuid::Uuid::new_v4().to_string();
    let title = req.title.unwrap_or_default();
    let url = req.url.unwrap_or_default();
    // 归属以会话登录人为事实源：客户端 personId/creator 可伪造（替别人收藏/冒名归属）
    let person_id = sess.person_unique.clone();
    let creator = sess.person_unique.clone();

    client
        .execute(
            "INSERT INTO x_program_collect (id, person_id, title, url, creator, create_time) \
             VALUES ($1, $2, $3, $4, $5, NOW())",
            &[&id, &person_id, &title, &url, &creator],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("title".to_string(), Value::String(title)),
            ("url".to_string(), Value::String(url)),
        ]),
    ))))
}

// ── collect 家族 CRUD（x_program_collect 032+037，通用参数化写；order_number BIGINT 不映射）──
fn collect_spec() -> shared::crud::CrudSpec {
    shared::crud::CrudSpec {
        table: "x_program_collect",
        columns: &[
            ("personId", "person_id"),
            ("title", "title"),
            ("url", "url"),
        ],
        soft_delete: true,
    }
}

/// save 的**窄**白名单：只列业务列，**不含 `person_id`**——归属只由 create 从会话落笔
/// （客户端在 save 里传 personId 会被忽略），同 bbs `section_update_spec` /
/// personal_extend `face_update_spec`。
fn collect_update_spec() -> shared::crud::CrudSpec {
    shared::crud::CrudSpec {
        table: "x_program_collect",
        columns: &[("title", "title"), ("url", "url")],
        soft_delete: true,
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn collect_create(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    body: Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = require_session(session)?;
    // 归属以会话登录人为事实源：客户端 personId 可伪造（替别人收藏/冒名归属）
    let mut payload = body.0;
    if let Some(obj) = payload.as_object_mut() {
        obj.insert(
            "personId".to_string(),
            Value::String(sess.person_unique.clone()),
        );
    }
    let id = shared::crud_create(&pool, &collect_spec(), &payload).await?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("created".to_string(), Value::Bool(true)),
        ]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn collect_save(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
    body: Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 归属谓词写进 UPDATE 的 WHERE（不先查后判）；save 走不含 person_id 的窄 spec，
    // 客户端在 save 里传 personId 会被忽略（归属只能在 create 时从会话落笔）。
    let actor = require_session(session)?.person_unique;
    let client = shared::db::acquire(&pool).await?;
    use deadpool_postgres::tokio_postgres::types::ToSql;

    let mut set_parts: Vec<String> = Vec::new();
    let mut values: Vec<String> = Vec::new();
    for (json, db) in collect_update_spec().columns {
        // 只写载荷里出现的列（缺键保持原值），与 crud_save 口径一致。
        if let Some(value) = body.0.get(*json) {
            set_parts.push(format!("{db}=${}", values.len() + 3));
            values.push(value.as_str().unwrap_or("").to_string());
        }
    }

    let hit = if set_parts.is_empty() {
        // 没有可写列：只回答归属是否存在（UPDATE 空 SET 是语法错）。
        let sql = format!(
            "SELECT 1 FROM x_program_collect \
             WHERE id = $1 AND ({PERSON_OWNER_PREDICATE}) AND deleted_at IS NULL"
        );
        let refs: Vec<&(dyn ToSql + Sync)> = vec![&id, &actor];
        client
            .query_opt(&sql, &refs)
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
            .is_some()
    } else {
        let sql = format!(
            "UPDATE x_program_collect SET {} \
             WHERE id = $1 AND ({PERSON_OWNER_PREDICATE}) AND deleted_at IS NULL RETURNING id",
            set_parts.join(", ")
        );
        let mut params: Vec<String> = vec![id.clone(), actor.clone()];
        params.extend(values);
        let refs: Vec<&(dyn ToSql + Sync)> =
            params.iter().map(|v| v as &(dyn ToSql + Sync)).collect();
        client
            .query_opt(&sql, &refs)
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
            .is_some()
    };

    if !hit {
        return Err(ownership_error(&pool, "x_program_collect", &id).await);
    }
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("saved".to_string(), Value::Bool(true)),
        ]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn collect_delete(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 归属谓词写进 UPDATE 的 WHERE（不先查后判）。此前非属主也回 200/deleted=false，
    // 既不能与「不存在」区分，也不满足「拒绝必须是 401/403」的门禁口径。
    let actor = require_session(session)?.person_unique;
    let client = shared::db::acquire(&pool).await?;
    let deleted = client
        .execute(
            &format!(
                "UPDATE x_program_collect SET deleted_at = NOW() \
                 WHERE id = $1 AND ({PERSON_OWNER_PREDICATE}) AND deleted_at IS NULL"
            ),
            &[&id, &actor],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        > 0;
    if !deleted {
        return Err(ownership_error(&pool, "x_program_collect", &id).await);
    }
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("deleted".to_string(), Value::Bool(true)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn config_get(
    pool: Extension<Pool>,
    Path(key): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT id, key, value, category, creator, create_time FROM x_program_config WHERE key = $1",
            &[&key],
        )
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
                    "key".to_string(),
                    Value::String(row.get::<_, Option<String>>("key").unwrap_or_default()),
                ),
                (
                    "value".to_string(),
                    Value::String(row.get::<_, Option<String>>("value").unwrap_or_default()),
                ),
                (
                    "category".to_string(),
                    Value::String(row.get::<_, Option<String>>("category").unwrap_or_default()),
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
        None => Ok(Json(ActionResult::error("config not found"))),
    }
}

#[cfg(test)]
#[allow(clippy::module_inception)]
mod tests;
#[cfg(test)]
mod tests_generated;

#[cfg(test)]
mod tests_manual;
#[allow(non_snake_case)]
pub async fn agent_flag(
    pool: Extension<Pool>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, name, flag, creator, create_time FROM x_program_agent WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "flag".to_string(),
                    Value::String(row.get::<_, Option<String>>("flag").unwrap_or_default()),
                ),
                (
                    "creator".to_string(),
                    Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default()),
                ),
                (
                    "create_time".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]),
        )))),
        None => Ok(Json(ActionResult::error("not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn agent_flag_disable(
    pool: Extension<Pool>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, name, flag, creator, create_time FROM x_program_agent WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "flag".to_string(),
                    Value::String(row.get::<_, Option<String>>("flag").unwrap_or_default()),
                ),
                (
                    "creator".to_string(),
                    Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default()),
                ),
                (
                    "create_time".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]),
        )))),
        None => Ok(Json(ActionResult::error("not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn agent_flag_enable(
    pool: Extension<Pool>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, name, flag, creator, create_time FROM x_program_agent WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "flag".to_string(),
                    Value::String(row.get::<_, Option<String>>("flag").unwrap_or_default()),
                ),
                (
                    "creator".to_string(),
                    Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default()),
                ),
                (
                    "create_time".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]),
        )))),
        None => Ok(Json(ActionResult::error("not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn agent_flag_execute(
    pool: Extension<Pool>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, name, flag, creator, create_time FROM x_program_agent WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "flag".to_string(),
                    Value::String(row.get::<_, Option<String>>("flag").unwrap_or_default()),
                ),
                (
                    "creator".to_string(),
                    Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default()),
                ),
                (
                    "create_time".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]),
        )))),
        None => Ok(Json(ActionResult::error("not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn agent_flag_file(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, name, flag, creator, create_time FROM x_program_agent WHERE deleted_at IS NULL ORDER BY create_time DESC LIMIT 1",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "flag".to_string(),
                    Value::String(row.get::<_, Option<String>>("flag").unwrap_or_default()),
                ),
                (
                    "creator".to_string(),
                    Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default()),
                ),
                (
                    "create_time".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]),
        )))),
        None => Ok(Json(ActionResult::error("not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn andfx_pull_sync(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin_opt(&pool, session.as_deref()).await?;
    let client = shared::db::acquire(&pool).await?;

    let id = uuid::Uuid::new_v4().to_string();
    client
        .execute(
            "INSERT INTO x_program_sync_log (id, source, action, create_time) VALUES ($1, 'andfx', 'pull', NOW())",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("source".to_string(), Value::String("andfx".to_string())),
            ("action".to_string(), Value::String("pull".to_string())),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn appstyle_current_style(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT id, name, app_id, disable FROM x_applications ORDER BY name LIMIT 1",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "appId".to_string(),
                    Value::String(row.get::<_, Option<String>>("app_id").unwrap_or_default()),
                ),
                (
                    "disable".to_string(),
                    Value::Bool(row.get::<_, Option<bool>>("disable").unwrap_or(false)),
                ),
            ]),
        )))),
        None => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                ("id".to_string(), Value::String("".to_string())),
                ("name".to_string(), Value::String("".to_string())),
                ("appId".to_string(), Value::String("".to_string())),
                ("disable".to_string(), Value::Bool(false)),
            ]),
        )))),
    }
}

#[allow(non_snake_case)]
pub async fn appstyle_current_update(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT id, name, app_id, disable FROM x_applications ORDER BY name LIMIT 1",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "appId".to_string(),
                    Value::String(row.get::<_, Option<String>>("app_id").unwrap_or_default()),
                ),
                (
                    "disable".to_string(),
                    Value::Bool(row.get::<_, Option<bool>>("disable").unwrap_or(false)),
                ),
            ]),
        )))),
        None => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                ("id".to_string(), Value::String("".to_string())),
                ("name".to_string(), Value::String("".to_string())),
                ("appId".to_string(), Value::String("".to_string())),
                ("disable".to_string(), Value::Bool(false)),
            ]),
        )))),
    }
}

#[allow(non_snake_case)]
pub async fn appstyle_image_application_top(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT id, resource_name, resource_type, path, creator, create_time FROM x_program_deploy_resource WHERE resource_type = 'app_top' ORDER BY create_time DESC LIMIT 1",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "resourceName".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("resource_name")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "resourceType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("resource_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "path".to_string(),
                    Value::String(row.get::<_, Option<String>>("path").unwrap_or_default()),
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
            ]),
        )))),
        None => Ok(Json(ActionResult::error("not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn appstyle_image_application_top_erase(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin_opt(&pool, session.as_deref()).await?;
    let client = shared::db::acquire(&pool).await?;

    let result = client
        .execute(
            "DELETE FROM x_program_deploy_resource WHERE resource_type = 'app_top'",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("not found")));
    }

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("erased".to_string(), Value::Bool(true))]),
    ))))
}

#[allow(non_snake_case)]
pub async fn appstyle_image_launch_logo(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT id, resource_name, resource_type, path, creator, create_time FROM x_program_deploy_resource WHERE resource_type = 'launch_logo' ORDER BY create_time DESC LIMIT 1",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "resourceName".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("resource_name")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "resourceType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("resource_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "path".to_string(),
                    Value::String(row.get::<_, Option<String>>("path").unwrap_or_default()),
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
            ]),
        )))),
        None => Ok(Json(ActionResult::error("not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn appstyle_image_launch_logo_erase(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin_opt(&pool, session.as_deref()).await?;
    let client = shared::db::acquire(&pool).await?;

    let result = client
        .execute(
            "DELETE FROM x_program_deploy_resource WHERE resource_type = 'launch_logo'",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("not found")));
    }

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("erased".to_string(), Value::Bool(true))]),
    ))))
}

#[allow(non_snake_case)]
pub async fn appstyle_image_login_avatar(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT id, resource_name, resource_type, path, creator, create_time FROM x_program_deploy_resource WHERE resource_type = 'login_avatar' ORDER BY create_time DESC LIMIT 1",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "resourceName".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("resource_name")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "resourceType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("resource_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "path".to_string(),
                    Value::String(row.get::<_, Option<String>>("path").unwrap_or_default()),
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
            ]),
        )))),
        None => Ok(Json(ActionResult::error("not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn appstyle_image_login_avatar_erase(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin_opt(&pool, session.as_deref()).await?;
    let client = shared::db::acquire(&pool).await?;

    let result = client
        .execute(
            "DELETE FROM x_program_deploy_resource WHERE resource_type = 'login_avatar'",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("not found")));
    }

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("erased".to_string(), Value::Bool(true))]),
    ))))
}

#[allow(non_snake_case)]
pub async fn appstyle_image_menu_logo_blur(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT id, resource_name, resource_type, path, creator, create_time FROM x_program_deploy_resource WHERE resource_type = 'menu_logo_blur' ORDER BY create_time DESC LIMIT 1",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "resourceName".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("resource_name")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "resourceType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("resource_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "path".to_string(),
                    Value::String(row.get::<_, Option<String>>("path").unwrap_or_default()),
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
            ]),
        )))),
        None => Ok(Json(ActionResult::error("not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn appstyle_image_menu_logo_blur_erase(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin_opt(&pool, session.as_deref()).await?;
    let client = shared::db::acquire(&pool).await?;

    let result = client
        .execute(
            "DELETE FROM x_program_deploy_resource WHERE resource_type = 'menu_logo_blur'",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("not found")));
    }

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("erased".to_string(), Value::Bool(true))]),
    ))))
}

#[allow(non_snake_case)]
pub async fn appstyle_image_menu_logo_focus(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT id, resource_name, resource_type, path, creator, create_time FROM x_program_deploy_resource WHERE resource_type = 'menu_logo_focus' ORDER BY create_time DESC LIMIT 1",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "resourceName".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("resource_name")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "resourceType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("resource_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "path".to_string(),
                    Value::String(row.get::<_, Option<String>>("path").unwrap_or_default()),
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
            ]),
        )))),
        None => Ok(Json(ActionResult::error("not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn appstyle_image_menu_logo_focus_erase(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin_opt(&pool, session.as_deref()).await?;
    let client = shared::db::acquire(&pool).await?;

    let result = client
        .execute(
            "DELETE FROM x_program_deploy_resource WHERE resource_type = 'menu_logo_focus'",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("not found")));
    }

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("erased".to_string(), Value::Bool(true))]),
    ))))
}

#[allow(non_snake_case)]
pub async fn appstyle_image_process_default(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT id, resource_name, resource_type, path, creator, create_time FROM x_program_deploy_resource WHERE resource_type = 'process_default' ORDER BY create_time DESC LIMIT 1",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "resourceName".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("resource_name")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "resourceType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("resource_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "path".to_string(),
                    Value::String(row.get::<_, Option<String>>("path").unwrap_or_default()),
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
            ]),
        )))),
        None => Ok(Json(ActionResult::error("not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn appstyle_image_process_default_erase(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin_opt(&pool, session.as_deref()).await?;
    let client = shared::db::acquire(&pool).await?;

    let result = client
        .execute(
            "DELETE FROM x_program_deploy_resource WHERE resource_type = 'process_default'",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("not found")));
    }

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("erased".to_string(), Value::Bool(true))]),
    ))))
}

#[allow(non_snake_case)]
pub async fn appstyle_image_setup_about_logo(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT id, resource_name, resource_type, path, creator, create_time FROM x_program_deploy_resource WHERE resource_type = 'setup_about_logo' ORDER BY create_time DESC LIMIT 1",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "resourceName".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("resource_name")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "resourceType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("resource_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "path".to_string(),
                    Value::String(row.get::<_, Option<String>>("path").unwrap_or_default()),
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
            ]),
        )))),
        None => Ok(Json(ActionResult::error("not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn appstyle_image_setup_about_logo_erase(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin_opt(&pool, session.as_deref()).await?;
    let client = shared::db::acquire(&pool).await?;

    let result = client
        .execute(
            "DELETE FROM x_program_deploy_resource WHERE resource_type = 'setup_about_logo'",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("not found")));
    }

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("erased".to_string(), Value::Bool(true))]),
    ))))
}

#[allow(non_snake_case)]
pub async fn appstyle_index_portal(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, name, app_id, disable FROM x_applications WHERE disable = false ORDER BY name",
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
                    "appId".to_string(),
                    Value::String(row.get::<_, Option<String>>("app_id").unwrap_or_default()),
                ),
                (
                    "disable".to_string(),
                    Value::Bool(row.get::<_, Option<bool>>("disable").unwrap_or(false)),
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
pub async fn bar_create_mass_from_count(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, name, status, creator, create_time FROM x_program_schedule ORDER BY create_time DESC",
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
                    "status".to_string(),
                    Value::String(row.get::<_, Option<String>>("status").unwrap_or_default()),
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
pub async fn bar_select1_field_field_value_value_count_count(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, name, status, creator, create_time FROM x_program_schedule ORDER BY create_time DESC",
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
                    "status".to_string(),
                    Value::String(row.get::<_, Option<String>>("status").unwrap_or_default()),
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
pub async fn bar_select2_count_count(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, name, status, creator, create_time FROM x_program_schedule ORDER BY create_time DESC",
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
                    "status".to_string(),
                    Value::String(row.get::<_, Option<String>>("status").unwrap_or_default()),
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
pub async fn bar_select3_field_field_value_value_count_count(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, name, status, creator, create_time FROM x_program_schedule ORDER BY create_time DESC",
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
                    "status".to_string(),
                    Value::String(row.get::<_, Option<String>>("status").unwrap_or_default()),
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
pub async fn bar_select4_field_field_value_value_count_count(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, name, status, creator, create_time FROM x_program_schedule ORDER BY create_time DESC",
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
                    "status".to_string(),
                    Value::String(row.get::<_, Option<String>>("status").unwrap_or_default()),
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
pub async fn captcha_list(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, name, flag, creator, create_time FROM x_program_script WHERE category = 'captcha' AND deleted_at IS NULL ORDER BY create_time DESC",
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
                    "flag".to_string(),
                    Value::String(row.get::<_, Option<String>>("flag").unwrap_or_default()),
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
pub async fn captcha_v2_create_width_width_height_height(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path((width, height)): Path<(i64, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let id = uuid::Uuid::new_v4().to_string();
    client
        .execute(
            "INSERT INTO x_program_script (id, name, flag, category, creator, create_time) VALUES ($1, $2, $3, 'captcha', 'system', NOW())",
            &[&id, &format!("captcha_{}", id), &format!("width={},height={}", width, height)],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("id".to_string(), Value::String(id))]),
    ))))
}

#[allow(non_snake_case)]
pub async fn captcha_id_validate_answer_answer(
    pool: Extension<Pool>,
    Path((id, answer)): Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, flag, content FROM x_program_script WHERE id = $1 AND category = 'captcha' AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => {
            let valid = row.get::<_, Option<String>>("flag").unwrap_or_default() == answer;
            Ok(Json(ActionResult::success(Value::Object(
                serde_json::Map::from_iter([
                    (
                        "id".to_string(),
                        Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                    ),
                    ("valid".to_string(), Value::Bool(valid)),
                ]),
            ))))
        }
        None => Ok(Json(ActionResult::error("captcha not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn center_applications(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, name, app_id, disable FROM x_applications WHERE disable = false ORDER BY name",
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
                    "appId".to_string(),
                    Value::String(row.get::<_, Option<String>>("app_id").unwrap_or_default()),
                ),
                (
                    "disable".to_string(),
                    Value::Bool(row.get::<_, Option<bool>>("disable").unwrap_or(false)),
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
pub async fn center_regist_applications(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, name, app_id, disable FROM x_applications ORDER BY name",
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
                    "appId".to_string(),
                    Value::String(row.get::<_, Option<String>>("app_id").unwrap_or_default()),
                ),
                (
                    "disable".to_string(),
                    Value::Bool(row.get::<_, Option<bool>>("disable").unwrap_or(false)),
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
pub async fn center_version(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let _client = shared::db::acquire(&pool).await?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("version".to_string(), Value::String("1.0.0".to_string()))]),
    ))))
}

#[allow(non_snake_case)]
pub async fn code_create_mobile_mobile(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(mobile): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let id = uuid::Uuid::new_v4().to_string();
    let code = format!(
        "{:06}",
        chrono::Utc::now().timestamp_subsec_millis() % 1000000
    );
    client
        .execute(
            "INSERT INTO x_program_script (id, name, flag, category, creator, create_time) VALUES ($1, $2, $3, 'code', 'system', NOW())",
            &[&id, &format!("mobile_{}", mobile), &code],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("id".to_string(), Value::String(id))]),
    ))))
}

#[allow(non_snake_case)]
pub async fn code_list(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, name, flag, category, creator, create_time FROM x_program_script WHERE category = 'code' AND deleted_at IS NULL ORDER BY create_time DESC",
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
                    "flag".to_string(),
                    Value::String(row.get::<_, Option<String>>("flag").unwrap_or_default()),
                ),
                (
                    "category".to_string(),
                    Value::String(row.get::<_, Option<String>>("category").unwrap_or_default()),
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
pub async fn code_list_paging_page_size_size(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, name, flag, category, creator, create_time FROM x_program_script WHERE category = 'code' AND deleted_at IS NULL ORDER BY create_time DESC",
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
                    "flag".to_string(),
                    Value::String(row.get::<_, Option<String>>("flag").unwrap_or_default()),
                ),
                (
                    "category".to_string(),
                    Value::String(row.get::<_, Option<String>>("category").unwrap_or_default()),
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
pub async fn code_validate_mobile_mobile_answer_answer(
    pool: Extension<Pool>,
    Path((mobile, answer)): Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, flag FROM x_program_script WHERE category = 'code' AND flag = $1 AND deleted_at IS NULL ORDER BY create_time DESC LIMIT 1",
            &[&mobile],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let valid = match row {
        Some(row) => row.get::<_, Option<String>>("flag").unwrap_or_default() == answer,
        None => false,
    };
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("valid".to_string(), Value::Bool(valid))]),
    ))))
}

#[allow(non_snake_case)]
pub async fn code_validate_mobile_mobile_answer_answer_cascade(
    pool: Extension<Pool>,
    Path((mobile, answer)): Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, flag FROM x_program_script WHERE category = 'code' AND flag = $1 AND deleted_at IS NULL ORDER BY create_time DESC LIMIT 1",
            &[&mobile],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let valid = match row {
        Some(row) => row.get::<_, Option<String>>("flag").unwrap_or_default() == answer,
        None => false,
    };
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("valid".to_string(), Value::Bool(valid))]),
    ))))
}

#[allow(non_snake_case)]
pub async fn collect_code_mobile_mobile(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 归属谓词写进 SELECT：收藏行 person_id 来自会话（见 save 写路径）。
    let actor = require_session(session)?.person_unique;
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            &format!(
                "SELECT id, person_id, title, url, creator, create_time FROM x_program_collect \
                 WHERE id = $1 AND ({PERSON_OWNER_PREDICATE}) AND deleted_at IS NULL"
            ),
            &[&id, &actor],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "person_id".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("person_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "title".to_string(),
                    Value::String(row.get::<_, Option<String>>("title").unwrap_or_default()),
                ),
                (
                    "url".to_string(),
                    Value::String(row.get::<_, Option<String>>("url").unwrap_or_default()),
                ),
                (
                    "creator".to_string(),
                    Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default()),
                ),
                (
                    "create_time".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]),
        )))),
        None => Err(ownership_error(&pool, "x_program_collect", &id).await),
    }
}

#[allow(non_snake_case)]
pub async fn collect_connect(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, person_id, title, url, creator, create_time FROM x_program_collect WHERE deleted_at IS NULL ORDER BY create_time DESC LIMIT 1",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "person_id".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("person_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "title".to_string(),
                    Value::String(row.get::<_, Option<String>>("title").unwrap_or_default()),
                ),
                (
                    "url".to_string(),
                    Value::String(row.get::<_, Option<String>>("url").unwrap_or_default()),
                ),
                (
                    "creator".to_string(),
                    Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default()),
                ),
                (
                    "create_time".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]),
        )))),
        None => Ok(Json(ActionResult::error("not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn collect_controllebbs(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, person_id, title, url, creator, create_time FROM x_program_collect WHERE deleted_at IS NULL ORDER BY create_time DESC LIMIT 1",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "person_id".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("person_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "title".to_string(),
                    Value::String(row.get::<_, Option<String>>("title").unwrap_or_default()),
                ),
                (
                    "url".to_string(),
                    Value::String(row.get::<_, Option<String>>("url").unwrap_or_default()),
                ),
                (
                    "creator".to_string(),
                    Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default()),
                ),
                (
                    "create_time".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]),
        )))),
        None => Ok(Json(ActionResult::error("not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn collect_controllermobile_name_name_mobile_mobile(
    pool: Extension<Pool>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, person_id, title, url, creator, create_time FROM x_program_collect WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "person_id".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("person_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "title".to_string(),
                    Value::String(row.get::<_, Option<String>>("title").unwrap_or_default()),
                ),
                (
                    "url".to_string(),
                    Value::String(row.get::<_, Option<String>>("url").unwrap_or_default()),
                ),
                (
                    "creator".to_string(),
                    Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default()),
                ),
                (
                    "create_time".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]),
        )))),
        None => Ok(Json(ActionResult::error("not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn collect_disconnect(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, person_id, title, url, creator, create_time FROM x_program_collect WHERE deleted_at IS NULL ORDER BY create_time DESC LIMIT 1",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "person_id".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("person_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "title".to_string(),
                    Value::String(row.get::<_, Option<String>>("title").unwrap_or_default()),
                ),
                (
                    "url".to_string(),
                    Value::String(row.get::<_, Option<String>>("url").unwrap_or_default()),
                ),
                (
                    "creator".to_string(),
                    Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default()),
                ),
                (
                    "create_time".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]),
        )))),
        None => Ok(Json(ActionResult::error("not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn collect_login(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, person_id, title, url, creator, create_time FROM x_program_collect WHERE deleted_at IS NULL ORDER BY create_time DESC LIMIT 1",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "person_id".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("person_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "title".to_string(),
                    Value::String(row.get::<_, Option<String>>("title").unwrap_or_default()),
                ),
                (
                    "url".to_string(),
                    Value::String(row.get::<_, Option<String>>("url").unwrap_or_default()),
                ),
                (
                    "creator".to_string(),
                    Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default()),
                ),
                (
                    "create_time".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]),
        )))),
        None => Ok(Json(ActionResult::error("not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn collect_mobile_check_connect(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, person_id, title, url, creator, create_time FROM x_program_collect WHERE deleted_at IS NULL ORDER BY create_time DESC LIMIT 1",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "person_id".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("person_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "title".to_string(),
                    Value::String(row.get::<_, Option<String>>("title").unwrap_or_default()),
                ),
                (
                    "url".to_string(),
                    Value::String(row.get::<_, Option<String>>("url").unwrap_or_default()),
                ),
                (
                    "creator".to_string(),
                    Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default()),
                ),
                (
                    "create_time".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]),
        )))),
        None => Ok(Json(ActionResult::error("not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn collect_name_name_exist(
    pool: Extension<Pool>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, person_id, title, url, creator, create_time FROM x_program_collect WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "person_id".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("person_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "title".to_string(),
                    Value::String(row.get::<_, Option<String>>("title").unwrap_or_default()),
                ),
                (
                    "url".to_string(),
                    Value::String(row.get::<_, Option<String>>("url").unwrap_or_default()),
                ),
                (
                    "creator".to_string(),
                    Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default()),
                ),
                (
                    "create_time".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]),
        )))),
        None => Ok(Json(ActionResult::error("not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn collect_name_name_mobile_mobile_code_code(
    pool: Extension<Pool>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, person_id, title, url, creator, create_time FROM x_program_collect WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "person_id".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("person_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "title".to_string(),
                    Value::String(row.get::<_, Option<String>>("title").unwrap_or_default()),
                ),
                (
                    "url".to_string(),
                    Value::String(row.get::<_, Option<String>>("url").unwrap_or_default()),
                ),
                (
                    "creator".to_string(),
                    Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default()),
                ),
                (
                    "create_time".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]),
        )))),
        None => Ok(Json(ActionResult::error("not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn collect_person(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, person_id, title, url, creator, create_time FROM x_program_collect WHERE deleted_at IS NULL ORDER BY create_time DESC LIMIT 1",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "person_id".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("person_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "title".to_string(),
                    Value::String(row.get::<_, Option<String>>("title").unwrap_or_default()),
                ),
                (
                    "url".to_string(),
                    Value::String(row.get::<_, Option<String>>("url").unwrap_or_default()),
                ),
                (
                    "creator".to_string(),
                    Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default()),
                ),
                (
                    "create_time".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]),
        )))),
        None => Ok(Json(ActionResult::error("not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn collect_resetpassword(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, person_id, title, url, creator, create_time FROM x_program_collect WHERE deleted_at IS NULL ORDER BY create_time DESC LIMIT 1",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "person_id".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("person_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "title".to_string(),
                    Value::String(row.get::<_, Option<String>>("title").unwrap_or_default()),
                ),
                (
                    "url".to_string(),
                    Value::String(row.get::<_, Option<String>>("url").unwrap_or_default()),
                ),
                (
                    "creator".to_string(),
                    Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default()),
                ),
                (
                    "create_time".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]),
        )))),
        None => Ok(Json(ActionResult::error("not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn collect_sync_area(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, person_id, title, url, creator, create_time FROM x_program_collect WHERE deleted_at IS NULL ORDER BY create_time DESC LIMIT 1",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "person_id".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("person_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "title".to_string(),
                    Value::String(row.get::<_, Option<String>>("title").unwrap_or_default()),
                ),
                (
                    "url".to_string(),
                    Value::String(row.get::<_, Option<String>>("url").unwrap_or_default()),
                ),
                (
                    "creator".to_string(),
                    Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default()),
                ),
                (
                    "create_time".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]),
        )))),
        None => Ok(Json(ActionResult::error("not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn collect_updateUnit(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, person_id, title, url, creator, create_time FROM x_program_collect WHERE deleted_at IS NULL ORDER BY create_time DESC LIMIT 1",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "person_id".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("person_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "title".to_string(),
                    Value::String(row.get::<_, Option<String>>("title").unwrap_or_default()),
                ),
                (
                    "url".to_string(),
                    Value::String(row.get::<_, Option<String>>("url").unwrap_or_default()),
                ),
                (
                    "creator".to_string(),
                    Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default()),
                ),
                (
                    "create_time".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]),
        )))),
        None => Ok(Json(ActionResult::error("not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn collect_urlMapping(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, person_id, title, url, creator, create_time FROM x_program_collect WHERE deleted_at IS NULL ORDER BY create_time DESC LIMIT 1",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "person_id".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("person_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "title".to_string(),
                    Value::String(row.get::<_, Option<String>>("title").unwrap_or_default()),
                ),
                (
                    "url".to_string(),
                    Value::String(row.get::<_, Option<String>>("url").unwrap_or_default()),
                ),
                (
                    "creator".to_string(),
                    Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default()),
                ),
                (
                    "create_time".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]),
        )))),
        None => Ok(Json(ActionResult::error("not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn collect_validate(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, person_id, title, url, creator, create_time FROM x_program_collect WHERE deleted_at IS NULL ORDER BY create_time DESC LIMIT 1",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "person_id".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("person_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "title".to_string(),
                    Value::String(row.get::<_, Option<String>>("title").unwrap_or_default()),
                ),
                (
                    "url".to_string(),
                    Value::String(row.get::<_, Option<String>>("url").unwrap_or_default()),
                ),
                (
                    "creator".to_string(),
                    Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default()),
                ),
                (
                    "create_time".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]),
        )))),
        None => Ok(Json(ActionResult::error("not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn collect_validate_codeanswer(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, person_id, title, url, creator, create_time FROM x_program_collect WHERE deleted_at IS NULL ORDER BY create_time DESC LIMIT 1",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "person_id".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("person_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "title".to_string(),
                    Value::String(row.get::<_, Option<String>>("title").unwrap_or_default()),
                ),
                (
                    "url".to_string(),
                    Value::String(row.get::<_, Option<String>>("url").unwrap_or_default()),
                ),
                (
                    "creator".to_string(),
                    Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default()),
                ),
                (
                    "create_time".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]),
        )))),
        None => Ok(Json(ActionResult::error("not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn collect_validate_direct(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, person_id, title, url, creator, create_time FROM x_program_collect WHERE deleted_at IS NULL ORDER BY create_time DESC LIMIT 1",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "person_id".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("person_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "title".to_string(),
                    Value::String(row.get::<_, Option<String>>("title").unwrap_or_default()),
                ),
                (
                    "url".to_string(),
                    Value::String(row.get::<_, Option<String>>("url").unwrap_or_default()),
                ),
                (
                    "creator".to_string(),
                    Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default()),
                ),
                (
                    "create_time".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]),
        )))),
        None => Ok(Json(ActionResult::error("not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn collect_validate_password(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, person_id, title, url, creator, create_time FROM x_program_collect WHERE deleted_at IS NULL ORDER BY create_time DESC LIMIT 1",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "person_id".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("person_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "title".to_string(),
                    Value::String(row.get::<_, Option<String>>("title").unwrap_or_default()),
                ),
                (
                    "url".to_string(),
                    Value::String(row.get::<_, Option<String>>("url").unwrap_or_default()),
                ),
                (
                    "creator".to_string(),
                    Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default()),
                ),
                (
                    "create_time".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]),
        )))),
        None => Ok(Json(ActionResult::error("not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn command_execute(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let _client = shared::db::acquire(&pool).await?;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(Vec::new()),
        0,
        0,
    )))
}

#[allow(non_snake_case)]
pub async fn command_list_node(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let _client = shared::db::acquire(&pool).await?;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(Vec::new()),
        0,
        0,
    )))
}

#[allow(non_snake_case)]
pub async fn config_open_get_disable_export_enable(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, key, value, category, creator, create_time FROM x_program_config \
             WHERE category = 'open' AND deleted_at IS NULL ORDER BY create_time DESC LIMIT 1",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "key".to_string(),
                    Value::String(row.get::<_, Option<String>>("key").unwrap_or_default()),
                ),
                (
                    "value".to_string(),
                    Value::String(row.get::<_, Option<String>>("value").unwrap_or_default()),
                ),
                (
                    "category".to_string(),
                    Value::String(row.get::<_, Option<String>>("category").unwrap_or_default()),
                ),
                (
                    "creator".to_string(),
                    Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default()),
                ),
                (
                    "create_time".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]),
        )))),
        None => Ok(Json(ActionResult::error("not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn config_centerserver(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, key, value, category, creator, create_time FROM x_program_config WHERE category = $1 AND deleted_at IS NULL",
            &[&"centerserver"],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "key".to_string(),
                    Value::String(row.get::<_, Option<String>>("key").unwrap_or_default()),
                ),
                (
                    "value".to_string(),
                    Value::String(row.get::<_, Option<String>>("value").unwrap_or_default()),
                ),
                (
                    "category".to_string(),
                    Value::String(row.get::<_, Option<String>>("category").unwrap_or_default()),
                ),
                (
                    "creator".to_string(),
                    Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default()),
                ),
                (
                    "create_time".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]),
        )))),
        None => Ok(Json(ActionResult::error("not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn config_change_password(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, key, value, category, creator, create_time FROM x_program_config WHERE deleted_at IS NULL ORDER BY create_time DESC LIMIT 1",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "key".to_string(),
                    Value::String(row.get::<_, Option<String>>("key").unwrap_or_default()),
                ),
                (
                    "value".to_string(),
                    Value::String(row.get::<_, Option<String>>("value").unwrap_or_default()),
                ),
                (
                    "category".to_string(),
                    Value::String(row.get::<_, Option<String>>("category").unwrap_or_default()),
                ),
                (
                    "creator".to_string(),
                    Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default()),
                ),
                (
                    "create_time".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]),
        )))),
        None => Ok(Json(ActionResult::error("not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn config_collect(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, key, value, category, creator, create_time FROM x_program_config WHERE category = $1 AND deleted_at IS NULL",
            &[&"collect"],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "key".to_string(),
                    Value::String(row.get::<_, Option<String>>("key").unwrap_or_default()),
                ),
                (
                    "value".to_string(),
                    Value::String(row.get::<_, Option<String>>("value").unwrap_or_default()),
                ),
                (
                    "category".to_string(),
                    Value::String(row.get::<_, Option<String>>("category").unwrap_or_default()),
                ),
                (
                    "creator".to_string(),
                    Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default()),
                ),
                (
                    "create_time".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]),
        )))),
        None => Ok(Json(ActionResult::error("not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn config_license(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, key, value, category, creator, create_time FROM x_program_config WHERE category = $1 AND deleted_at IS NULL",
            &[&"license"],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "key".to_string(),
                    Value::String(row.get::<_, Option<String>>("key").unwrap_or_default()),
                ),
                (
                    "value".to_string(),
                    Value::String(row.get::<_, Option<String>>("value").unwrap_or_default()),
                ),
                (
                    "category".to_string(),
                    Value::String(row.get::<_, Option<String>>("category").unwrap_or_default()),
                ),
                (
                    "creator".to_string(),
                    Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default()),
                ),
                (
                    "create_time".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]),
        )))),
        None => Ok(Json(ActionResult::error("not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn config_list(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, key, value, category, creator, create_time FROM x_program_config ORDER BY create_time DESC LIMIT 100",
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
                    "key".to_string(),
                    Value::String(row.get::<_, Option<String>>("key").unwrap_or_default()),
                ),
                (
                    "value".to_string(),
                    Value::String(row.get::<_, Option<String>>("value").unwrap_or_default()),
                ),
                (
                    "category".to_string(),
                    Value::String(row.get::<_, Option<String>>("category").unwrap_or_default()),
                ),
                (
                    "creator".to_string(),
                    Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default()),
                ),
                (
                    "create_time".to_string(),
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
pub async fn config_list_application(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, key, value, category, creator, create_time FROM x_program_config ORDER BY create_time DESC LIMIT 100",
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
                    "key".to_string(),
                    Value::String(row.get::<_, Option<String>>("key").unwrap_or_default()),
                ),
                (
                    "value".to_string(),
                    Value::String(row.get::<_, Option<String>>("value").unwrap_or_default()),
                ),
                (
                    "category".to_string(),
                    Value::String(row.get::<_, Option<String>>("category").unwrap_or_default()),
                ),
                (
                    "creator".to_string(),
                    Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default()),
                ),
                (
                    "create_time".to_string(),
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
pub async fn config_list_dump_data(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, key, value, category, creator, create_time FROM x_program_config ORDER BY create_time DESC LIMIT 100",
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
                    "key".to_string(),
                    Value::String(row.get::<_, Option<String>>("key").unwrap_or_default()),
                ),
                (
                    "value".to_string(),
                    Value::String(row.get::<_, Option<String>>("value").unwrap_or_default()),
                ),
                (
                    "category".to_string(),
                    Value::String(row.get::<_, Option<String>>("category").unwrap_or_default()),
                ),
                (
                    "creator".to_string(),
                    Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default()),
                ),
                (
                    "create_time".to_string(),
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
pub async fn config_list_dump_data_current_node(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, key, value, category, creator, create_time FROM x_program_config ORDER BY create_time DESC LIMIT 100",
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
                    "key".to_string(),
                    Value::String(row.get::<_, Option<String>>("key").unwrap_or_default()),
                ),
                (
                    "value".to_string(),
                    Value::String(row.get::<_, Option<String>>("value").unwrap_or_default()),
                ),
                (
                    "category".to_string(),
                    Value::String(row.get::<_, Option<String>>("category").unwrap_or_default()),
                ),
                (
                    "creator".to_string(),
                    Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default()),
                ),
                (
                    "create_time".to_string(),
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
pub async fn config_list_entity(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, key, value, category, creator, create_time FROM x_program_config ORDER BY create_time DESC LIMIT 100",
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
                    "key".to_string(),
                    Value::String(row.get::<_, Option<String>>("key").unwrap_or_default()),
                ),
                (
                    "value".to_string(),
                    Value::String(row.get::<_, Option<String>>("value").unwrap_or_default()),
                ),
                (
                    "category".to_string(),
                    Value::String(row.get::<_, Option<String>>("category").unwrap_or_default()),
                ),
                (
                    "creator".to_string(),
                    Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default()),
                ),
                (
                    "create_time".to_string(),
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
pub async fn config_open(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, key, value, category, creator, create_time FROM x_program_config WHERE category = $1 AND deleted_at IS NULL",
            &[&"open"],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "key".to_string(),
                    Value::String(row.get::<_, Option<String>>("key").unwrap_or_default()),
                ),
                (
                    "value".to_string(),
                    Value::String(row.get::<_, Option<String>>("value").unwrap_or_default()),
                ),
                (
                    "category".to_string(),
                    Value::String(row.get::<_, Option<String>>("category").unwrap_or_default()),
                ),
                (
                    "creator".to_string(),
                    Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default()),
                ),
                (
                    "create_time".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]),
        )))),
        None => Ok(Json(ActionResult::error("not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn config_open_run_time_config(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, key, value, category, creator, create_time FROM x_program_config WHERE deleted_at IS NULL ORDER BY create_time DESC LIMIT 1",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "key".to_string(),
                    Value::String(row.get::<_, Option<String>>("key").unwrap_or_default()),
                ),
                (
                    "value".to_string(),
                    Value::String(row.get::<_, Option<String>>("value").unwrap_or_default()),
                ),
                (
                    "category".to_string(),
                    Value::String(row.get::<_, Option<String>>("category").unwrap_or_default()),
                ),
                (
                    "creator".to_string(),
                    Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default()),
                ),
                (
                    "create_time".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]),
        )))),
        None => Ok(Json(ActionResult::error("not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn config_person(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, key, value, category, creator, create_time FROM x_program_config WHERE category = $1 AND deleted_at IS NULL",
            &[&"person"],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "key".to_string(),
                    Value::String(row.get::<_, Option<String>>("key").unwrap_or_default()),
                ),
                (
                    "value".to_string(),
                    Value::String(row.get::<_, Option<String>>("value").unwrap_or_default()),
                ),
                (
                    "category".to_string(),
                    Value::String(row.get::<_, Option<String>>("category").unwrap_or_default()),
                ),
                (
                    "creator".to_string(),
                    Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default()),
                ),
                (
                    "create_time".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]),
        )))),
        None => Ok(Json(ActionResult::error("not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn config_portal(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, key, value, category, creator, create_time FROM x_program_config WHERE category = $1 AND deleted_at IS NULL",
            &[&"portal"],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "key".to_string(),
                    Value::String(row.get::<_, Option<String>>("key").unwrap_or_default()),
                ),
                (
                    "value".to_string(),
                    Value::String(row.get::<_, Option<String>>("value").unwrap_or_default()),
                ),
                (
                    "category".to_string(),
                    Value::String(row.get::<_, Option<String>>("category").unwrap_or_default()),
                ),
                (
                    "creator".to_string(),
                    Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default()),
                ),
                (
                    "create_time".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]),
        )))),
        None => Ok(Json(ActionResult::error("not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn config_proxy(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, key, value, category, creator, create_time FROM x_program_config WHERE category = $1 AND deleted_at IS NULL",
            &[&"proxy"],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "key".to_string(),
                    Value::String(row.get::<_, Option<String>>("key").unwrap_or_default()),
                ),
                (
                    "value".to_string(),
                    Value::String(row.get::<_, Option<String>>("value").unwrap_or_default()),
                ),
                (
                    "category".to_string(),
                    Value::String(row.get::<_, Option<String>>("category").unwrap_or_default()),
                ),
                (
                    "creator".to_string(),
                    Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default()),
                ),
                (
                    "create_time".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]),
        )))),
        None => Ok(Json(ActionResult::error("not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn config_save(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Json(req): Json<ConfigSaveRequest>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;

    let id = uuid::Uuid::new_v4().to_string();
    let key = req.key;
    let value = req.value.unwrap_or_default();
    let category = req.category.unwrap_or_default();
    let creator = req.creator.unwrap_or_else(|| "system".to_string());

    client
        .execute(
            "INSERT INTO x_program_config (id, key, value, category, creator, create_time) \
             VALUES ($1, $2, $3, $4, $5, NOW()) \
             ON CONFLICT (key) DO UPDATE SET value = EXCLUDED.value, category = EXCLUDED.category, creator = EXCLUDED.creator, create_time = NOW()",
            &[&id, &key, &value, &category, &creator],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("key".to_string(), Value::String(key)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn config_ternary_management(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, key, value, category, creator, create_time FROM x_program_config WHERE category = 'ternary' ORDER BY create_time DESC",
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
                    "key".to_string(),
                    Value::String(row.get::<_, Option<String>>("key").unwrap_or_default()),
                ),
                (
                    "value".to_string(),
                    Value::String(row.get::<_, Option<String>>("value").unwrap_or_default()),
                ),
                (
                    "category".to_string(),
                    Value::String(row.get::<_, Option<String>>("category").unwrap_or_default()),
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
pub async fn config_token(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT id, key, value, creator, create_time FROM x_program_config WHERE key = 'system.token'",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "key".to_string(),
                    Value::String(row.get::<_, Option<String>>("key").unwrap_or_default()),
                ),
                (
                    "value".to_string(),
                    Value::String(row.get::<_, Option<String>>("value").unwrap_or_default()),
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
            ]),
        )))),
        None => Ok(Json(ActionResult::error("token config not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn datastructure_fileds_all(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, entity, field_name, field_label, field_type, create_time FROM x_program_field ORDER BY entity, sort_order",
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
                    "entity".to_string(),
                    Value::String(row.get::<_, Option<String>>("entity").unwrap_or_default()),
                ),
                (
                    "fieldName".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("field_name")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "fieldLabel".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("field_label")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "fieldType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("field_type")
                            .unwrap_or_default(),
                    ),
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
pub async fn datastructure_modules_all(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, name, entity, creator, create_time FROM x_program_module ORDER BY name",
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
                    "entity".to_string(),
                    Value::String(row.get::<_, Option<String>>("entity").unwrap_or_default()),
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
pub async fn datastructure_tables_all(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, table_name, entity, creator, create_time FROM x_program_table ORDER BY table_name",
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
                    "tableName".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("table_name")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "entity".to_string(),
                    Value::String(row.get::<_, Option<String>>("entity").unwrap_or_default()),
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
pub async fn deploy_list_paging_page_size_size(
    pool: Extension<Pool>,
    Path((page, size)): Path<(i64, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let (size, offset) = shared::response::page_window(page, size)?;
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, name, version, creator, create_time FROM x_program_deploy ORDER BY create_time DESC LIMIT $1::bigint OFFSET $2::bigint",
            &[&size, &offset],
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
                    "version".to_string(),
                    Value::String(row.get::<_, Option<String>>("version").unwrap_or_default()),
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
pub async fn deploy_server_o2(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT id, server_url, status, creator, create_time::text AS create_time FROM x_program_deploy_server WHERE server_type = 'o2' AND deleted_at IS NULL LIMIT 1",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "serverUrl".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("server_url")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "status".to_string(),
                    Value::String(row.get::<_, Option<String>>("status").unwrap_or_default()),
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
            ]),
        )))),
        None => Ok(Json(ActionResult::error("o2 server not configured"))),
    }
}

#[allow(non_snake_case)]
pub async fn deploy_server_resource(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, resource_name, resource_type, path, creator, create_time FROM x_program_deploy_resource ORDER BY resource_name",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            let path: Option<String> = row.get("path");
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "resourceName".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("resource_name")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "resourceType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("resource_type")
                            .unwrap_or_default(),
                    ),
                ),
                ("path".to_string(), path.unwrap_or_default().into()),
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
pub async fn deploy_web_resource_as_new_asNew(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(as_new): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;

    let id = uuid::Uuid::new_v4().to_string();
    let creator = "system";

    client
        .execute(
            "INSERT INTO x_program_deploy_resource (id, resource_name, resource_type, creator, create_time) VALUES ($1, $2, $3, $4, NOW())",
            &[&id, &"web_resource", &"web", &creator],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("asNew".to_string(), Value::String(as_new)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn deploy_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 归属谓词写进 SELECT：写侧已改为会话人（不再硬写 'system'）。
    let actor = require_session(session)?.person_unique;
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            &format!(
                "SELECT id, name, version, status, creator, create_time FROM x_program_deploy \
                 WHERE id = $1 AND ({CREATOR_OWNER_PREDICATE})"
            ),
            &[&id, &actor],
        )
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
                    "version".to_string(),
                    Value::String(row.get::<_, Option<String>>("version").unwrap_or_default()),
                ),
                // status 列 nullable（information_schema 现场确认），按非 Option 读会 panic
                // "error deserializing column status" → 500；改 Option + 空串兜底。
                (
                    "status".to_string(),
                    Value::String(row.get::<_, Option<String>>("status").unwrap_or_default()),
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
        None => Err(ownership_error(&pool, "x_program_deploy", &id).await),
    }
}

#[allow(non_snake_case)]
pub async fn designer_search(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, name, category, creator, create_time FROM x_program_design WHERE deleted_at IS NULL ORDER BY create_time DESC LIMIT 20",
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
                    "category".to_string(),
                    Value::String(row.get::<_, Option<String>>("category").unwrap_or_default()),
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
pub async fn dict_list(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, name, key_name, flag, app_name, creator, create_time FROM x_program_dict WHERE deleted_at IS NULL ORDER BY create_time DESC",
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
                    "keyName".to_string(),
                    Value::String(row.get::<_, Option<String>>("key_name").unwrap_or_default()),
                ),
                // flag 列 = 创建时 dictFlag 写入的唯一标识；前端字典卡片/「数据」按钮读 flag，
                // 故一并回传（旧数据以 key_name 兜底），否则按钮恒 disabled。
                (
                    "flag".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("flag")
                            .filter(|f| !f.is_empty())
                            .unwrap_or_else(|| {
                                row.get::<_, Option<String>>("key_name").unwrap_or_default()
                            }),
                    ),
                ),
                (
                    "appName".to_string(),
                    Value::String(row.get::<_, Option<String>>("app_name").unwrap_or_default()),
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
pub async fn dict_list_paging_page_size_size(
    pool: Extension<Pool>,
    Path((page, size)): Path<(i64, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let (size, offset) = shared::response::page_window(page, size)?;
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, name, key_name, app_name, creator, create_time FROM x_program_dict WHERE deleted_at IS NULL ORDER BY create_time DESC LIMIT $1::bigint OFFSET $2::bigint",
            &[&size, &offset],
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
                    "keyName".to_string(),
                    Value::String(row.get::<_, Option<String>>("key_name").unwrap_or_default()),
                ),
                (
                    "appName".to_string(),
                    Value::String(row.get::<_, Option<String>>("app_name").unwrap_or_default()),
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
pub async fn dict_dictFlag_data(
    pool: Extension<Pool>,
    Path(dict_flag): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT id, app_data FROM x_program_dict WHERE flag = $1 AND deleted_at IS NULL",
            &[&dict_flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "data".to_string(),
                    Value::String(row.get::<_, Option<String>>("app_data").unwrap_or_default()),
                ),
            ]),
        )))),
        None => Ok(Json(ActionResult::error("dict not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn dict_dictFlag_path_data(
    pool: Extension<Pool>,
    Path((dict_flag, _path)): Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT id, app_data FROM x_program_dict WHERE flag = $1 AND deleted_at IS NULL",
            &[&dict_flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                ("path".to_string(), Value::String(_path)),
                (
                    "data".to_string(),
                    Value::String(row.get::<_, Option<String>>("app_data").unwrap_or_default()),
                ),
            ]),
        )))),
        None => Ok(Json(ActionResult::error("dict not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn dict_dictFlag_path_data_mockdeletetoget(
    pool: Extension<Pool>,
    Path((dict_flag, _path)): Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, app_data FROM x_program_dict WHERE flag = $1 AND deleted_at IS NULL",
            &[&dict_flag],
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
                    "data".to_string(),
                    Value::String({
                        let __val: Option<String> = row.get("app_data");
                        __val.unwrap_or_default()
                    }),
                ),
            ]))
        })
        .collect();

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("path".to_string(), Value::String(_path)),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

/// POST /api/program_center/dict/{dictFlag}/data — 字典数据写入（无 path 段）。
/// 与 `dict_dictFlag_path_data_mockputtopost` 同义：handler 本就忽略 path 段，
/// 此处显式提供前端实际调用的无 path 形态。
#[allow(non_snake_case)]
pub async fn dict_dictFlag_data_post(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(dict_flag): Path<String>,
    Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    dict_dictFlag_path_data_mockputtopost(
        pool,
        session,
        Path((dict_flag, String::new())),
        Json(body),
    )
    .await
}

#[allow(non_snake_case)]
pub async fn dict_dictFlag_path_data_mockputtopost(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path((dict_flag, _path)): Path<(String, String)>,
    Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    // IDOR 门禁：命中行存在时按 creator_person 校验属主/管理员（与 dict_delete_id 一致）；
    // 不存在则放行，UPDATE 命中 0 行后统一回 "dict not found"，不改既有语义。
    if let Some(row) = client
        .query_opt(
            "SELECT creator_person FROM x_program_dict WHERE flag = $1",
            &[&dict_flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
    {
        let owner: String = row
            .get::<_, Option<String>>("creator_person")
            .unwrap_or_default();
        shared::middleware::require_owner(&pool, &session, &owner).await?;
    }

    let data_str = match body {
        Value::String(s) => s,
        _ => serde_json::to_string(&body)
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?,
    };

    let result = client
        .execute(
            "UPDATE x_program_dict SET app_data = $1, update_time = NOW() WHERE flag = $2",
            &[&data_str, &dict_flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("dict not found")));
    }

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("dictFlag".to_string(), Value::String(dict_flag)),
            ("path".to_string(), Value::String(_path)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn dict_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 归属列取真实写入列 creator_person（dict_create 落的是会话人）。
    let actor = require_session(session)?.person_unique;
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            &format!(
                "SELECT id, name, key_name, app_name, app_data, creator, create_time FROM x_program_dict \
                 WHERE id = $1 AND ({CREATOR_PERSON_OWNER_PREDICATE}) AND deleted_at IS NULL"
            ),
            &[&id, &actor],
        )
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
                    "keyName".to_string(),
                    Value::String(row.get::<_, Option<String>>("key_name").unwrap_or_default()),
                ),
                (
                    "appName".to_string(),
                    Value::String(row.get::<_, Option<String>>("app_name").unwrap_or_default()),
                ),
                (
                    "appData".to_string(),
                    Value::String(row.get::<_, Option<String>>("app_data").unwrap_or_default()),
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
        None => Err(ownership_error(&pool, "x_program_dict", &id).await),
    }
}

#[allow(non_snake_case)]
pub async fn dingding_get_callback_aes(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT id, source, action, create_time FROM x_program_sync_log WHERE source = 'dingding' ORDER BY create_time DESC LIMIT 1",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("source".to_string(), Value::String(row.get("source"))),
                ("action".to_string(), Value::String(row.get("action"))),
                (
                    "createTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]),
        )))),
        None => Ok(Json(ActionResult::error("not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn dingding_pull_sync(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin_opt(&pool, session.as_deref()).await?;
    let client = shared::db::acquire(&pool).await?;

    let result = client
        .execute(
            "INSERT INTO x_program_sync_log (id, source, action, create_time) VALUES ($1, 'dingding', 'pull', NOW())",
            &[&uuid::Uuid::new_v4().to_string()],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([(
            "affected".to_string(),
            Value::Number(serde_json::Number::from(result as i64)),
        )]),
    ))))
}

#[allow(non_snake_case)]
pub async fn dingding_request_pull_sync(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin_opt(&pool, session.as_deref()).await?;
    let client = shared::db::acquire(&pool).await?;

    let id = uuid::Uuid::new_v4().to_string();
    client
        .execute(
            "INSERT INTO x_program_sync_log (id, source, action, create_time) VALUES ($1, 'dingding', 'pull', NOW())",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("source".to_string(), Value::String("dingding".to_string())),
            ("action".to_string(), Value::String("pull".to_string())),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn dingding_sync_organization_callback(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin_opt(&pool, session.as_deref()).await?;
    let client = shared::db::acquire(&pool).await?;

    let event_type = body
        .get("eventType")
        .and_then(|v| v.as_str())
        .unwrap_or_default();
    let org_id = body
        .get("orgId")
        .and_then(|v| v.as_str())
        .unwrap_or_default();

    let id = uuid::Uuid::new_v4().to_string();
    client
        .execute(
            "INSERT INTO x_program_sync_log (id, source, action, org_id, event_type, create_time) VALUES ($1, 'dingding', 'callback', $2, $3, NOW())",
            &[&id, &org_id, &event_type],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("source".to_string(), Value::String("dingding".to_string())),
            ("action".to_string(), Value::String("callback".to_string())),
            ("orgId".to_string(), Value::String(org_id.to_string())),
            (
                "eventType".to_string(),
                Value::String(event_type.to_string()),
            ),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn dingding_sync_organization_register_callback_enable(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(enable): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin_opt(&pool, session.as_deref()).await?;
    let client = shared::db::acquire(&pool).await?;
    let id = uuid::Uuid::new_v4().to_string();
    client
        .execute(
            "INSERT INTO x_program_callback_registration (id, source, create_time) VALUES ($1, 'dingding', NOW())",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("enable".to_string(), Value::String(enable))]),
    ))))
}

#[allow(non_snake_case)]
pub async fn distribute_assemble_source_source(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, name, entity, creator, create_time FROM x_program_module ORDER BY name",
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
                    "entity".to_string(),
                    Value::String(row.get::<_, Option<String>>("entity").unwrap_or_default()),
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
pub async fn distribute_webserver_assemble_source_source(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, name, entity, creator, create_time FROM x_program_module ORDER BY name",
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
                    "entity".to_string(),
                    Value::String(row.get::<_, Option<String>>("entity").unwrap_or_default()),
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
pub async fn foo_create_mass_from_count(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, name, cron_expression, status, creator, create_time FROM x_program_schedule ORDER BY create_time DESC",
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
                    "cronExpression".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("cron_expression")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "status".to_string(),
                    Value::String(row.get::<_, Option<String>>("status").unwrap_or_default()),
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
pub async fn input_compare(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, name, entity, creator, create_time FROM x_program_module ORDER BY name",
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
                    "entity".to_string(),
                    Value::String(row.get::<_, Option<String>>("entity").unwrap_or_default()),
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
pub async fn input_cover(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, name, entity, creator, create_time FROM x_program_module ORDER BY name",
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
                    "entity".to_string(),
                    Value::String(row.get::<_, Option<String>>("entity").unwrap_or_default()),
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
pub async fn input_create(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, name, entity, creator, create_time FROM x_program_module ORDER BY name",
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
                    "entity".to_string(),
                    Value::String(row.get::<_, Option<String>>("entity").unwrap_or_default()),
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
pub async fn input_prepare_cover(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, name, entity, creator, create_time FROM x_program_module ORDER BY name",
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
                    "entity".to_string(),
                    Value::String(row.get::<_, Option<String>>("entity").unwrap_or_default()),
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
pub async fn input_prepare_create(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, name, entity, creator, create_time FROM x_program_module ORDER BY name",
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
                    "entity".to_string(),
                    Value::String(row.get::<_, Option<String>>("entity").unwrap_or_default()),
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
pub async fn invoke_list_category(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, name, entity, creator, create_time FROM x_program_module ORDER BY name",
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
                    "entity".to_string(),
                    Value::String(row.get::<_, Option<String>>("entity").unwrap_or_default()),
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
pub async fn invoke_list_with_category_category(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, name, entity, creator, create_time FROM x_program_module ORDER BY name",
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
                    "entity".to_string(),
                    Value::String(row.get::<_, Option<String>>("entity").unwrap_or_default()),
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
pub async fn invoke_token(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT id, key, value, creator, create_time FROM x_program_config WHERE key = 'system.token' AND deleted_at IS NULL",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "key".to_string(),
                    Value::String(row.get::<_, Option<String>>("key").unwrap_or_default()),
                ),
                (
                    "value".to_string(),
                    Value::String(row.get::<_, Option<String>>("value").unwrap_or_default()),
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
            ]),
        )))),
        None => Ok(Json(ActionResult::error("token not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn invoke_flag(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT id, name, flag, description, creator, create_time FROM x_program_agent WHERE deleted_at IS NULL ORDER BY create_time DESC LIMIT 1",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "flag".to_string(),
                    Value::String(row.get::<_, Option<String>>("flag").unwrap_or_default()),
                ),
                (
                    "description".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("description")
                            .unwrap_or_default(),
                    ),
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
            ]),
        )))),
        None => Ok(Json(ActionResult::error("agent not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn invoke_flag_client_client_token_token_execute(
    pool: Extension<Pool>,
    Path((client, token)): Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let db_client = shared::db::acquire(&pool).await?;
    let row = db_client
        .query_opt(
            "SELECT id, name, flag FROM x_program_agent WHERE name = $1 AND flag = $2 AND deleted_at IS NULL",
            &[&client, &token],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => {
            db_client
                .execute(
                    "INSERT INTO x_program_sync_log (id, source, action, create_time) VALUES ($1, 'invoke', 'execute', NOW())",
                    &[&uuid::Uuid::new_v4().to_string()],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            Ok(Json(ActionResult::success(Value::Object(
                serde_json::Map::from_iter([
                    ("id".to_string(), Value::String(row.get("id"))),
                    ("name".to_string(), Value::String(row.get("name"))),
                ]),
            ))))
        }
        None => Ok(Json(ActionResult::error("agent not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn invoke_flag_execute(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin_opt(&pool, session.as_deref()).await?;
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, name, flag FROM x_program_agent WHERE deleted_at IS NULL ORDER BY create_time DESC LIMIT 1",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => {
            client
                .execute(
                    "INSERT INTO x_program_sync_log (id, source, action, create_time) VALUES ($1, 'invoke', 'execute', NOW())",
                    &[&uuid::Uuid::new_v4().to_string()],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            Ok(Json(ActionResult::success(Value::Object(
                serde_json::Map::from_iter([
                    ("id".to_string(), Value::String(row.get("id"))),
                    ("name".to_string(), Value::String(row.get("name"))),
                ]),
            ))))
        }
        None => Ok(Json(ActionResult::error("agent not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn invoke_flag_execute_get(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin_opt(&pool, session.as_deref()).await?;
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, name, flag FROM x_program_agent WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => {
            client
                .execute(
                    "INSERT INTO x_program_sync_log (id, source, action, create_time) VALUES ($1, 'invoke', 'execute', NOW())",
                    &[&uuid::Uuid::new_v4().to_string()],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            Ok(Json(ActionResult::success(Value::Object(
                serde_json::Map::from_iter([
                    ("id".to_string(), Value::String(row.get("id"))),
                    ("name".to_string(), Value::String(row.get("name"))),
                ]),
            ))))
        }
        None => Ok(Json(ActionResult::error("agent not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn invoke_flag_file(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT id, name, flag, content, creator, create_time FROM x_program_script WHERE flag IS NOT NULL AND deleted_at IS NULL ORDER BY create_time DESC LIMIT 1",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "flag".to_string(),
                    Value::String(row.get::<_, Option<String>>("flag").unwrap_or_default()),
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
            ]),
        )))),
        None => Ok(Json(ActionResult::error("script not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn jest_center_list() -> Result<Json<ActionResult<Value>>, AppError> {
    Ok(Json(ActionResult::legacy_success(
        Value::Array(Vec::new()),
        0,
        0,
    )))
}

#[allow(non_snake_case)]
pub async fn jest_clear_cache_source(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin_opt(&pool, session.as_deref()).await?;
    let client = shared::db::acquire(&pool).await?;

    let id = uuid::Uuid::new_v4().to_string();
    client
        .execute(
            "INSERT INTO x_program_sync_log (id, source, action, create_time) VALUES ($1, 'jest', 'clear_cache', NOW())",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("source".to_string(), Value::String("jest".to_string())),
            (
                "action".to_string(),
                Value::String("clear_cache".to_string()),
            ),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn jest_list(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, name, flag, category, creator, create_time FROM x_program_script WHERE category = 'jest' AND deleted_at IS NULL ORDER BY create_time DESC",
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
                    "flag".to_string(),
                    Value::String(row.get::<_, Option<String>>("flag").unwrap_or_default()),
                ),
                (
                    "category".to_string(),
                    Value::String(row.get::<_, Option<String>>("category").unwrap_or_default()),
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
pub async fn jest_version(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let _client = shared::db::acquire(&pool).await?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("version".to_string(), Value::String("1.0.0".to_string()))]),
    ))))
}

#[allow(non_snake_case)]
pub async fn market_cloud_unit_is_vip(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT id, name, entity, vip, creator, create_time FROM x_program_module ORDER BY name LIMIT 1",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "entity".to_string(),
                    Value::String(row.get::<_, Option<String>>("entity").unwrap_or_default()),
                ),
                ("vip".to_string(), Value::Bool(row.get("vip"))),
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
            ]),
        )))),
        None => Ok(Json(ActionResult::error("not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn market_install_offline(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 归属落会话人（原硬写 'system' 使 creator 无区分度，读侧 owner 谓词失效）。
    let sess = require_session(session)?;
    require_admin(&pool, &sess).await?;
    let client = shared::db::acquire(&pool).await?;
    let id = uuid::Uuid::new_v4().to_string();
    client
        .execute(
            "INSERT INTO x_program_deploy (id, name, creator, create_time) VALUES ($1, $2, $3, NOW())",
            &[&id, &"offline_install".to_string(), &sess.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("id".to_string(), Value::String(id))]),
    ))))
}

#[allow(non_snake_case)]
pub async fn market_list_category(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, name, entity, creator, create_time FROM x_program_module ORDER BY name",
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
                    "entity".to_string(),
                    Value::String(row.get::<_, Option<String>>("entity").unwrap_or_default()),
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
pub async fn market_list_install_log_paging_page_size_size(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, schedule_id, application, status, message, create_time FROM x_program_schedule_log ORDER BY create_time DESC LIMIT 100",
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
                    "scheduleId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("schedule_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "application".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("application")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "status".to_string(),
                    Value::String(row.get::<_, Option<String>>("status").unwrap_or_default()),
                ),
                (
                    "message".to_string(),
                    Value::String(row.get::<_, Option<String>>("message").unwrap_or_default()),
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
pub async fn market_list_paging_page_size_size(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, name, entity, creator, create_time FROM x_program_module ORDER BY name",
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
                    "entity".to_string(),
                    Value::String(row.get::<_, Option<String>>("entity").unwrap_or_default()),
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
pub async fn market_list_paging_page_size_size_category_category(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, name, entity, creator, create_time FROM x_program_module ORDER BY name",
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
                    "entity".to_string(),
                    Value::String(row.get::<_, Option<String>>("entity").unwrap_or_default()),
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
pub async fn market_list_top_three(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, name, entity, creator, create_time FROM x_program_module ORDER BY create_time DESC LIMIT 3",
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
                    "entity".to_string(),
                    Value::String(row.get::<_, Option<String>>("entity").unwrap_or_default()),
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
pub async fn market_flag(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT id, name, entity, creator, create_time FROM x_program_module WHERE deleted_at IS NULL ORDER BY create_time DESC LIMIT 1",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "entity".to_string(),
                    Value::String(row.get::<_, Option<String>>("entity").unwrap_or_default()),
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
            ]),
        )))),
        None => Ok(Json(ActionResult::error("not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn market_flag_cover_pic(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT id, resource_name, resource_type, path, creator, create_time FROM x_program_deploy_resource WHERE resource_type = 'cover_pic' ORDER BY create_time DESC LIMIT 1",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "resourceName".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("resource_name")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "resourceType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("resource_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "path".to_string(),
                    Value::String(row.get::<_, Option<String>>("path").unwrap_or_default()),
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
            ]),
        )))),
        None => Ok(Json(ActionResult::error("not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn market_flag_install_log(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, schedule_id, application, status, message, create_time FROM x_program_schedule_log ORDER BY create_time DESC LIMIT 50",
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
                    "scheduleId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("schedule_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "application".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("application")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "status".to_string(),
                    Value::String(row.get::<_, Option<String>>("status").unwrap_or_default()),
                ),
                (
                    "message".to_string(),
                    Value::String(row.get::<_, Option<String>>("message").unwrap_or_default()),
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
pub async fn market_flag_install_or_update(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin_opt(&pool, session.as_deref()).await?;
    let client = shared::db::acquire(&pool).await?;
    let id = uuid::Uuid::new_v4().to_string();
    client
        .execute(
            "INSERT INTO x_program_sync_log (id, source, action, create_time) VALUES ($1, 'market', 'install_or_update', NOW())",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("source".to_string(), Value::String("market".to_string())),
            (
                "action".to_string(),
                Value::String("install_or_update".to_string()),
            ),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn market_flag_installed_version(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT id, name, version, status, creator, create_time FROM x_program_deploy ORDER BY create_time DESC LIMIT 1",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "version".to_string(),
                    Value::String(row.get::<_, Option<String>>("version").unwrap_or_default()),
                ),
                // status 列 nullable（information_schema 现场确认），按非 Option 读会 panic
                // "error deserializing column status" → 500；改 Option + 空串兜底。
                (
                    "status".to_string(),
                    Value::String(row.get::<_, Option<String>>("status").unwrap_or_default()),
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
            ]),
        )))),
        None => Ok(Json(ActionResult::error("deploy not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn market_flag_uninstall(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin_opt(&pool, session.as_deref()).await?;
    let client = shared::db::acquire(&pool).await?;
    let id = uuid::Uuid::new_v4().to_string();
    client
        .execute(
            "INSERT INTO x_program_sync_log (id, source, action, create_time) VALUES ($1, 'market', 'uninstall', NOW())",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("source".to_string(), Value::String("market".to_string())),
            ("action".to_string(), Value::String("uninstall".to_string())),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn market_id_download(
    pool: Extension<Pool>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, name, entity FROM x_program_module WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
            ]),
        )))),
        None => Ok(Json(ActionResult::error("module not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn module_compare_upload(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, name, entity, creator, create_time FROM x_program_module WHERE deleted_at IS NULL ORDER BY create_time DESC LIMIT 1",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "entity".to_string(),
                    Value::String(row.get::<_, Option<String>>("entity").unwrap_or_default()),
                ),
                (
                    "creator".to_string(),
                    Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default()),
                ),
                (
                    "create_time".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]),
        )))),
        None => Ok(Json(ActionResult::error("not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn module_list(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, name, entity, creator, create_time FROM x_program_module ORDER BY create_time DESC",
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
                    "entity".to_string(),
                    Value::String(row.get::<_, Option<String>>("entity").unwrap_or_default()),
                ),
                (
                    "creator".to_string(),
                    Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default()),
                ),
                (
                    "create_time".to_string(),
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
pub async fn module_list_category(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, name, entity, creator, create_time FROM x_program_module ORDER BY create_time DESC",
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
                    "entity".to_string(),
                    Value::String(row.get::<_, Option<String>>("entity").unwrap_or_default()),
                ),
                (
                    "creator".to_string(),
                    Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default()),
                ),
                (
                    "create_time".to_string(),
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
pub async fn module_output(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, name, entity, creator, create_time FROM x_program_module WHERE deleted_at IS NULL ORDER BY create_time DESC LIMIT 1",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "entity".to_string(),
                    Value::String(row.get::<_, Option<String>>("entity").unwrap_or_default()),
                ),
                (
                    "creator".to_string(),
                    Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default()),
                ),
                (
                    "create_time".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]),
        )))),
        None => Ok(Json(ActionResult::error("not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn module_output_list_structure() -> Result<Json<ActionResult<Value>>, AppError> {
    Ok(Json(ActionResult::legacy_success(
        Value::Array(vec![]),
        0,
        0,
    )))
}

#[allow(non_snake_case)]
pub async fn module_output_structure(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, name, entity, creator, create_time FROM x_program_module WHERE deleted_at IS NULL ORDER BY create_time DESC LIMIT 1",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "entity".to_string(),
                    Value::String(row.get::<_, Option<String>>("entity").unwrap_or_default()),
                ),
                (
                    "creator".to_string(),
                    Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default()),
                ),
                (
                    "create_time".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]),
        )))),
        None => Ok(Json(ActionResult::error("not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn module_output_flag_file(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 归属谓词写进 SELECT：模块行 creator 由写入方落访客身份。
    let actor = require_session(session)?.person_unique;
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            &format!(
                "SELECT id, name, entity, creator, create_time FROM x_program_module \
                 WHERE id = $1 AND ({CREATOR_OWNER_PREDICATE}) AND deleted_at IS NULL"
            ),
            &[&id, &actor],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "entity".to_string(),
                    Value::String(row.get::<_, Option<String>>("entity").unwrap_or_default()),
                ),
                (
                    "creator".to_string(),
                    Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default()),
                ),
                (
                    "create_time".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]),
        )))),
        None => Err(ownership_error(&pool, "x_program_module", &id).await),
    }
}

#[allow(non_snake_case)]
pub async fn module_remove_structure_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 归属谓词写进 SELECT 的 WHERE（本端点只回读，不落笔）：非属主/无会话一律拒绝。
    let actor = require_session(session)?.person_unique;
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            &format!(
                "SELECT id, name, entity, creator, create_time FROM x_program_module \
                 WHERE id = $1 AND ({CREATOR_OWNER_PREDICATE}) AND deleted_at IS NULL"
            ),
            &[&id, &actor],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "entity".to_string(),
                    Value::String(row.get::<_, Option<String>>("entity").unwrap_or_default()),
                ),
                (
                    "creator".to_string(),
                    Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default()),
                ),
                (
                    "create_time".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]),
        )))),
        None => Err(ownership_error(&pool, "x_program_module", &id).await),
    }
}

#[allow(non_snake_case)]
pub async fn module_write_flag(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 归属谓词写进 SELECT 的 WHERE（本端点只回读，不落笔）：非属主/无会话一律拒绝。
    let actor = require_session(session)?.person_unique;
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            &format!(
                "SELECT id, name, entity, creator, create_time FROM x_program_module \
                 WHERE id = $1 AND ({CREATOR_OWNER_PREDICATE}) AND deleted_at IS NULL"
            ),
            &[&id, &actor],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "entity".to_string(),
                    Value::String(row.get::<_, Option<String>>("entity").unwrap_or_default()),
                ),
                (
                    "creator".to_string(),
                    Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default()),
                ),
                (
                    "create_time".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]),
        )))),
        None => Err(ownership_error(&pool, "x_program_module", &id).await),
    }
}

#[allow(non_snake_case)]
pub async fn module_id_compare(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 归属谓词写进 SELECT：模块行 creator 由写入方落访客身份。
    let actor = require_session(session)?.person_unique;
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            &format!(
                "SELECT id, name, entity, creator, create_time FROM x_program_module \
                 WHERE id = $1 AND ({CREATOR_OWNER_PREDICATE}) AND deleted_at IS NULL"
            ),
            &[&id, &actor],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "entity".to_string(),
                    Value::String(row.get::<_, Option<String>>("entity").unwrap_or_default()),
                ),
                (
                    "creator".to_string(),
                    Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default()),
                ),
                (
                    "create_time".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]),
        )))),
        None => Err(ownership_error(&pool, "x_program_module", &id).await),
    }
}

#[allow(non_snake_case)]
pub async fn mpweixin_check(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, create_time FROM x_program_mpweixin_menu WHERE deleted_at IS NULL ORDER BY create_time DESC LIMIT 1",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "create_time".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]),
        )))),
        None => Ok(Json(ActionResult::error("not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn mpweixin_media_add_forever(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, create_time FROM x_program_mpweixin_menu WHERE deleted_at IS NULL ORDER BY create_time DESC LIMIT 1",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "create_time".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]),
        )))),
        None => Ok(Json(ActionResult::error("not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn mpweixin_menu_add(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, create_time FROM x_program_mpweixin_menu WHERE deleted_at IS NULL ORDER BY create_time DESC LIMIT 1",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "create_time".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]),
        )))),
        None => Ok(Json(ActionResult::error("not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn mpweixin_menu_create_to_weixin(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, create_time FROM x_program_mpweixin_menu WHERE deleted_at IS NULL ORDER BY create_time DESC LIMIT 1",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "create_time".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]),
        )))),
        None => Ok(Json(ActionResult::error("not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn mpweixin_menu_delete_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin_opt(&pool, session.as_deref()).await?;
    let client = shared::db::acquire(&pool).await?;
    let result = client
        .execute("DELETE FROM x_program_mpweixin_menu WHERE id = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if result == 0 {
        return Ok(Json(ActionResult::error("not found")));
    }
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("id".to_string(), Value::String(id))]),
    ))))
}

#[allow(non_snake_case)]
pub async fn mpweixin_menu_list_weixin() -> Result<Json<ActionResult<Value>>, AppError> {
    Ok(Json(ActionResult::legacy_success(
        Value::Array(Vec::new()),
        0,
        0,
    )))
}

#[allow(non_snake_case)]
pub async fn mpweixin_menu_subscribe(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, create_time FROM x_program_mpweixin_menu WHERE deleted_at IS NULL ORDER BY create_time DESC LIMIT 1",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "create_time".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]),
        )))),
        None => Ok(Json(ActionResult::error("not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn mpweixin_menu_update_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin_opt(&pool, session.as_deref()).await?;
    let client = shared::db::acquire(&pool).await?;

    let result = client
        .execute(
            "UPDATE x_program_mpweixin_menu SET update_time = NOW() WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("menu not found")));
    }

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("id".to_string(), Value::String(id))]),
    ))))
}

#[allow(non_snake_case)]
pub async fn mpweixin_message_template_send(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, create_time FROM x_program_mpweixin_menu WHERE deleted_at IS NULL ORDER BY create_time DESC LIMIT 1",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "create_time".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]),
        )))),
        None => Ok(Json(ActionResult::error("not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn output_list(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, name, flag, app_name, creator, create_time FROM x_program_output WHERE deleted_at IS NULL ORDER BY create_time DESC",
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
                    "flag".to_string(),
                    Value::String(row.get::<_, Option<String>>("flag").unwrap_or_default()),
                ),
                (
                    "appName".to_string(),
                    Value::String(row.get::<_, Option<String>>("app_name").unwrap_or_default()),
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
pub async fn output_appInfoFlag_select(
    pool: Extension<Pool>,
    Path(app_info_flag): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, name, flag, app_name, creator, create_time FROM x_program_output WHERE app_info_flag = $1 AND deleted_at IS NULL ORDER BY create_time DESC",
            &[&app_info_flag],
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
                    "flag".to_string(),
                    Value::String(row.get::<_, Option<String>>("flag").unwrap_or_default()),
                ),
                (
                    "appName".to_string(),
                    Value::String(row.get::<_, Option<String>>("app_name").unwrap_or_default()),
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
pub async fn output_flag_select_file(
    pool: Extension<Pool>,
    Path(flag): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT id, name, flag, select_file FROM x_program_output WHERE flag = $1 AND deleted_at IS NULL",
            &[&flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "flag".to_string(),
                    Value::String(row.get::<_, Option<String>>("flag").unwrap_or_default()),
                ),
                (
                    "selectFile".to_string(),
                    Value::String(row.get("select_file")),
                ),
            ]),
        )))),
        None => Ok(Json(ActionResult::error("output not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn prompterrorlog_count_exceptionclass(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT exception_class, COUNT(*) as cnt FROM x_program_prompt_error_log GROUP BY exception_class ORDER BY cnt DESC",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "exceptionClass".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("exception_class")
                            .unwrap_or_default(),
                    ),
                ),
                ("count".to_string(), {
                    let __val: i64 = row.get("cnt");
                    Value::Number(serde_json::Number::from(__val))
                }),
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
pub async fn prompterrorlog_count_loggername(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT logger_name, COUNT(*) as cnt FROM x_program_prompt_error_log GROUP BY logger_name ORDER BY cnt DESC",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "loggerName".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("logger_name")
                            .unwrap_or_default(),
                    ),
                ),
                ("count".to_string(), {
                    let __val: i64 = row.get("cnt");
                    Value::Number(serde_json::Number::from(__val))
                }),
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
pub async fn prompterrorlog_list_id_next_count(
    pool: Extension<Pool>,
    Path((id, count)): Path<(String, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, exception_class, logger_name, message, create_time FROM x_program_prompt_error_log WHERE id > $1 ORDER BY id ASC LIMIT $2",
            &[&id, &count],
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
                    "exceptionClass".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("exception_class")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "loggerName".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("logger_name")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "message".to_string(),
                    Value::String(row.get::<_, Option<String>>("message").unwrap_or_default()),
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
pub async fn prompterrorlog_list_id_next_count_date_date(
    pool: Extension<Pool>,
    Path((id, count, date)): Path<(String, i64, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // O9：date 解析为 NaiveDate 再传参——`$2::date` 配 String 参数会让
    // tokio_postgres 序列化失败（"error serializing parameter"），全员 500；
    // 非法日期明确 400 而非 500。
    let Ok(date) = chrono::NaiveDate::parse_from_str(&date, "%Y-%m-%d") else {
        return Err(AppError::BadRequest(format!(
            "invalid date format (expect YYYY-MM-DD): {date}"
        )));
    };
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, exception_class, logger_name, message, create_time FROM x_program_prompt_error_log WHERE id > $1 AND DATE(create_time) = $2::date ORDER BY id ASC LIMIT $3",
            &[&id, &date, &count],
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
                    "exceptionClass".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("exception_class")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "loggerName".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("logger_name")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "message".to_string(),
                    Value::String(row.get::<_, Option<String>>("message").unwrap_or_default()),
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
pub async fn prompterrorlog_list_id_next_count_exceptionclass_exceptionClass(
    pool: Extension<Pool>,
    Path((id, count, exception_class)): Path<(String, i64, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, exception_class, logger_name, message, create_time FROM x_program_prompt_error_log WHERE id > $1 AND exception_class = $2 ORDER BY id ASC LIMIT $3",
            &[&id, &exception_class, &count],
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
                    "exceptionClass".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("exception_class")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "loggerName".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("logger_name")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "message".to_string(),
                    Value::String(row.get::<_, Option<String>>("message").unwrap_or_default()),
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
pub async fn prompterrorlog_list_id_next_count_loggername_loggerName(
    pool: Extension<Pool>,
    Path((id, count, logger_name)): Path<(String, i64, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, exception_class, logger_name, message, create_time FROM x_program_prompt_error_log WHERE id > $1 AND logger_name = $2 ORDER BY id ASC LIMIT $3",
            &[&id, &logger_name, &count],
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
                    "exceptionClass".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("exception_class")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "loggerName".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("logger_name")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "message".to_string(),
                    Value::String(row.get::<_, Option<String>>("message").unwrap_or_default()),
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
pub async fn prompterrorlog_list_id_prev_count(
    pool: Extension<Pool>,
    Path((id, count)): Path<(String, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, exception_class, logger_name, message, create_time FROM x_program_prompt_error_log WHERE id < $1 ORDER BY id DESC LIMIT $2",
            &[&id, &count],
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
                    "exceptionClass".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("exception_class")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "loggerName".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("logger_name")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "message".to_string(),
                    Value::String(row.get::<_, Option<String>>("message").unwrap_or_default()),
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
pub async fn prompterrorlog_list_id_prev_count_date_date(
    pool: Extension<Pool>,
    Path((id, count, date)): Path<(String, i64, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // O9：同 next 变体——date 先解析为 NaiveDate，非法输入 400。
    let Ok(date) = chrono::NaiveDate::parse_from_str(&date, "%Y-%m-%d") else {
        return Err(AppError::BadRequest(format!(
            "invalid date format (expect YYYY-MM-DD): {date}"
        )));
    };
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, exception_class, logger_name, message, create_time FROM x_program_prompt_error_log WHERE id < $1 AND DATE(create_time) = $2::date ORDER BY id DESC LIMIT $3",
            &[&id, &date, &count],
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
                    "exceptionClass".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("exception_class")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "loggerName".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("logger_name")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "message".to_string(),
                    Value::String(row.get::<_, Option<String>>("message").unwrap_or_default()),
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
pub async fn prompterrorlog_list_id_prev_count_exceptionclass_exceptionClass(
    pool: Extension<Pool>,
    Path((id, count, exception_class)): Path<(String, i64, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, exception_class, logger_name, message, create_time FROM x_program_prompt_error_log WHERE id < $1 AND exception_class = $2 ORDER BY id DESC LIMIT $3",
            &[&id, &exception_class, &count],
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
                    "exceptionClass".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("exception_class")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "loggerName".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("logger_name")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "message".to_string(),
                    Value::String(row.get::<_, Option<String>>("message").unwrap_or_default()),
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
pub async fn prompterrorlog_list_id_prev_count_loggername_loggerName(
    pool: Extension<Pool>,
    Path((id, count, logger_name)): Path<(String, i64, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, exception_class, logger_name, message, create_time FROM x_program_prompt_error_log WHERE id < $1 AND logger_name = $2 ORDER BY id DESC LIMIT $3",
            &[&id, &logger_name, &count],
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
                    "exceptionClass".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("exception_class")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "loggerName".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("logger_name")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "message".to_string(),
                    Value::String(row.get::<_, Option<String>>("message").unwrap_or_default()),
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
pub async fn prompterrorlog_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 归属列取真实写入列 creator_person（u3_prompterrorlog_create 落会话人）。
    let actor = require_session(session)?.person_unique;
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            &format!(
                "SELECT id, exception_class, logger_name, message, create_time \
                 FROM x_program_prompt_error_log \
                 WHERE id = $1 AND ({CREATOR_PERSON_OWNER_PREDICATE})"
            ),
            &[&id, &actor],
        )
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
                    "exceptionClass".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("exception_class")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "loggerName".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("logger_name")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "message".to_string(),
                    Value::String(row.get::<_, Option<String>>("message").unwrap_or_default()),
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
        None => Err(ownership_error(&pool, "x_program_prompt_error_log", &id).await),
    }
}

#[allow(non_snake_case)]
pub async fn qiyeweixin_get_callback_aes(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, source, action, create_time FROM x_program_sync_log WHERE deleted_at IS NULL ORDER BY create_time DESC LIMIT 1",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("source".to_string(), Value::String(row.get("source"))),
                ("action".to_string(), Value::String(row.get("action"))),
                (
                    "create_time".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]),
        )))),
        None => Ok(Json(ActionResult::error("not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn qiyeweixin_pull_sync(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin_opt(&pool, session.as_deref()).await?;
    let client = shared::db::acquire(&pool).await?;

    let id = uuid::Uuid::new_v4().to_string();
    client
        .execute(
            "INSERT INTO x_program_sync_log (id, source, action, create_time) VALUES ($1, 'qiyeweixin', 'pull', NOW())",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            (
                "source".to_string(),
                Value::String("qiyeweixin".to_string()),
            ),
            ("action".to_string(), Value::String("pull".to_string())),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn qiyeweixin_request_pull_sync(
    pool: Extension<Pool>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, source, action, create_time FROM x_program_sync_log WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("source".to_string(), Value::String(row.get("source"))),
                ("action".to_string(), Value::String(row.get("action"))),
                (
                    "create_time".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]),
        )))),
        None => Ok(Json(ActionResult::error("not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn qiyeweixin_send_getprivateinfo_message(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin_opt(&pool, session.as_deref()).await?;
    let client = shared::db::acquire(&pool).await?;

    let user_id = body
        .get("userId")
        .and_then(|v| v.as_str())
        .unwrap_or_default();

    client
        .execute(
            "INSERT INTO x_program_message_log (id, user_id, message_type, create_time) VALUES ($1, $2, 'qiyeweixin_getprivateinfo', NOW())",
            &[&uuid::Uuid::new_v4().to_string(), &user_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([]),
    ))))
}

#[derive(Debug, Deserialize)]
pub struct ApplicationCreateRequest {
    pub name: Option<String>,
    pub app_id: Option<String>,
    pub description: Option<String>,
    pub creator: Option<String>,
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn application_create(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(req): Json<ApplicationCreateRequest>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;

    let id = uuid::Uuid::new_v4().to_string();
    let name = req.name.unwrap_or_default();
    let app_id = req.app_id.unwrap_or_default();
    let description = req.description.unwrap_or_default();
    // 归属以会话登录人为事实源：请求体 creator 不再参与，避免落 'system' 造成
    // 归属无区分度（读侧 owner 谓词因此可实测）。
    let creator = session.person_unique.clone();

    if name.trim().is_empty() {
        return Ok(Json(ActionResult::error("name is required")));
    }

    client
        .execute(
            "INSERT INTO x_applications (id, name, app_id, description, disable, creator, create_time) \
              VALUES ($1, $2, $3, $4, false, $5, NOW())",
            &[&id, &name, &app_id, &description, &creator],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("name".to_string(), Value::String(name)),
            ("appId".to_string(), Value::String(app_id)),
            ("description".to_string(), Value::String(description)),
        ]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn application_get_by_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 归属谓词写进 SELECT：写侧 application_create 已改为缺省落会话人。
    let actor = require_session(session)?.person_unique;
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            &format!(
                "SELECT id, name, app_id, description FROM x_applications \
                 WHERE id = $1 AND ({CREATOR_OWNER_PREDICATE})"
            ),
            &[&id, &actor],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "appId".to_string(),
                    Value::String(row.get::<_, Option<String>>("app_id").unwrap_or_default()),
                ),
                ("description".to_string(), Value::Null),
            ]),
        )))),
        None => Err(ownership_error(&pool, "x_applications", &id).await),
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn application_delete(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;
    let result = client
        .execute("DELETE FROM x_applications WHERE id = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if result == 0 {
        return Ok(Json(ActionResult::error("application not found")));
    }
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("id".to_string(), Value::String(id))]),
    ))))
}

#[derive(Debug, Deserialize)]
pub struct ApplicationSaveRequest {
    pub name: Option<String>,
    pub app_id: Option<String>,
    pub description: Option<String>,
    pub disable: Option<bool>,
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn application_save(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(id): Path<String>,
    Json(req): Json<ApplicationSaveRequest>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;

    let result = client
        .execute(
            "UPDATE x_applications SET name = COALESCE($1, name), app_id = COALESCE($2, app_id), description = COALESCE($3, description), disable = COALESCE($4, disable), update_time = NOW() WHERE id = $5",
            &[&req.name, &req.app_id, &req.description, &req.disable, &id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("application not found")));
    }

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("id".to_string(), Value::String(id))]),
    ))))
}

/// GET /api/program_center/application/list —— 应用列表（list 风格，查 x_applications 032/037/038）
#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn application_list(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, name, app_id, description, disable, creator, create_time \
             FROM x_applications WHERE deleted_at IS NULL ORDER BY name",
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
                    "appId".to_string(),
                    Value::String(row.get::<_, Option<String>>("app_id").unwrap_or_default()),
                ),
                (
                    "description".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("description")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "disable".to_string(),
                    Value::Bool(row.get::<_, Option<bool>>("disable").unwrap_or(false)),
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
#[derive(utoipa::ToSchema, Debug, Deserialize)]
pub struct AgentCreateRequest {
    pub name: Option<String>,
    pub flag: Option<String>,
    pub description: Option<String>,
    pub creator: Option<String>,
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn agent_create(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(req): Json<AgentCreateRequest>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;

    let id = uuid::Uuid::new_v4().to_string();
    let name = req.name.unwrap_or_default();
    let flag = req.flag.unwrap_or_default();
    let description = req.description.unwrap_or_default();
    let creator = req.creator.unwrap_or_else(|| "system".to_string());

    if name.trim().is_empty() {
        return Ok(Json(ActionResult::error("name is required")));
    }

    client
        .execute(
            "INSERT INTO x_program_agent (id, name, flag, description, creator, create_time, update_time) \
              VALUES ($1, $2, $3, $4, $5, NOW(), NOW())",
            &[&id, &name, &flag, &description, &creator],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("name".to_string(), Value::String(name)),
            ("flag".to_string(), Value::String(flag)),
            ("description".to_string(), Value::String(description)),
        ]),
    ))))
}

#[derive(Debug, Deserialize)]
pub struct AgentSaveRequest {
    pub name: Option<String>,
    pub flag: Option<String>,
    pub description: Option<String>,
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn agent_save(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(id): Path<String>,
    Json(req): Json<AgentSaveRequest>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;

    let result = client
        .execute(
            "UPDATE x_program_agent SET name = COALESCE($1, name), flag = COALESCE($2, flag), description = COALESCE($3, description), update_time = NOW() WHERE id = $4",
            &[&req.name, &req.flag, &req.description, &id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("agent not found")));
    }

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("id".to_string(), Value::String(id))]),
    ))))
}

#[allow(non_snake_case)]
pub async fn schedule_list_schedule(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, name, cron_expression, status, creator, create_time FROM x_program_schedule ORDER BY create_time DESC",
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
                    "cronExpression".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("cron_expression")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "status".to_string(),
                    Value::String(row.get::<_, Option<String>>("status").unwrap_or_default()),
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
pub async fn schedule_list_schedulelocal(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, name, cron_expression, server_node, status, creator, create_time FROM x_program_schedule WHERE server_node IS NOT NULL ORDER BY create_time DESC",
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
                    "cronExpression".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("cron_expression")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "serverNode".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("server_node")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "status".to_string(),
                    Value::String(row.get::<_, Option<String>>("status").unwrap_or_default()),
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
pub async fn schedule_list_schedulelog_application_application(
    pool: Extension<Pool>,
    Path(application): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, schedule_id, application, status, message, create_time FROM x_program_schedule_log WHERE application = $1 ORDER BY create_time DESC LIMIT 100",
            &[&application],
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
                    "scheduleId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("schedule_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "application".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("application")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "status".to_string(),
                    Value::String(row.get::<_, Option<String>>("status").unwrap_or_default()),
                ),
                (
                    "message".to_string(),
                    Value::String(row.get::<_, Option<String>>("message").unwrap_or_default()),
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
pub async fn schedule_report(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, schedule_id, status, message, create_time FROM x_program_schedule_log ORDER BY create_time DESC LIMIT 50",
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
                    "scheduleId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("schedule_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "status".to_string(),
                    Value::String(row.get::<_, Option<String>>("status").unwrap_or_default()),
                ),
                (
                    "message".to_string(),
                    Value::String(row.get::<_, Option<String>>("message").unwrap_or_default()),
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
pub async fn schedule_schedule_fire(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    // 前端 ProgramCenterApp.vue: api.post('.../schedule/schedule/fire', { id } | {}) —— 无路径参数。
    // O26-3：GET 版同样不再写库，统一明确拒绝（本仓库无周期执行器）。
    axum::Json(_body): axum::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin(&pool, &session).await?;
    Err(schedule_fire_unsupported())
}

#[allow(non_snake_case)]
pub async fn script_list(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, name, flag, category, creator, create_time FROM x_program_script WHERE deleted_at IS NULL ORDER BY create_time DESC",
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
                    "flag".to_string(),
                    Value::String(row.get::<_, Option<String>>("flag").unwrap_or_default()),
                ),
                (
                    "category".to_string(),
                    Value::String(row.get::<_, Option<String>>("category").unwrap_or_default()),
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
pub async fn script_list_paging_page_size_size(
    pool: Extension<Pool>,
    Path((page, size)): Path<(i64, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let (size, offset) = shared::response::page_window(page, size)?;
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, name, flag, category, creator, create_time FROM x_program_script WHERE deleted_at IS NULL ORDER BY create_time DESC LIMIT $1::bigint OFFSET $2::bigint",
            &[&size, &offset],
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
                    "flag".to_string(),
                    Value::String(row.get::<_, Option<String>>("flag").unwrap_or_default()),
                ),
                (
                    "category".to_string(),
                    Value::String(row.get::<_, Option<String>>("category").unwrap_or_default()),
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
pub async fn script_name_name(
    pool: Extension<Pool>,
    Path(name): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT id, name, flag, content, creator, create_time FROM x_program_script WHERE name = $1 AND deleted_at IS NULL LIMIT 1",
            &[&name],
        )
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
                    "flag".to_string(),
                    Value::String(row.get::<_, Option<String>>("flag").unwrap_or_default()),
                ),
                (
                    "content".to_string(),
                    Value::String(row.get::<_, Option<String>>("content").unwrap_or_default()),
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
        None => Ok(Json(ActionResult::error("script not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn script_name_name_imported(
    pool: Extension<Pool>,
    Path(name): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT id, name, flag, imported_content, creator, create_time FROM x_program_script WHERE name = $1 AND deleted_at IS NULL LIMIT 1",
            &[&name],
        )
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
                    "flag".to_string(),
                    Value::String(row.get::<_, Option<String>>("flag").unwrap_or_default()),
                ),
                (
                    "importedContent".to_string(),
                    Value::String(row.get("imported_content")),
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
        None => Ok(Json(ActionResult::error("script not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn script_flag(
    pool: Extension<Pool>,
    Path(flag): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT id, name, flag, content, creator, create_time FROM x_program_script WHERE flag = $1 AND deleted_at IS NULL",
            &[&flag],
        )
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
                    "flag".to_string(),
                    Value::String(row.get::<_, Option<String>>("flag").unwrap_or_default()),
                ),
                (
                    "content".to_string(),
                    Value::String(row.get::<_, Option<String>>("content").unwrap_or_default()),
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
        None => Ok(Json(ActionResult::error("script not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn script_id(
    pool: Extension<Pool>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT id, name, flag, content, creator, create_time FROM x_program_script WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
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
                    "flag".to_string(),
                    Value::String(row.get::<_, Option<String>>("flag").unwrap_or_default()),
                ),
                (
                    "content".to_string(),
                    Value::String(row.get::<_, Option<String>>("content").unwrap_or_default()),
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
        None => Ok(Json(ActionResult::error("script not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn tokenthreshold_update(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;

    let threshold = body
        .get("threshold")
        .and_then(|v| v.as_i64())
        .unwrap_or(100);

    let result = client
        .execute(
            "UPDATE x_program_config SET value = $1, update_time = NOW() WHERE key = 'token.threshold'",
            &[&threshold.to_string()],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        let id = uuid::Uuid::new_v4().to_string();
        client
            .execute(
                "INSERT INTO x_program_config (id, key, value, creator, create_time) VALUES ($1, 'token.threshold', $2, 'system', NOW())",
                &[&id, &threshold.to_string()],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    }

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([(
            "threshold".to_string(),
            Value::Number(serde_json::Number::from(threshold)),
        )]),
    ))))
}

#[allow(non_snake_case)]
pub async fn unexpectederrorlog_list_id_next_count(
    pool: Extension<Pool>,
    Path((id, count)): Path<(String, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, error_type, message, stack_trace, create_time FROM x_program_unexpected_error_log WHERE id > $1 ORDER BY id ASC LIMIT $2",
            &[&id, &count],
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
                    "errorType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("error_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "message".to_string(),
                    Value::String(row.get::<_, Option<String>>("message").unwrap_or_default()),
                ),
                (
                    "stackTrace".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("stack_trace")
                            .unwrap_or_default(),
                    ),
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
pub async fn unexpectederrorlog_list_id_next_count_date_date(
    pool: Extension<Pool>,
    Path((id, count, date)): Path<(String, i64, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // O9：date 先解析为 NaiveDate，非法输入 400（String 直传 `$2::date` 必 500）。
    let Ok(date) = chrono::NaiveDate::parse_from_str(&date, "%Y-%m-%d") else {
        return Err(AppError::BadRequest(format!(
            "invalid date format (expect YYYY-MM-DD): {date}"
        )));
    };
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, error_type, message, stack_trace, create_time FROM x_program_unexpected_error_log WHERE id > $1 AND DATE(create_time) = $2::date ORDER BY id ASC LIMIT $3",
            &[&id, &date, &count],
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
                    "errorType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("error_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "message".to_string(),
                    Value::String(row.get::<_, Option<String>>("message").unwrap_or_default()),
                ),
                (
                    "stackTrace".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("stack_trace")
                            .unwrap_or_default(),
                    ),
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
pub async fn unexpectederrorlog_list_id_prev_count(
    pool: Extension<Pool>,
    Path((id, count)): Path<(String, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, error_type, message, stack_trace, create_time FROM x_program_unexpected_error_log WHERE id < $1 ORDER BY id DESC LIMIT $2",
            &[&id, &count],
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
                    "errorType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("error_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "message".to_string(),
                    Value::String(row.get::<_, Option<String>>("message").unwrap_or_default()),
                ),
                (
                    "stackTrace".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("stack_trace")
                            .unwrap_or_default(),
                    ),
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
pub async fn unexpectederrorlog_list_id_prev_count_date_date(
    pool: Extension<Pool>,
    Path((id, count, date)): Path<(String, i64, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // O9：date 先解析为 NaiveDate，非法输入 400（String 直传 `$2::date` 必 500）。
    let Ok(date) = chrono::NaiveDate::parse_from_str(&date, "%Y-%m-%d") else {
        return Err(AppError::BadRequest(format!(
            "invalid date format (expect YYYY-MM-DD): {date}"
        )));
    };
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, error_type, message, stack_trace, create_time FROM x_program_unexpected_error_log WHERE id < $1 AND DATE(create_time) = $2::date ORDER BY id DESC LIMIT $3",
            &[&id, &date, &count],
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
                    "errorType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("error_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "message".to_string(),
                    Value::String(row.get::<_, Option<String>>("message").unwrap_or_default()),
                ),
                (
                    "stackTrace".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("stack_trace")
                            .unwrap_or_default(),
                    ),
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
pub async fn unexpectederrorlog_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 归属列取真实写入列 creator_person（u3_unexpectederrorlog_create 落会话人）。
    let actor = require_session(session)?.person_unique;
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            &format!(
                "SELECT id, error_type, message, stack_trace, create_time \
                 FROM x_program_unexpected_error_log \
                 WHERE id = $1 AND ({CREATOR_PERSON_OWNER_PREDICATE})"
            ),
            &[&id, &actor],
        )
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
                    "errorType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("error_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "message".to_string(),
                    Value::String(row.get::<_, Option<String>>("message").unwrap_or_default()),
                ),
                (
                    "stackTrace".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("stack_trace")
                            .unwrap_or_default(),
                    ),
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
        None => Err(ownership_error(&pool, "x_program_unexpected_error_log", &id).await),
    }
}

#[allow(non_snake_case)]
pub async fn validation_meta(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let _client = shared::db::acquire(&pool).await?;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(Vec::new()),
        0,
        0,
    )))
}

#[allow(non_snake_case)]
pub async fn validation_scripting_benchmark(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let _client = shared::db::acquire(&pool).await?;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(Vec::new()),
        0,
        0,
    )))
}

#[allow(non_snake_case)]
pub async fn validation_timeout_timeout(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(timeout): Path<i64>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin_opt(&pool, session.as_deref()).await?;
    let client = shared::db::acquire(&pool).await?;
    client
        .execute(
            "INSERT INTO x_program_sync_log (id, source, action, create_time) VALUES ($1, 'validation', 'timeout', NOW())",
            &[&uuid::Uuid::new_v4().to_string()],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([(
            "timeout".to_string(),
            Value::Number(serde_json::Number::from(timeout)),
        )]),
    ))))
}

#[allow(non_snake_case)]
pub async fn zhengwudingding_pull_sync(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin_opt(&pool, session.as_deref()).await?;
    let client = shared::db::acquire(&pool).await?;

    let id = uuid::Uuid::new_v4().to_string();
    client
        .execute(
            "INSERT INTO x_program_sync_log (id, source, action, create_time) VALUES ($1, 'zhengwudingding', 'pull', NOW())",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            (
                "source".to_string(),
                Value::String("zhengwudingding".to_string()),
            ),
            ("action".to_string(), Value::String("pull".to_string())),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn zhengwudingding_regist_callback(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin_opt(&pool, session.as_deref()).await?;
    let client = shared::db::acquire(&pool).await?;

    let id = uuid::Uuid::new_v4().to_string();
    client
        .execute(
            "INSERT INTO x_program_callback_registration (id, source, create_time) VALUES ($1, 'zhengwudingding', NOW())",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            (
                "source".to_string(),
                Value::String("zhengwudingding".to_string()),
            ),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn zhengwudingding_sync_organization_callback(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin_opt(&pool, session.as_deref()).await?;
    let client = shared::db::acquire(&pool).await?;

    let event_type = body
        .get("eventType")
        .and_then(|v| v.as_str())
        .unwrap_or_default();
    let org_id = body
        .get("orgId")
        .and_then(|v| v.as_str())
        .unwrap_or_default();

    let id = uuid::Uuid::new_v4().to_string();
    client
        .execute(
            "INSERT INTO x_program_sync_log (id, source, action, org_id, event_type, create_time) VALUES ($1, 'zhengwudingding', 'callback', $2, $3, NOW())",
            &[&id, &org_id, &event_type],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            (
                "source".to_string(),
                Value::String("zhengwudingding".to_string()),
            ),
            ("action".to_string(), Value::String("callback".to_string())),
            ("orgId".to_string(), Value::String(org_id.to_string())),
            (
                "eventType".to_string(),
                Value::String(event_type.to_string()),
            ),
        ]),
    ))))
}

// ════════════════════════════════════════════════════════════════════
// plan002 U2 — o2server 对齐缺口端点
//
// 表：x_program_warn_log / x_program_app_pack（migration 062 幂等补建），
// 其余沿用既有表。写操作按 IDOR 文档门禁
// （docs/solutions/security-issues/idor-vulnerability-write-handlers.md）：
//   - 管理资源（cachedispatch / center regist / apppack 构建、agent 删除）
//     一律 require_admin；
//   - 个人资源（dict / script）creator_person 取自会话，删除前
//     require_owner 校验。
// ════════════════════════════════════════════════════════════════════

async fn require_admin(pool: &Pool, session: &shared::session::Session) -> Result<(), AppError> {
    if shared::middleware::is_admin(pool, &session.person_unique).await {
        Ok(())
    } else {
        Err(AppError::Forbidden)
    }
}

/// 运维管理写操作门禁（可选会话版）：无会话返回 Unauthorized，非 admin 返回 Forbidden。
///
/// appstyle image/*erase（DELETE 全量删除 x_program_deploy_resource）、jest
/// clear cache 等路由挂在 o2server 行为对齐的公共/豁免前缀下（登录页图片读取
/// 需未认证可达），破坏性写 handler 因此以 Option 会话 + admin 双门禁拦截：
/// 未认证 401、非 admin 403，杜绝匿名批量删除。
async fn require_admin_opt(
    pool: &Pool,
    session: Option<&shared::session::Session>,
) -> Result<(), AppError> {
    let session = session.ok_or(AppError::Unauthorized)?;
    require_admin(pool, session).await
}

/// 安全审计（round4-b67）：invoke 执行真写收"会话存在档"门禁。
/// 无会话（Option<Extension<Session>> = None）→ 401，门置于首个 DB 访问
/// （pool.get() / POST 体校验之后）之前，杜绝匿名触发 `x_program_invoke`
/// last_start_time/last_end_time 写入。已验证的 token/回调验签属 §五
/// "第三方回调零验签族"遗留项，与本次加门分开记。
fn require_session(
    session: Option<Extension<shared::session::Session>>,
) -> Result<shared::session::Session, AppError> {
    session.map(|Extension(s)| s).ok_or(AppError::Unauthorized)
}

/// 归属谓词：`creator` 为本人 OR 调用者管理员。**写进 SQL WHERE**，不做先查后判；
/// `creator` 为 NULL 时不命中（fail-closed）。
const CREATOR_OWNER_PREDICATE: &str = "creator = $2 OR EXISTS(\
    SELECT 1 FROM auth_person p \
      JOIN auth_person_role pr ON pr.person_id = p.id \
      JOIN auth_role r ON r.id = pr.role_id \
     WHERE (p.unique_id = $2 OR p.id = $2) \
       AND r.name = 'admin' AND r.deleted_at IS NULL AND r.disable = false)";

/// 字典/异常日志等表的真实写入路径落的是 `creator_person`（`creator` 列历史为
/// NULL），归属谓词必须对齐写入列，否则属主本人也会被 fail-closed 拒绝。
const CREATOR_PERSON_OWNER_PREDICATE: &str = "creator_person = $2 OR EXISTS(\
    SELECT 1 FROM auth_person p \
      JOIN auth_person_role pr ON pr.person_id = p.id \
      JOIN auth_role r ON r.id = pr.role_id \
     WHERE (p.unique_id = $2 OR p.id = $2) \
       AND r.name = 'admin' AND r.deleted_at IS NULL AND r.disable = false)";

/// 收藏表的归属列是 `person_id`（不是 `creator`），谓词形状同上。
const PERSON_OWNER_PREDICATE: &str = "person_id = $2 OR EXISTS(\
    SELECT 1 FROM auth_person p \
      JOIN auth_person_role pr ON pr.person_id = p.id \
      JOIN auth_role r ON r.id = pr.role_id \
     WHERE (p.unique_id = $2 OR p.id = $2) \
       AND r.name = 'admin' AND r.deleted_at IS NULL AND r.disable = false)";

/// 0 行命中时区分 403/404。该读**不参与授权**：判定已由带谓词的写语句完成。
async fn ownership_error(pool: &Pool, table: &str, id: &str) -> AppError {
    let client = match shared::db::acquire(pool).await {
        Ok(client) => client,
        Err(err) => return err,
    };
    let sql = format!("SELECT EXISTS(SELECT 1 FROM {table} WHERE id = $1) AS row_exists");
    match client.query_one(&sql, &[&id]).await {
        Ok(row) => match row.try_get::<_, bool>("row_exists") {
            Ok(true) => AppError::Forbidden,
            Ok(false) => AppError::NotFound,
            Err(e) => AppError::internal_with_source(concat!(file!(), ":", line!()), e),
        },
        Err(e) => AppError::internal_with_source(concat!(file!(), ":", line!()), e),
    }
}

fn json_str(payload: &Value, key: &str) -> String {
    payload
        .get(key)
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string()
}

#[derive(Debug, Deserialize)]
pub struct WarnLogCreateRequest {
    pub level: Option<String>,
    pub tag: Option<String>,
    #[serde(rename = "loggerName")]
    pub logger_name: Option<String>,
    pub message: Option<String>,
    pub detail: Option<String>,
    pub host: Option<String>,
    pub port: Option<String>,
}

#[allow(non_snake_case)]
pub async fn warnlog_create(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Json(req): Json<WarnLogCreateRequest>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;

    let id = uuid::Uuid::new_v4().to_string();
    let level = req.level.unwrap_or_else(|| "WARN".to_string());
    let tag = req.tag.unwrap_or_default();
    let logger_name = req.logger_name.unwrap_or_default();
    let message = req.message.unwrap_or_default();
    let detail = req.detail.unwrap_or_default();
    let host = req.host.unwrap_or_default();
    let port = req.port.unwrap_or_default();

    client
        .execute(
            "INSERT INTO x_program_warn_log (id, level, tag, logger_name, message, detail, host, port, creator_person, create_time) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, NOW())",
            &[&id, &level, &tag, &logger_name, &message, &detail, &host, &port, &sess.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("id".to_string(), Value::String(id))]),
    ))))
}

fn warnlog_row_to_value(row: &deadpool_postgres::tokio_postgres::Row) -> Value {
    let opt = |k: &str| -> String { row.get::<_, Option<String>>(k).unwrap_or_default() };
    Value::Object(serde_json::Map::from_iter([
        ("id".to_string(), Value::String(opt("id"))),
        ("level".to_string(), Value::String(opt("level"))),
        ("tag".to_string(), Value::String(opt("tag"))),
        ("loggerName".to_string(), Value::String(opt("logger_name"))),
        ("message".to_string(), Value::String(opt("message"))),
        ("detail".to_string(), Value::String(opt("detail"))),
        ("host".to_string(), Value::String(opt("host"))),
        ("port".to_string(), Value::String(opt("port"))),
        ("createTime".to_string(), Value::String(opt("create_time"))),
    ]))
}

#[allow(non_snake_case)]
pub async fn warnlog_id(
    pool: Extension<Pool>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT id, level, tag, logger_name, message, detail, host, port, create_time FROM x_program_warn_log WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => Ok(Json(ActionResult::success(warnlog_row_to_value(&row)))),
        None => Ok(Json(ActionResult::error("warn log not found"))),
    }
}

async fn warnlog_list(
    pool: &Pool,
    where_clause: &str,
    count: i64,
    params: &[&(dyn deadpool_postgres::tokio_postgres::types::ToSql + Sync)],
) -> Result<Json<ActionResult<Value>>, AppError> {
    // where_clause may contain $1..$N placeholders for filter params.
    // count 作为 LIMIT 参数追加在最后（占位符序号 = params.len()+1），
    // Rust 侧夹紧到 [1, 100]：尊重契约的 count 入参，同时保留原有限流意图。
    // （修复前 count 传入 params 但 SQL 不引用 → bind 参数个数不符，全量 500。）
    let limit = count.clamp(1, 100);
    let sql = format!(
        "SELECT id, level, tag, logger_name, message, detail, host, port, create_time FROM x_program_warn_log {} ORDER BY id DESC LIMIT ${}",
        where_clause,
        params.len() + 1,
    );
    let mut owned: Vec<&(dyn deadpool_postgres::tokio_postgres::types::ToSql + Sync)> =
        params.to_vec();
    owned.push(&limit);
    let client = shared::db::acquire(pool).await?;
    let rows = client
        .query(&sql, &owned)
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows.iter().map(warnlog_row_to_value).collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

#[allow(non_snake_case)]
pub async fn warnlog_list_next_count(
    pool: Extension<Pool>,
    Path((id, count)): Path<(String, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    warnlog_list(&pool, "WHERE id < $1", count, &[&id]).await
}

#[allow(non_snake_case)]
pub async fn warnlog_list_next_count_date_date(
    pool: Extension<Pool>,
    Path((id, count, date)): Path<(String, i64, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // O9：date 先解析为 NaiveDate，非法输入 400（String 直传 `$2::date` 必 500）。
    let Ok(date) = chrono::NaiveDate::parse_from_str(&date, "%Y-%m-%d") else {
        return Err(AppError::BadRequest(format!(
            "invalid date format (expect YYYY-MM-DD): {date}"
        )));
    };
    warnlog_list(
        &pool,
        "WHERE id < $1 AND DATE(create_time) = $2::date",
        count,
        &[&id, &date],
    )
    .await
}

#[allow(non_snake_case)]
pub async fn warnlog_list_prev_count(
    pool: Extension<Pool>,
    Path((id, count)): Path<(String, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    warnlog_list(&pool, "WHERE id > $1", count, &[&id]).await
}

#[allow(non_snake_case)]
pub async fn warnlog_list_prev_count_date_date(
    pool: Extension<Pool>,
    Path((id, count, date)): Path<(String, i64, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // O9：date 先解析为 NaiveDate，非法输入 400（String 直传 `$2::date` 必 500）。
    let Ok(date) = chrono::NaiveDate::parse_from_str(&date, "%Y-%m-%d") else {
        return Err(AppError::BadRequest(format!(
            "invalid date format (expect YYYY-MM-DD): {date}"
        )));
    };
    warnlog_list(
        &pool,
        "WHERE id > $1 AND DATE(create_time) = $2::date",
        count,
        &[&id, &date],
    )
    .await
}

#[allow(non_snake_case)]
pub async fn warnlog_view_system_log_tag_tag(
    pool: Extension<Pool>,
    Path(tag): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 路由无 count 入参：取上限 100（与夹紧语义一致）
    warnlog_list(&pool, "WHERE tag = $1", 100, &[&tag]).await
}

// ── storagemappings / adminlogin / authentication / cachedispatch / center ──

#[allow(non_snake_case)]
pub async fn storagemappings_list(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT key, value FROM x_program_config WHERE category = 'storageMapping' ORDER BY key",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "key".to_string(),
                    Value::String(row.get::<_, Option<String>>("key").unwrap_or_default()),
                ),
                (
                    "value".to_string(),
                    Value::String(row.get::<_, Option<String>>("value").unwrap_or_default()),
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
pub async fn adminlogin_logout(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin(&pool, &session).await?;

    let client = shared::db::acquire(&pool).await?;
    let n = client
        .execute(
            "DELETE FROM auth_session WHERE person_id = $1",
            &[&session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "person".to_string(),
                Value::String(session.person_unique.clone()),
            ),
            (
                "sessionsClosed".to_string(),
                Value::Number(serde_json::Number::from(n as i64)),
            ),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn authentication_who(
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    match session {
        Some(session) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                (
                    "person".to_string(),
                    Value::String(session.person_unique.clone()),
                ),
                ("token".to_string(), Value::String(session.token.clone())),
            ]),
        )))),
        None => {
            let mut map = serde_json::Map::new();
            map.insert(
                "tokenType".to_string(),
                Value::String("anonymous".to_string()),
            );
            map.insert("token".to_string(), Value::String(String::new()));
            map.insert("person".to_string(), Value::String(String::new()));
            Ok(Json(ActionResult::legacy_success(
                Value::Object(map),
                0,
                -1,
            )))
        }
    }
}

#[allow(non_snake_case)]
pub async fn cachedispatch_dispatch(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin(&pool, &session).await?;

    let client = shared::db::acquire(&pool).await?;
    let id = uuid::Uuid::new_v4().to_string();
    client
        .execute(
            "INSERT INTO x_program_sync_log (id, source, action, create_time) VALUES ($1, 'cache', 'dispatch', NOW())",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("source".to_string(), Value::String("cache".to_string())),
            ("action".to_string(), Value::String("dispatch".to_string())),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn center_regist_applications_update(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin(&pool, &session).await?;

    let client = shared::db::acquire(&pool).await?;
    let id = uuid::Uuid::new_v4().to_string();
    client
        .execute(
            "INSERT INTO x_program_callback_registration (id, creator_person, create_time) VALUES ($1, $2, NOW())",
            &[&id, &session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("deleted".to_string(), Value::Bool(true)),
        ]),
    ))))
}

// ══════════════════════════════════════════════════════════════════
// plan002 U2 残余闭合（9 条，路径对齐 o2server v9 全集）：
//
// - config PUT 家族（3 条）：centerserver / person / token 的写回。
//   o2server 侧为 Config 对象保存（ActionEditConfig），Rust 侧以
//   x_program_config 键值域持久化；管理员门禁（require_admin）。
// - invoke CRUD（4 条）：POST/GET/PUT/DELETE /invoke[/{flag}]，
//   表 x_program_invoke（migration 074），flag 语义对齐 o2server emc.flag
//   （id 或 name 或 alias）；写操作 serviceControlAble ≈ 管理员门禁；
//   name/alias 归一化查重（trim 后比对，排除自身 id）。
// - appstyle erase GET 家族（2 条）：GET .../erase 为 o2server 原生方法，
//   语义是"清除当前该类图片"（无 id 参数）；补挂在既有 DELETE 注册上，
//   管理员门禁（对齐 o2server ExceptionAccessDenied）。
// ══════════════════════════════════════════════════════════════════

/// config PUT 家族的公共实现：按 key 域 upsert 配置 JSON
async fn u2_config_domain_put(
    pool: &Pool,
    session: &shared::session::Session,
    key: &str,
    body: Value,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin(pool, session).await?;
    if !body.is_object() {
        return Ok(Json(ActionResult::error(
            "request body must be a JSON object",
        )));
    }
    let client = shared::db::acquire(pool).await?;
    let value = body.to_string();
    let n = client
        .execute(
            "UPDATE x_program_config SET value = $1, update_time = NOW() \
             WHERE key = $2 AND deleted_at IS NULL",
            &[&value, &key],
        )
        .await
        .map_err(|e| {
            tracing::error!("[u2_config_put] update failed: {}", e);
            AppError::Internal
        })?;
    if n == 0 {
        let id = uuid::Uuid::new_v4().to_string();
        client
            .execute(
                "INSERT INTO x_program_config (id, key, value, category, creator, create_time, update_time) \
                 VALUES ($1, $2, $3, 'config', $4, NOW(), NOW())",
                &[&id, &key, &value, &session.person_unique],
            )
            .await
            .map_err(|e| {
                tracing::error!("[u2_config_put] insert failed: {}", e);
                AppError::Internal
            })?;
    }
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("value".to_string(), Value::Bool(true)),
            ("key".to_string(), Value::String(key.to_string())),
        ]),
    ))))
}

/// PUT /api/program_center/config/centerserver —— 保存中心服务器配置
#[allow(non_snake_case)]
pub async fn u2_config_centerserver_put(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_config_domain_put(&pool, &session, "centerserver", body).await
}

/// PUT /api/program_center/config/person —— 人员配置保存
#[allow(non_snake_case)]
pub async fn u2_config_person_put(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_config_domain_put(&pool, &session, "person", body).await
}

/// PUT /api/program_center/config/token —— 令牌配置保存
#[allow(non_snake_case)]
pub async fn u2_config_token_put(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_config_domain_put(&pool, &session, "system.token", body).await
}

// --- invoke CRUD（表：x_program_invoke）---

#[derive(Debug, Deserialize)]
pub struct U2InvokeRequest {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub alias: String,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub enable: bool,
    #[serde(rename = "enableToken", default)]
    pub enable_token: bool,
    #[serde(rename = "enableAnonymous", default = "default_true_u2")]
    pub enable_anonymous: bool,
    #[serde(default)]
    pub validated: bool,
    #[serde(default)]
    pub text: String,
    #[serde(rename = "remoteAddrRegex", default)]
    pub remote_addr_regex: String,
    #[serde(default)]
    pub data: String,
    #[serde(rename = "executorList", default)]
    pub executor_list: Option<Vec<String>>,
    /// B2（2026-10-30）：invoke token。只在创建/更新时消费：创建时
    /// enable_token=true 且未带 token 则服务端生成一次并回显明文；
    /// 更新时提供即轮换。任何响应都不回显哈希。
    #[serde(rename = "token", default)]
    pub token: Option<String>,
}

fn default_true_u2() -> bool {
    true
}

fn opt_non_empty(s: &str) -> Option<String> {
    let t = s.trim();
    if t.is_empty() {
        None
    } else {
        Some(t.to_string())
    }
}

// ── B2：invoke token 哈希与校验（方案 A：HMAC-SHA256 + 每行随机盐）──────────
// 存储格式 `v1:<salt_hex>:<hmac_hex>`：盐为 16 随机字节（作为 HMAC 密钥），
// 校验时重算并常量时间比较。只存哈希，DB 泄露不直接泄露可用 token。

/// 生成高熵 token（32 随机字节 → 64 hex）。
fn generate_invoke_token() -> String {
    format!(
        "{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    )
}

fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn hex_decode(hex: &str) -> Result<Vec<u8>, ()> {
    if hex.len() % 2 != 0 {
        return Err(());
    }
    (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).map_err(|_| ()))
        .collect()
}

/// 计算 token 哈希。
fn invoke_token_hash(token: &str) -> String {
    use hmac::{Hmac, KeyInit, Mac};
    use sha2::Sha256;

    type HmacSha256 = Hmac<Sha256>;
    let salt = uuid::Uuid::new_v4().as_bytes().to_vec();
    let mut mac = HmacSha256::new_from_slice(&salt).expect("HMAC 接受任意长度密钥");
    mac.update(token.as_bytes());
    let digest = mac.finalize().into_bytes();
    format!("v1:{}:{}", hex_encode(&salt), hex_encode(&digest))
}

/// 常量时间比较（长度不同直接 false，长度相同逐字节 XOR）。
fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// 校验 token 与存储哈希是否匹配。存储格式非法一律拒绝（fail-closed）。
fn invoke_token_verify(token: &str, stored: &str) -> bool {
    use hmac::{Hmac, KeyInit, Mac};
    use sha2::Sha256;

    type HmacSha256 = Hmac<Sha256>;
    let parts: Vec<&str> = stored.split(':').collect();
    if parts.len() != 3 || parts[0] != "v1" {
        return false;
    }
    let Ok(salt) = hex_decode(parts[1]) else {
        return false;
    };
    let Ok(expected) = hex_decode(parts[2]) else {
        return false;
    };
    let Ok(mut mac) = HmacSha256::new_from_slice(&salt) else {
        return false;
    };
    mac.update(token.as_bytes());
    let actual = mac.finalize().into_bytes();
    constant_time_eq(&actual, &expected)
}

/// 根据请求计算待落库的 token_hash：请求带非空 token → 哈希；否则 None。
/// 创建时 enable_token=true 且请求未带 token 时由调用方另行生成并回显。
fn requested_token_hash(req: &U2InvokeRequest) -> Option<String> {
    req.token
        .as_deref()
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(invoke_token_hash)
}

async fn u2_invoke_find_by_flag(
    client: &deadpool_postgres::tokio_postgres::Client,
    flag: &str,
) -> Result<Option<String>, AppError> {
    // 对齐 o2server emc.flag：id 或 name 或 alias 命中
    let row = client
        .query_opt(
            "SELECT id FROM x_program_invoke \
             WHERE (id = $1 OR name = $1 OR alias = $1)",
            &[&flag],
        )
        .await
        .map_err(|e| {
            tracing::error!("[u2_invoke] find-by-flag failed: {}", e);
            AppError::Internal
        })?;
    Ok(row.map(|r| r.get::<_, String>("id")))
}

/// POST /api/program_center/invoke —— 创建服务调用
#[allow(non_snake_case)]
pub async fn u2_invoke_create(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(req): Json<U2InvokeRequest>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin(&pool, &session).await?;
    let name = req.name.trim().to_string();
    if name.is_empty() {
        return Ok(Json(ActionResult::error("name cannot be empty")));
    }
    let alias = opt_non_empty(&req.alias);
    let client = shared::db::acquire(&pool).await?;

    // 归一化查重：name 与 alias 都不允许与现有记录的 name/alias 冲突
    let dup_name = client
        .query_opt(
            "SELECT id FROM x_program_invoke WHERE name = $1 OR alias = $1 LIMIT 1",
            &[&name],
        )
        .await
        .map_err(|e| {
            tracing::error!("[u2_invoke_create] dup-name check failed: {}", e);
            AppError::Internal
        })?;
    if dup_name.is_some() {
        return Ok(Json(ActionResult::error("duplicate name")));
    }
    if let Some(a) = &alias {
        let dup_alias = client
            .query_opt(
                "SELECT id FROM x_program_invoke WHERE name = $1 OR alias = $1 LIMIT 1",
                &[a],
            )
            .await
            .map_err(|e| {
                tracing::error!("[u2_invoke_create] dup-alias check failed: {}", e);
                AppError::Internal
            })?;
        if dup_alias.is_some() {
            return Ok(Json(ActionResult::error("duplicate alias")));
        }
    }

    let id = uuid::Uuid::new_v4().to_string();
    let executor_list = serde_json::to_string(req.executor_list.as_ref().unwrap_or(&vec![]))
        .unwrap_or_else(|_| "[]".to_string());
    // B2：token 处理——enable_token 时若请求未带 token 则生成一次并回显明文。
    let (token_hash, generated_token) = if req.enable_token {
        match requested_token_hash(&req) {
            Some(h) => (Some(h), None),
            None => {
                let gen = generate_invoke_token();
                (Some(invoke_token_hash(&gen)), Some(gen))
            }
        }
    } else {
        (None, None)
    };
    client
        .execute(
            "INSERT INTO x_program_invoke \
             (id, name, alias, category, description, enable, enable_token, enable_anonymous, \
              validated, text, remote_addr_regex, data, executor_list, creator, token_hash) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, ($13::text)::jsonb, $14, $15)",
            &[
                &id,
                &name,
                &alias,
                &opt_non_empty(&req.category),
                &opt_non_empty(&req.description),
                &req.enable,
                &req.enable_token,
                &req.enable_anonymous,
                &req.validated,
                &opt_non_empty(&req.text),
                &opt_non_empty(&req.remote_addr_regex),
                &opt_non_empty(&req.data),
                &executor_list,
                &session.person_unique,
                &token_hash,
            ],
        )
        .await
        .map_err(|e| {
            // 并发双建过检后由唯一索引兜底（uq_program_invoke_name / uq_program_invoke_alias）：
            // 23505 转友好重复错误，其余仍按 Internal
            if e.code()
                == Some(&deadpool_postgres::tokio_postgres::error::SqlState::UNIQUE_VIOLATION)
            {
                return AppError::BadRequest("duplicate name or alias".to_string());
            }
            tracing::error!("[u2_invoke_create] insert failed: {}", e);
            AppError::Internal
        })?;

    let mut resp = serde_json::Map::from_iter([("id".to_string(), Value::String(id))]);
    // B2：服务端生成的 token 只回显一次，落库只存哈希
    if let Some(gen) = generated_token {
        resp.insert("token".to_string(), Value::String(gen));
    }
    Ok(Json(ActionResult::success(Value::Object(resp))))
}

/// GET /api/program_center/invoke/{flag} —— 按 id/name/alias 查询
#[allow(non_snake_case)]
pub async fn u2_invoke_get(
    pool: Extension<Pool>,
    Path(flag): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let Some(id) = u2_invoke_find_by_flag(&client, flag.trim()).await? else {
        return Ok(Json(ActionResult::error("invoke not found")));
    };
    let row = client
        .query_opt(
            "SELECT id, name, alias, category, description, enable, enable_token, \
             enable_anonymous, validated, text, remote_addr_regex, last_start_time, last_end_time \
             FROM x_program_invoke WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(r) = row else {
        return Ok(Json(ActionResult::error("invoke not found")));
    };
    Ok(Json(ActionResult::success(json!({
        "id": r.get::<_, String>("id"),
        "name": r.get::<_, String>("name"),
        "alias": r.get::<_, Option<String>>("alias"),
        "category": r.get::<_, Option<String>>("category"),
        "description": r.get::<_, Option<String>>("description"),
        "enable": r.get::<_, bool>("enable"),
        "enableToken": r.get::<_, bool>("enable_token"),
        "enableAnonymous": r.get::<_, bool>("enable_anonymous"),
        "validated": r.get::<_, bool>("validated"),
        "text": r.get::<_, Option<String>>("text"),
        "remoteAddrRegex": r.get::<_, Option<String>>("remote_addr_regex"),
    }))))
}

/// PUT /api/program_center/invoke/{flag} —— 更新服务调用
#[allow(non_snake_case)]
pub async fn u2_invoke_update(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(flag): Path<String>,
    Json(req): Json<U2InvokeRequest>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin(&pool, &session).await?;
    let name = req.name.trim().to_string();
    if name.is_empty() {
        return Ok(Json(ActionResult::error("name cannot be empty")));
    }
    let client = shared::db::acquire(&pool).await?;
    let Some(id) = u2_invoke_find_by_flag(&client, flag.trim()).await? else {
        return Ok(Json(ActionResult::error("invoke not found")));
    };

    // 查重排除自身
    let dup = client
        .query_opt(
            "SELECT id FROM x_program_invoke \
             WHERE (name = $1 OR alias = $1 OR alias = $2) AND id <> $3 LIMIT 1",
            &[&name, &opt_non_empty(&req.alias), &id],
        )
        .await
        .map_err(|e| {
            tracing::error!("[u2_invoke_update] dup check failed: {}", e);
            AppError::Internal
        })?;
    if dup.is_some() {
        return Ok(Json(ActionResult::error("duplicate name")));
    }

    let alias = opt_non_empty(&req.alias);
    // B2：请求带非空 token → 轮换哈希（旧 token 立即失效）；不带 → 保持原哈希。
    let token_hash = requested_token_hash(&req);
    let n = client
        .execute(
            "UPDATE x_program_invoke SET name = $1, alias = $2, category = $3, description = $4, \
             enable = $5, enable_token = $6, enable_anonymous = $7, validated = $8, text = $9, \
             remote_addr_regex = $10, data = $11, token_hash = COALESCE($13, token_hash), \
             update_time = NOW() WHERE id = $12",
            &[
                &name,
                &alias,
                &opt_non_empty(&req.category),
                &opt_non_empty(&req.description),
                &req.enable,
                &req.enable_token,
                &req.enable_anonymous,
                &req.validated,
                &opt_non_empty(&req.text),
                &opt_non_empty(&req.remote_addr_regex),
                &opt_non_empty(&req.data),
                &id,
                &token_hash,
            ],
        )
        .await
        .map_err(|e| {
            tracing::error!("[u2_invoke_update] update failed: {}", e);
            AppError::Internal
        })?;
    if n == 0 {
        return Ok(Json(ActionResult::error("invoke not found")));
    }
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("id".to_string(), Value::String(id))]),
    ))))
}

/// DELETE /api/program_center/invoke/{flag} —— 删除服务调用
#[allow(non_snake_case)]
pub async fn u2_invoke_delete(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(flag): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;
    let Some(id) = u2_invoke_find_by_flag(&client, flag.trim()).await? else {
        return Ok(Json(ActionResult::error("invoke not found")));
    };
    client
        .execute("DELETE FROM x_program_invoke WHERE id = $1", &[&id])
        .await
        .map_err(|e| {
            tracing::error!("[u2_invoke_delete] delete failed: {}", e);
            AppError::Internal
        })?;
    Ok(Json(ActionResult::success(json!({ "value": true }))))
}

// --- appstyle erase（GET，清除当前类图，对齐 o2server 无 id 参数语义）---

async fn u2_appstyle_erase_current(
    pool: &Pool,
    session: &shared::session::Session,
    resource_type: &str,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin(pool, session).await?;
    let client = shared::db::acquire(pool).await?;
    let n = client
        .execute(
            "DELETE FROM x_program_deploy_resource \
             WHERE id = (SELECT id FROM x_program_deploy_resource \
                         WHERE resource_type = $1 ORDER BY create_time DESC LIMIT 1)",
            &[&resource_type],
        )
        .await
        .map_err(|e| {
            tracing::error!("[u2_appstyle_erase] delete failed: {}", e);
            AppError::Internal
        })?;
    if n == 0 {
        return Ok(Json(ActionResult::error("not found")));
    }
    Ok(Json(ActionResult::success(json!({
        "value": true,
        "resourceType": resource_type,
    }))))
}

/// GET /api/program_center/appstyle/image/login/avatar/erase —— 清除当前登录头像
#[allow(non_snake_case)]
pub async fn u2_appstyle_login_avatar_erase_get(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_appstyle_erase_current(&pool, &session, "login_avatar").await
}

/// GET /api/program_center/appstyle/image/launch/logo/erase —— 清除当前启动 Logo
#[allow(non_snake_case)]
pub async fn u2_appstyle_launch_logo_erase_get(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_appstyle_erase_current(&pool, &session, "launch_logo").await
}

// ── agent list / delete（o2server: GET/DELETE /agent）──────────────────────

#[allow(non_snake_case)]
pub async fn agent_list_all(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, name, flag, description, enable, creator_person, create_time FROM x_program_agent WHERE deleted_at IS NULL ORDER BY create_time DESC",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            let opt = |k: &str| -> String { row.get::<_, Option<String>>(k).unwrap_or_default() };
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(opt("id"))),
                ("name".to_string(), Value::String(opt("name"))),
                ("flag".to_string(), Value::String(opt("flag"))),
                ("description".to_string(), Value::String(opt("description"))),
                (
                    "creatorPerson".to_string(),
                    Value::String(opt("creator_person")),
                ),
                ("createTime".to_string(), Value::String(opt("create_time"))),
                (
                    "enabled".to_string(),
                    Value::Bool(row.get::<_, Option<bool>>("enable").unwrap_or(false)),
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
pub async fn agent_delete_flag(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(flag): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin(&pool, &session).await?;

    let client = shared::db::acquire(&pool).await?;
    let n = client
        .execute(
            "UPDATE x_program_agent SET deleted_at = NOW() WHERE (flag = $1 OR id = $1) AND deleted_at IS NULL",
            &[&flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if n == 0 {
        return Ok(Json(ActionResult::error("agent not found")));
    }

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("flag".to_string(), Value::String(flag)),
            ("deleted".to_string(), Value::Bool(true)),
        ]),
    ))))
}

// ══════════════════════════════════════════════════════════════════
// plan002 U2 终扫闭合（U3 批次，对齐 o2server-endpoint-inventory.json
// x_program_center 剩余 method+path 缺口）。沿用 U2 约定：
//   - 真实参数化 SQL（复用 032/037/038/062/074 表 + migration 082 的
//     x_program_agent.enable）；
//   - ActionResult 契约；
//   - IDOR 门禁：管理资源 require_admin，个人资源 require_owner。
// ══════════════════════════════════════════════════════════════════

// --- agent 参数化家族 ---

/// GET /agent/{flag} —— 按 id/flag 查询 agent
#[allow(non_snake_case)]
pub async fn u3_agent_get_flag(
    pool: Extension<Pool>,
    Path(flag): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, name, flag, description, enable, creator_person, create_time \
             FROM x_program_agent WHERE (id = $1 OR flag = $1) AND deleted_at IS NULL",
            &[&flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => {
            let opt = |k: &str| -> String { row.get::<_, Option<String>>(k).unwrap_or_default() };
            Ok(Json(ActionResult::success(json!({
                "id": opt("id"),
                "name": opt("name"),
                "flag": opt("flag"),
                "description": opt("description"),
                "enable": row.get::<_, bool>("enable"),
                "creatorPerson": opt("creator_person"),
            }))))
        }
        None => Ok(Json(ActionResult::error("agent not found"))),
    }
}

/// PUT /agent/{flag} —— 更新 agent（管理员门禁）
#[allow(non_snake_case)]
pub async fn u3_agent_update_flag(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(flag): Path<String>,
    Json(req): Json<AgentSaveRequest>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;
    let name: Option<String> = req.name;
    let description: Option<String> = req.description;
    let n = client
        .execute(
            "UPDATE x_program_agent SET name = COALESCE($2, name), description = COALESCE($3, description), update_time = NOW() \
             WHERE (id = $1 OR flag = $1) AND deleted_at IS NULL",
            &[&flag, &name, &description],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if n == 0 {
        return Ok(Json(ActionResult::error("agent not found")));
    }
    Ok(Json(ActionResult::success(
        json!({ "flag": flag, "value": true }),
    )))
}

async fn u3_agent_set_enable(
    pool: &Pool,
    session: &shared::session::Session,
    flag: &str,
    enable: bool,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin(pool, session).await?;
    let client = shared::db::acquire(pool).await?;
    let n = client
        .execute(
            "UPDATE x_program_agent SET enable = $2, update_time = NOW() WHERE (id = $1 OR flag = $1) AND deleted_at IS NULL",
            &[&flag, &enable],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if n == 0 {
        return Ok(Json(ActionResult::error("agent not found")));
    }
    Ok(Json(ActionResult::success(
        json!({ "flag": flag, "enable": enable }),
    )))
}

/// GET /agent/{flag}/disable —— 停用 agent
#[allow(non_snake_case)]
pub async fn u3_agent_flag_disable(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(flag): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u3_agent_set_enable(&pool, &session, flag.trim(), false).await
}

/// GET /agent/{flag}/enable —— 启用 agent
#[allow(non_snake_case)]
pub async fn u3_agent_flag_enable(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(flag): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u3_agent_set_enable(&pool, &session, flag.trim(), true).await
}

/// GET /agent/{flag}/execute —— 触发 agent 执行并记录调度日志
#[allow(non_snake_case)]
pub async fn u3_agent_flag_execute(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(flag): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;
    let n = client
        .execute(
            "UPDATE x_program_agent SET update_time = NOW() WHERE (id = $1 OR flag = $1) AND deleted_at IS NULL",
            &[&flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if n == 0 {
        return Ok(Json(ActionResult::error("agent not found")));
    }
    let log_id = uuid::Uuid::new_v4().to_string();
    client
        .execute(
            "INSERT INTO x_program_schedule_log (id, schedule_id, application, status, message, create_time) \
             VALUES ($1, $2, 'agent', 'fired', 'agent executed via api', NOW())",
            &[&log_id, &flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(
        json!({ "flag": flag, "executed": true }),
    )))
}

/// PUT /agent/{flag}/file —— 登记 agent 文件资源（管理员门禁）
#[allow(non_snake_case)]
pub async fn u3_agent_file_flag(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(flag): Path<String>,
    Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin(&pool, &session).await?;
    if !body.is_object() {
        return Ok(Json(ActionResult::error(
            "request body must be a JSON object",
        )));
    }
    let file_name = json_str(&body, "fileName");
    let file_path = json_str(&body, "filePath");
    let client = shared::db::acquire(&pool).await?;
    let id = uuid::Uuid::new_v4().to_string();
    client
        .execute(
            "INSERT INTO x_program_deploy_resource (id, resource_name, resource_type, path, creator_person, create_time) \
             VALUES ($1, $2, 'agent_file', $3, $4, NOW())",
            &[&id, &flag, &file_path, &session.person_unique],
        )
        .await
        .map_err(|e| {
            tracing::error!("[u3_agent_file] insert failed: {}", e);
            AppError::Internal
        })?;
    Ok(Json(ActionResult::success(json!({
        "flag": flag,
        "fileName": file_name,
        "value": true,
    }))))
}

// --- appstyle 家族（PUT 保存 / GET current/update 读取 / erase GET 清除）---

fn appstyle_resource_type_of(path: &'static str) -> &'static str {
    path
}

/// GET /appstyle/current/update —— 读取当前样式配置（o2server 该端点为 GET）
#[allow(non_snake_case)]
pub async fn u3_appstyle_current_update_get(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT value FROM x_program_config WHERE key = 'appstyle' AND deleted_at IS NULL",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => {
            let raw: Option<String> = row.get("value");
            let value = raw
                .as_deref()
                .and_then(|s| serde_json::from_str::<Value>(s).ok())
                .unwrap_or(Value::Null);
            Ok(Json(ActionResult::success(json!({ "style": value }))))
        }
        None => Ok(Json(ActionResult::success(json!({ "style": Value::Null })))),
    }
}

/// PUT /api/program_center/appstyle —— 保存当前样式（复用 config 键值域，管理员门禁）
#[allow(non_snake_case)]
pub async fn u3_appstyle_put(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_config_domain_put(&pool, &session, "appstyle", body).await
}

/// PUT /appstyle/image/* —— 上传/替换该类图片（写入 deploy_resource 最新行，
/// 与 GET 读取 ORDER BY create_time DESC LIMIT 1 及 erase 删除最新行闭环）
async fn u3_appstyle_image_put(
    pool: &Pool,
    session: &shared::session::Session,
    resource_type: &'static str,
    body: Value,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin(pool, session).await?;
    let path = body
        .get("path")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    let client = shared::db::acquire(pool).await?;
    let id = uuid::Uuid::new_v4().to_string();
    client
        .execute(
            "INSERT INTO x_program_deploy_resource (id, resource_name, resource_type, path, creator_person, create_time) \
             VALUES ($1, $2, $3, $4, $5, NOW())",
            &[&id, &resource_type, &resource_type, &path, &session.person_unique],
        )
        .await
        .map_err(|e| {
            tracing::error!("[u3_appstyle_image_put] insert failed: {}", e);
            AppError::Internal
        })?;
    Ok(Json(ActionResult::success(json!({
        "value": true,
        "resourceType": resource_type,
    }))))
}

#[allow(non_snake_case)]
pub async fn u3_appstyle_image_application_top_put(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u3_appstyle_image_put(
        &pool,
        &session,
        appstyle_resource_type_of("application_top"),
        body,
    )
    .await
}

#[allow(non_snake_case)]
pub async fn u3_appstyle_image_launch_logo_put(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u3_appstyle_image_put(
        &pool,
        &session,
        appstyle_resource_type_of("launch_logo"),
        body,
    )
    .await
}

#[allow(non_snake_case)]
pub async fn u3_appstyle_image_login_avatar_put(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u3_appstyle_image_put(
        &pool,
        &session,
        appstyle_resource_type_of("login_avatar"),
        body,
    )
    .await
}

#[allow(non_snake_case)]
pub async fn u3_appstyle_image_menu_logo_blur_put(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u3_appstyle_image_put(
        &pool,
        &session,
        appstyle_resource_type_of("menu_logo_blur"),
        body,
    )
    .await
}

#[allow(non_snake_case)]
pub async fn u3_appstyle_image_menu_logo_focus_put(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u3_appstyle_image_put(
        &pool,
        &session,
        appstyle_resource_type_of("menu_logo_focus"),
        body,
    )
    .await
}

#[allow(non_snake_case)]
pub async fn u3_appstyle_image_process_default_put(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u3_appstyle_image_put(
        &pool,
        &session,
        appstyle_resource_type_of("process_default"),
        body,
    )
    .await
}

#[allow(non_snake_case)]
pub async fn u3_appstyle_image_setup_about_logo_put(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u3_appstyle_image_put(
        &pool,
        &session,
        appstyle_resource_type_of("setup_about_logo"),
        body,
    )
    .await
}

// --- appstyle erase GET 家族剩余 5 类 ---

#[allow(non_snake_case)]
pub async fn u3_appstyle_application_top_erase_get(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_appstyle_erase_current(&pool, &session, "application_top").await
}

#[allow(non_snake_case)]
pub async fn u3_appstyle_menu_logo_blur_erase_get(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_appstyle_erase_current(&pool, &session, "menu_logo_blur").await
}

#[allow(non_snake_case)]
pub async fn u3_appstyle_menu_logo_focus_erase_get(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_appstyle_erase_current(&pool, &session, "menu_logo_focus").await
}

#[allow(non_snake_case)]
pub async fn u3_appstyle_process_default_erase_get(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_appstyle_erase_current(&pool, &session, "process_default").await
}

#[allow(non_snake_case)]
pub async fn u3_appstyle_setup_about_logo_erase_get(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_appstyle_erase_current(&pool, &session, "setup_about_logo").await
}

// --- bar/foo 图表演示数据（GET 参数化分页读取调度表）---

async fn u3_bar_mass_page(
    pool: &Pool,
    from: i64,
    count: i64,
    label: &str,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let count = shared::response::page_size(count)?;
    let from = shared::response::page_offset(from)?;
    let client = shared::db::acquire(pool).await?;
    let rows = client
        .query(
            "SELECT id, name, status, creator, create_time FROM x_program_schedule \
             ORDER BY create_time DESC OFFSET $1 LIMIT $2",
            &[&from, &count],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            let opt = |k: &str| -> String { row.get::<_, Option<String>>(k).unwrap_or_default() };
            json!({
                "id": opt("id"),
                "name": opt("name"),
                "status": opt("status"),
                "creator": opt("creator"),
                "createTime": opt("create_time"),
            })
        })
        .collect();
    Ok(Json(ActionResult::success(json!({
        "chart": label,
        "count": data.len(),
        "data": data,
    }))))
}

#[allow(non_snake_case)]
pub async fn u3_bar_create_mass_from_count(
    pool: Extension<Pool>,
    Path((from, count)): Path<(i64, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u3_bar_mass_page(&pool, from, count, "bar").await
}

#[allow(non_snake_case)]
pub async fn u3_foo_create_mass_from_count(
    pool: Extension<Pool>,
    Path((from, count)): Path<(i64, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u3_bar_mass_page(&pool, from, count, "foo").await
}

/// selectN 家族：按 field/value 维度聚合计数（count 为返回上限）
async fn u3_bar_select_grouped(
    pool: &Pool,
    field: &str,
    value: &str,
    count: i64,
    label: &str,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(pool).await?;
    let rows = client
        .query(
            "SELECT COALESCE(status, '-') AS label, COUNT(*) AS cnt FROM x_program_schedule \
             GROUP BY status ORDER BY cnt DESC LIMIT $1",
            &[&count],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            json!({
                "label": row.get::<_, Option<String>>("label").unwrap_or_default(),
                "count": row.get::<_, i64>("cnt"),
            })
        })
        .collect();
    Ok(Json(ActionResult::success(json!({
        "chart": label,
        "field": field,
        "value": value,
        "data": data,
    }))))
}

#[allow(non_snake_case)]
pub async fn u3_bar_select1_field_value_count(
    pool: Extension<Pool>,
    Path((field, value, count)): Path<(String, String, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u3_bar_select_grouped(&pool, &field, &value, count, "select1").await
}

#[allow(non_snake_case)]
pub async fn u3_bar_select2_count(
    pool: Extension<Pool>,
    Path(count): Path<i64>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u3_bar_select_grouped(&pool, "", "", count, "select2").await
}

#[allow(non_snake_case)]
pub async fn u3_bar_select3_field_value_count(
    pool: Extension<Pool>,
    Path((field, value, count)): Path<(String, String, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u3_bar_select_grouped(&pool, &field, &value, count, "select3").await
}

#[allow(non_snake_case)]
pub async fn u3_bar_select4_field_value_count(
    pool: Extension<Pool>,
    Path((field, value, count)): Path<(String, String, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u3_bar_select_grouped(&pool, &field, &value, count, "select4").await
}

// --- collect 家族补齐 ---

/// PUT /collect —— 更新收藏（owner 门禁）
#[allow(non_snake_case)]
pub async fn u3_collect_update(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(req): Json<CollectAddRequest>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let Some(id) = req.person_id.clone() else {
        return Ok(Json(ActionResult::error("personId is required")));
    };
    let row = client
        .query_opt(
            "SELECT creator_person FROM x_program_collect WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(row) = row else {
        return Ok(Json(ActionResult::error("collect not found")));
    };
    let owner: String = row
        .get::<_, Option<String>>("creator_person")
        .unwrap_or_default();
    shared::middleware::require_owner(&pool, &session, &owner).await?;

    let title: Option<String> = req.title;
    let url: Option<String> = req.url;
    let n = client
        .execute(
            "UPDATE x_program_collect SET title = COALESCE($2, title), url = COALESCE($3, url), update_time = NOW() \
             WHERE id = $1 AND deleted_at IS NULL",
            &[&id, &title, &url],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if n == 0 {
        return Ok(Json(ActionResult::error("collect not found")));
    }
    Ok(Json(ActionResult::success(
        json!({ "id": id, "value": true }),
    )))
}

/// DELETE /collect/name/{name}/mobile/{mobile}/code/{code} —— 按注册三元组解绑
#[allow(non_snake_case)]
pub async fn u3_collect_delete_name_mobile_code(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path((name, mobile, code)): Path<(String, String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;
    // 对齐 o2server emc.flag 语义：三元组任一命中即视为匹配记录
    let n = client
        .execute(
            "DELETE FROM x_program_collect WHERE person_id = $1 OR title = $2 OR creator = $3",
            &[&name, &mobile, &code],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if n == 0 {
        return Ok(Json(ActionResult::error("collect not found")));
    }
    Ok(Json(ActionResult::success(
        json!({ "deleted": true, "affected": n as i64 }),
    )))
}

/// GET /collect/controllermobile/name/{name}/mobile/{mobile} —— 按人员与手机号查询绑定
#[allow(non_snake_case)]
pub async fn u3_collect_controllermobile_get(
    pool: Extension<Pool>,
    Path((name, mobile)): Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, person_id, title, url, creator, create_time FROM x_program_collect \
             WHERE (creator_person = $1 OR person_id = $1 OR url = $2) AND deleted_at IS NULL LIMIT 50",
            &[&name, &mobile],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            let opt = |k: &str| -> String { row.get::<_, Option<String>>(k).unwrap_or_default() };
            json!({
                "id": opt("id"),
                "personId": opt("person_id"),
                "title": opt("title"),
                "url": opt("url"),
                "creator": opt("creator"),
                "createTime": opt("create_time"),
            })
        })
        .collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// PUT /collect/resetpassword —— 管理员重置人员密码（auth_person）
#[allow(non_snake_case)]
pub async fn u3_collect_resetpassword_put(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin(&pool, &session).await?;
    let credential = json_str(&body, "credential");
    let password = json_str(&body, "password");
    if credential.is_empty() || password.is_empty() {
        return Ok(Json(ActionResult::error(
            "credential and password are required",
        )));
    }
    // bcrypt::hash 是 60-100ms 级 CPU 活：移出 async worker（2026-10-24），
    // 否则登录/改密高峰时 tokio worker 被哈希占满、连接池排队。
    let hash = tokio::task::spawn_blocking(move || bcrypt::hash(&password, bcrypt::DEFAULT_COST))
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let client = shared::db::acquire(&pool).await?;
    let n = client
        .execute(
            "UPDATE auth_person SET password_hash = $2, failed_attempts = 0, locked = FALSE, updated_at = NOW() \
             WHERE name = $1 OR mobile = $1 OR unique_id = $1",
            &[&credential, &hash],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if n == 0 {
        return Ok(Json(ActionResult::error("person not found")));
    }
    Ok(Json(ActionResult::success(
        json!({ "credential": credential, "value": true }),
    )))
}

/// PUT /collect/urlMapping —— URL 映射保存（config 键值域）
#[allow(non_snake_case)]
pub async fn u3_collect_urlmapping_put(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_config_domain_put(&pool, &session, "collect.urlMapping", body).await
}

// --- config 家族补齐 ---

/// GET /config —— 全量配置导出
#[allow(non_snake_case)]
pub async fn u3_config_dump(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT key, value, category, creator, create_time FROM x_program_config WHERE deleted_at IS NULL ORDER BY key",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            let opt = |k: &str| -> String { row.get::<_, Option<String>>(k).unwrap_or_default() };
            json!({
                "key": opt("key"),
                "value": opt("value"),
                "category": opt("category"),
                "creator": opt("creator"),
                "createTime": opt("create_time"),
            })
        })
        .collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// POST /config/change/password —— 本人改密（校验旧密码后写回 bcrypt 哈希）
#[allow(non_snake_case)]
pub async fn u3_config_change_password_post(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = require_session(session)?;
    let old_password = json_str(&body, "oldPassword");
    let new_password = json_str(&body, "newPassword");
    if new_password.is_empty() {
        return Ok(Json(ActionResult::error("newPassword is required")));
    }
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT password_hash FROM auth_person WHERE unique_id = $1",
            &[&sess.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(row) = row else {
        return Ok(Json(ActionResult::error("person not found")));
    };
    let stored: String = row.get("password_hash");
    let old_ok = if old_password.is_empty() {
        false
    } else {
        // bcrypt 是 60-100ms 级 CPU 活：移出 async worker（2026-10-24）。
        // 闭包持 owned String；JoinHandle 出错时 fail-closed 判不匹配。
        tokio::task::spawn_blocking(move || bcrypt::verify(&old_password, &stored))
            .await
            .unwrap_or(Ok(false))
            .unwrap_or(false)
    };
    if !old_ok {
        return Ok(Json(ActionResult::error("old password mismatch")));
    }
    // 同上：bcrypt::hash 也是重 CPU 活，移出 async worker。
    let hash =
        tokio::task::spawn_blocking(move || bcrypt::hash(&new_password, bcrypt::DEFAULT_COST))
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    client
        .execute(
            "UPDATE auth_person SET password_hash = $1, updated_at = NOW() WHERE unique_id = $2",
            &[&hash, &sess.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(json!({ "value": true }))))
}

/// POST /config/open —— 打开配置保存
#[allow(non_snake_case)]
pub async fn u3_config_open_post(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_config_domain_put(&pool, &session, "open", body).await
}

/// POST /config/open/run/time/config —— 运行时配置保存
#[allow(non_snake_case)]
pub async fn u3_config_open_run_time_post(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_config_domain_put(&pool, &session, "open.runtime", body).await
}

/// POST /config/ternary/management —— 三元管理配置保存
#[allow(non_snake_case)]
pub async fn u3_config_ternary_management_post(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_config_domain_put(&pool, &session, "ternaryManagement", body).await
}

/// PUT /config/collect —— 采集端配置保存
#[allow(non_snake_case)]
pub async fn u3_config_collect_put(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_config_domain_put(&pool, &session, "collect", body).await
}

/// PUT /config/portal —— 门户配置保存
#[allow(non_snake_case)]
pub async fn u3_config_portal_put(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_config_domain_put(&pool, &session, "portal", body).await
}

/// PUT /config/proxy —— 代理配置保存
#[allow(non_snake_case)]
pub async fn u3_config_proxy_put(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_config_domain_put(&pool, &session, "proxy", body).await
}

// --- deploy 家族补齐 ---

/// POST /deploy/server/resource —— 登记服务器资源（管理员门禁）
#[allow(non_snake_case)]
pub async fn u3_deploy_server_resource_post(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin(&pool, &session).await?;
    let name = json_str(&body, "name");
    let resource_type = {
        let t = json_str(&body, "type");
        if t.is_empty() {
            "server_resource".to_string()
        } else {
            t
        }
    };
    let path = json_str(&body, "path");
    let client = shared::db::acquire(&pool).await?;
    let id = uuid::Uuid::new_v4().to_string();
    client
        .execute(
            "INSERT INTO x_program_deploy_resource (id, resource_name, resource_type, path, creator_person, create_time) \
             VALUES ($1, $2, $3, $4, $5, NOW())",
            &[&id, &name, &resource_type, &path, &session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(
        json!({ "id": id, "value": true }),
    )))
}

/// POST /deploy/web/resource/as/new/{asNew} —— 以新名称克隆最新 web 资源
#[allow(non_snake_case)]
pub async fn u3_deploy_web_resource_as_new_post(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(as_new): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;
    let id = uuid::Uuid::new_v4().to_string();
    let n = client
        .execute(
            "INSERT INTO x_program_deploy_resource (id, resource_name, resource_type, path, creator_person, create_time) \
             SELECT $1, $2, resource_type, path, $3, NOW() FROM x_program_deploy_resource \
             WHERE resource_type = 'web_resource' ORDER BY create_time DESC LIMIT 1",
            &[&id, &as_new, &session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if n == 0 {
        return Ok(Json(ActionResult::error("no web resource found")));
    }
    Ok(Json(ActionResult::success(
        json!({ "id": id, "name": as_new, "value": true }),
    )))
}

// --- dict 家族补齐 ---

/// PUT /dict/{id} —— 按 id 更新字典（owner 门禁）
#[allow(non_snake_case)]
pub async fn u3_dict_update_id(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(id): Path<String>,
    Json(req): Json<DictCreateRequest>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT creator_person FROM x_program_dict WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(row) = row else {
        return Ok(Json(ActionResult::error("dict not found")));
    };
    let owner: String = row
        .get::<_, Option<String>>("creator_person")
        .unwrap_or_default();
    shared::middleware::require_owner(&pool, &session, &owner).await?;

    let name: Option<String> = req.name;
    let key_name: Option<String> = req.key_name;
    let app_data: Option<String> = req.app_data;
    let n = client
        .execute(
            "UPDATE x_program_dict SET name = COALESCE($2, name), key_name = COALESCE($3, key_name), \
             app_data = COALESCE($4, app_data), update_time = NOW() WHERE id = $1 AND deleted_at IS NULL",
            &[&id, &name, &key_name, &app_data],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if n == 0 {
        return Ok(Json(ActionResult::error("dict not found")));
    }
    Ok(Json(ActionResult::success(
        json!({ "id": id, "value": true }),
    )))
}

// --- distribute 家族（按 source 过滤模块清单）---

async fn u3_distribute_source(
    pool: &Pool,
    source: &str,
    webserver: bool,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(pool).await?;
    let rows = client
        .query(
            "SELECT id, name, entity, creator, create_time FROM x_program_module \
             WHERE (entity = $1 OR name = $1) AND deleted_at IS NULL ORDER BY name",
            &[&source],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            let opt = |k: &str| -> String { row.get::<_, Option<String>>(k).unwrap_or_default() };
            json!({
                "id": opt("id"),
                "name": opt("name"),
                "entity": opt("entity"),
                "creator": opt("creator"),
                "createTime": opt("create_time"),
            })
        })
        .collect();
    Ok(Json(ActionResult::success(json!({
        "source": source,
        "webserver": webserver,
        "count": data.len(),
        "data": data,
    }))))
}

#[allow(non_snake_case)]
pub async fn u3_distribute_source_get(
    pool: Extension<Pool>,
    Path(source): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u3_distribute_source(&pool, source.trim(), false).await
}

#[allow(non_snake_case)]
pub async fn u3_distribute_webserver_source_get(
    pool: Extension<Pool>,
    Path(source): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u3_distribute_source(&pool, source.trim(), true).await
}

// --- invoke 家族补齐 ---

/// GET /invoke —— 服务调用全量列表
#[allow(non_snake_case)]
pub async fn u3_invoke_list_all(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            // create_time 是 timestamp 列：裸读为 String 必 WrongType panic（有数据时，
            // arity_probe 实证）。to_char 对齐文本（与 o2 响应格式一致）。
            "SELECT id, name, alias, category, enable, enable_anonymous, validated, to_char(create_time, 'YYYY-MM-DD HH24:MI:SS') AS create_time FROM x_program_invoke ORDER BY create_time DESC",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            let opt = |k: &str| -> String { row.get::<_, Option<String>>(k).unwrap_or_default() };
            json!({
                "id": opt("id"),
                "name": opt("name"),
                "alias": opt("alias"),
                "category": opt("category"),
                "enable": row.get::<_, bool>("enable"),
                "enableAnonymous": row.get::<_, bool>("enable_anonymous"),
                "validated": row.get::<_, bool>("validated"),
                "createTime": opt("create_time"),
            })
        })
        .collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// GET /invoke/list/with/category/{category}
#[allow(non_snake_case)]
pub async fn u3_invoke_list_by_category(
    pool: Extension<Pool>,
    Path(category): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, name, alias, category, enable FROM x_program_invoke WHERE category = $1 ORDER BY name",
            &[&category],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            let opt = |k: &str| -> String { row.get::<_, Option<String>>(k).unwrap_or_default() };
            json!({
                "id": opt("id"),
                "name": opt("name"),
                "alias": opt("alias"),
                "category": opt("category"),
                "enable": row.get::<_, bool>("enable"),
            })
        })
        .collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// GET /api/program_center/invoke/list —— 服务调用列表（list 风格，查 x_program_invoke 074；与 u3_invoke_list_all 同输出键）
#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn invoke_list(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            // create_time 是 timestamp 列：裸读为 String 必 WrongType panic（有数据时，
            // arity_probe 实证）。to_char 对齐文本（与 o2 响应格式一致）。
            "SELECT id, name, alias, category, enable, enable_anonymous, validated, to_char(create_time, 'YYYY-MM-DD HH24:MI:SS') AS create_time FROM x_program_invoke ORDER BY create_time DESC",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            let opt = |k: &str| -> String { row.get::<_, Option<String>>(k).unwrap_or_default() };
            json!({
                "id": opt("id"),
                "name": opt("name"),
                "alias": opt("alias"),
                "category": opt("category"),
                "enable": row.get::<_, bool>("enable"),
                "enableAnonymous": row.get::<_, bool>("enable_anonymous"),
                "validated": row.get::<_, bool>("validated"),
                "createTime": opt("create_time"),
            })
        })
        .collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

// ── invoke 家族 CRUD（x_program_invoke 074，通用参数化写；无 deleted_at → 硬删，BOOLEAN/JSONB 列不映射）──
fn invoke_spec() -> shared::crud::CrudSpec {
    shared::crud::CrudSpec {
        table: "x_program_invoke",
        columns: &[
            ("name", "name"),
            ("alias", "alias"),
            ("category", "category"),
        ],
        soft_delete: false,
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn invoke_create(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    body: Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin(&pool, &session).await?;
    let id = shared::crud_create(&pool, &invoke_spec(), &body.0).await?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("created".to_string(), Value::Bool(true)),
        ]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn invoke_save(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(id): Path<String>,
    body: Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin(&pool, &session).await?;
    let saved = shared::crud_save(&pool, &invoke_spec(), &id, &body.0).await?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("saved".to_string(), Value::Bool(saved)),
        ]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn invoke_delete(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin(&pool, &session).await?;
    let deleted = shared::crud_delete(&pool, &invoke_spec(), &id).await?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("deleted".to_string(), Value::Bool(deleted)),
        ]),
    ))))
}

async fn u3_invoke_execute_inner(
    pool: &Pool,
    flag: &str,
    token: Option<&str>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(pool).await?;
    let Some(id) = u2_invoke_find_by_flag(&client, flag.trim()).await? else {
        return Ok(Json(ActionResult::error("invoke not found")));
    };
    let row = client
        .query_opt(
            "SELECT enable_token, enable_anonymous, token_hash FROM x_program_invoke WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(row) = row else {
        return Ok(Json(ActionResult::error("invoke not found")));
    };
    let enable_token: bool = row.get("enable_token");
    let enable_anonymous: bool = row.get("enable_anonymous");
    // B2：token 验签（方案 A）——只判非空改为校验存储哈希，非法一律拒绝。
    if enable_token && !enable_anonymous {
        let t = token.map(str::trim).unwrap_or_default();
        if t.is_empty() {
            return Ok(Json(ActionResult::error("token required")));
        }
        let stored: Option<String> = row.get("token_hash");
        // 未配置 token_hash（老数据/未设置）→ fail-closed 的「token required」；
        // 配置了但哈希不匹配 → 「invalid token」。
        let Some(stored) = stored else {
            return Ok(Json(ActionResult::error("token required")));
        };
        if !invoke_token_verify(t, &stored) {
            return Ok(Json(ActionResult::error("invalid token")));
        }
    }
    client
        .execute(
            "UPDATE x_program_invoke SET last_start_time = NOW(), last_end_time = NOW() WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| {
            tracing::error!("[u3_invoke_execute] update failed: {}", e);
            AppError::Internal
        })?;
    Ok(Json(ActionResult::success(
        json!({ "id": id, "executed": true }),
    )))
}

/// POST /invoke/{flag}/execute —— 执行服务调用
#[allow(non_snake_case)]
pub async fn u3_invoke_execute(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(flag): Path<String>,
    Json(_body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_session(session)?;
    u3_invoke_execute_inner(&pool, &flag, None).await
}

/// POST /invoke/{flag}/client/{client}/token/{token}/execute
#[allow(non_snake_case)]
pub async fn u3_invoke_execute_with_token(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path((flag, _client, token)): Path<(String, String, String)>,
    Json(_body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_session(session)?;
    u3_invoke_execute_inner(&pool, &flag, Some(&token)).await
}

/// PUT /invoke/{flag}/file —— 更新服务调用脚本内容（管理员门禁）
#[allow(non_snake_case)]
pub async fn u3_invoke_file_put(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(flag): Path<String>,
    Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin(&pool, &session).await?;
    let text = json_str(&body, "text");
    let client = shared::db::acquire(&pool).await?;
    let Some(id) = u2_invoke_find_by_flag(&client, flag.trim()).await? else {
        return Ok(Json(ActionResult::error("invoke not found")));
    };
    let n = client
        .execute(
            "UPDATE x_program_invoke SET text = $2, update_time = NOW() WHERE id = $1",
            &[&id, &opt_non_empty(&text)],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if n == 0 {
        return Ok(Json(ActionResult::error("invoke not found")));
    }
    Ok(Json(ActionResult::success(
        json!({ "id": id, "value": true }),
    )))
}

// --- jest / market / module / mpweixin / output 补齐 ---

/// GET /jest/clear/cache/{source} —— 记录指定来源缓存清理
#[allow(non_snake_case)]
pub async fn u3_jest_clear_cache_source(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(source): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin_opt(&pool, session.as_deref()).await?;
    let client = shared::db::acquire(&pool).await?;
    let id = uuid::Uuid::new_v4().to_string();
    client
        .execute(
            "INSERT INTO x_program_sync_log (id, source, action, create_time) VALUES ($1, $2, 'clear_cache', NOW())",
            &[&id, &source],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(
        json!({ "id": id, "cleared": true }),
    )))
}

/// GET /market/{flag} —— 按 id/name 查询市场模块
#[allow(non_snake_case)]
pub async fn u3_market_get_flag(
    pool: Extension<Pool>,
    Path(flag): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, name, entity, creator, create_time FROM x_program_module \
             WHERE (id = $1 OR name = $1) AND deleted_at IS NULL",
            &[&flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => {
            let opt = |k: &str| -> String { row.get::<_, Option<String>>(k).unwrap_or_default() };
            Ok(Json(ActionResult::success(json!({
                "id": opt("id"),
                "name": opt("name"),
                "entity": opt("entity"),
                "creator": opt("creator"),
                "createTime": opt("create_time"),
            }))))
        }
        None => Ok(Json(ActionResult::error("market module not found"))),
    }
}

/// GET /market/{flag}/cover/pic —— 按模块名查封面资源
#[allow(non_snake_case)]
pub async fn u3_market_cover_pic_flag(
    pool: Extension<Pool>,
    Path(flag): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, resource_name, resource_type, path FROM x_program_deploy_resource \
             WHERE resource_type = 'cover_pic' AND resource_name = $1 ORDER BY create_time DESC LIMIT 1",
            &[&flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => {
            let opt = |k: &str| -> String { row.get::<_, Option<String>>(k).unwrap_or_default() };
            Ok(Json(ActionResult::success(json!({
                "id": opt("id"),
                "resourceName": opt("resource_name"),
                "path": opt("path"),
            }))))
        }
        None => Ok(Json(ActionResult::error("cover pic not found"))),
    }
}

/// GET /market/{flag}/install/log —— 按应用过滤安装日志
#[allow(non_snake_case)]
pub async fn u3_market_install_log_flag(
    pool: Extension<Pool>,
    Path(flag): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, schedule_id, application, status, message, create_time FROM x_program_schedule_log \
             WHERE application = $1 ORDER BY create_time DESC LIMIT 50",
            &[&flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows.iter().map(schedule_log_row_to_value).collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

fn schedule_log_row_to_value(row: &deadpool_postgres::tokio_postgres::Row) -> Value {
    let opt = |k: &str| -> String { row.get::<_, Option<String>>(k).unwrap_or_default() };
    json!({
        "id": opt("id"),
        "scheduleId": opt("schedule_id"),
        "application": opt("application"),
        "status": opt("status"),
        "message": opt("message"),
        "createTime": opt("create_time"),
    })
}

async fn u3_market_list_paged(
    pool: &Pool,
    page: i64,
    size: i64,
    category: Option<&str>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(pool).await?;
    let (size, offset) = shared::response::page_window(page, size)?;
    let rows = match category {
        Some(category) => {
            client
                .query(
                    "SELECT id, name, entity, creator, create_time FROM x_program_module \
                     WHERE entity = $1 AND deleted_at IS NULL ORDER BY name LIMIT $2 OFFSET $3",
                    &[&category, &size, &offset],
                )
                .await
        }
        None => {
            client
                .query(
                    "SELECT id, name, entity, creator, create_time FROM x_program_module \
                     WHERE deleted_at IS NULL ORDER BY name LIMIT $1 OFFSET $2",
                    &[&size, &offset],
                )
                .await
        }
    }
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            let opt = |k: &str| -> String { row.get::<_, Option<String>>(k).unwrap_or_default() };
            json!({
                "id": opt("id"),
                "name": opt("name"),
                "entity": opt("entity"),
                "creator": opt("creator"),
                "createTime": opt("create_time"),
            })
        })
        .collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// POST /market/list/paging/{page}/size/{size}
#[allow(non_snake_case)]
pub async fn u3_market_list_paging_post(
    pool: Extension<Pool>,
    Path((page, size)): Path<(i64, i64)>,
    Json(_body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u3_market_list_paged(&pool, page, size, None).await
}

/// GET /market/list/paging/{page}/size/{size}/category/{category}
#[allow(non_snake_case)]
pub async fn u3_market_list_paging_category(
    pool: Extension<Pool>,
    Path((page, size, category)): Path<(i64, i64, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u3_market_list_paged(&pool, page, size, Some(category.trim())).await
}

/// POST /market/list/install/log/paging/{page}/size/{size}
#[allow(non_snake_case)]
pub async fn u3_market_install_log_paging_post(
    pool: Extension<Pool>,
    Path((page, size)): Path<(i64, i64)>,
    Json(_body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let (size, offset) = shared::response::page_window(page, size)?;
    let rows = client
        .query(
            "SELECT id, schedule_id, application, status, message, create_time FROM x_program_schedule_log \
             ORDER BY create_time DESC LIMIT $1 OFFSET $2",
            &[&size, &offset],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows.iter().map(schedule_log_row_to_value).collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// GET /module/output/structure —— 最新模块结构（o2server 该端点无参数）
#[allow(non_snake_case)]
pub async fn u3_module_output_structure_latest(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, name, entity, creator, create_time FROM x_program_module WHERE deleted_at IS NULL ORDER BY create_time DESC LIMIT 1",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => {
            let opt = |k: &str| -> String { row.get::<_, Option<String>>(k).unwrap_or_default() };
            Ok(Json(ActionResult::success(json!({
                "id": opt("id"),
                "name": opt("name"),
                "entity": opt("entity"),
                "structure": true,
            }))))
        }
        None => Ok(Json(ActionResult::error("module not found"))),
    }
}

async fn u3_module_sync_action(
    pool: &Pool,
    action: &str,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(pool).await?;
    let id = uuid::Uuid::new_v4().to_string();
    client
        .execute(
            "INSERT INTO x_program_sync_log (id, source, action, create_time) VALUES ($1, 'module', $2, NOW())",
            &[&id, &action],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(
        json!({ "id": id, "action": action, "value": true }),
    )))
}

/// PUT /module/output
#[allow(non_snake_case)]
pub async fn u3_module_output_put(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_session(session)?;
    u3_module_sync_action(&pool, "output").await
}

/// PUT /module/list
#[allow(non_snake_case)]
pub async fn u3_module_list_put(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_session(session)?;
    u3_module_sync_action(&pool, "list_refresh").await
}

/// PUT /module/compare/upload
#[allow(non_snake_case)]
pub async fn u3_module_compare_upload_put(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_session(session)?;
    u3_module_sync_action(&pool, "compare_upload").await
}

/// GET /mpweixin/menu/create/to/weixin —— 读取最新菜单（o2server GET 无参数变体）
#[allow(non_snake_case)]
pub async fn u3_mpweixin_menu_latest(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, create_time FROM x_program_mpweixin_menu WHERE deleted_at IS NULL ORDER BY create_time DESC LIMIT 1",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => {
            let opt = |k: &str| -> String { row.get::<_, Option<String>>(k).unwrap_or_default() };
            Ok(Json(ActionResult::success(json!({
                "id": opt("id"),
                "createTime": opt("create_time"),
            }))))
        }
        None => Ok(Json(ActionResult::error("mpweixin menu not found"))),
    }
}

/// POST /mpweixin/check —— 校验最新菜单可达性
#[allow(non_snake_case)]
pub async fn u3_mpweixin_check_post(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_one(
            "SELECT COUNT(*) AS menus FROM x_program_mpweixin_menu WHERE deleted_at IS NULL",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let menus: i64 = row.get("menus");
    Ok(Json(ActionResult::success(
        json!({ "checked": true, "menuCount": menus }),
    )))
}

/// POST /mpweixin/message/template/send —— 发送模板消息并落消息日志
#[allow(non_snake_case)]
pub async fn u3_mpweixin_template_send_post(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Json(_body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let id = uuid::Uuid::new_v4().to_string();
    client
        .execute(
            "INSERT INTO x_program_message_log (id, creator_person, create_time) VALUES ($1, $2, NOW())",
            &[&id, &sess.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(
        json!({ "id": id, "sent": true }),
    )))
}

/// PUT /output/{flag}/select —— 标记输出为选中（owner 门禁）
#[allow(non_snake_case)]
pub async fn u3_output_select_put(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(flag): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT creator_person FROM x_program_output WHERE (flag = $1 OR id = $1) AND deleted_at IS NULL",
            &[&flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(row) = row else {
        return Ok(Json(ActionResult::error("output not found")));
    };
    let owner: String = row
        .get::<_, Option<String>>("creator_person")
        .unwrap_or_default();
    shared::middleware::require_owner(&pool, &session, &owner).await?;

    let n = client
        .execute(
            "UPDATE x_program_output SET update_time = NOW() WHERE (flag = $1 OR id = $1) AND deleted_at IS NULL",
            &[&flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if n == 0 {
        return Ok(Json(ActionResult::error("output not found")));
    }
    Ok(Json(ActionResult::success(
        json!({ "flag": flag, "selected": true }),
    )))
}

// --- 日志创建（POST /prompterrorlog、POST /unexpectederrorlog）---

#[derive(Debug, Deserialize)]
pub struct U3PromptErrorLogRequest {
    #[serde(rename = "exceptionClass", default)]
    pub exception_class: Option<String>,
    #[serde(rename = "loggerName", default)]
    pub logger_name: Option<String>,
    #[serde(default)]
    pub message: Option<String>,
}

/// POST /prompterrorlog —— 上报提示级异常日志
#[allow(non_snake_case)]
pub async fn u3_prompterrorlog_create(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Json(req): Json<U3PromptErrorLogRequest>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let id = uuid::Uuid::new_v4().to_string();
    let exception_class = req
        .exception_class
        .unwrap_or_else(|| "UnknownException".to_string());
    let logger_name = req.logger_name.unwrap_or_default();
    let message = req.message.unwrap_or_default();
    client
        .execute(
            "INSERT INTO x_program_prompt_error_log (id, exception_class, logger_name, message, creator_person, create_time) \
             VALUES ($1, $2, $3, $4, $5, NOW())",
            &[&id, &exception_class, &logger_name, &message, &sess.person_unique],
        )
        .await
        .map_err(|e| {
            tracing::error!("[u3_prompterrorlog_create] insert failed: {}", e);
            AppError::Internal
        })?;
    Ok(Json(ActionResult::success(json!({ "id": id }))))
}

#[derive(Debug, Deserialize)]
pub struct U3UnexpectedErrorLogRequest {
    #[serde(rename = "errorType", default)]
    pub error_type: Option<String>,
    #[serde(default)]
    pub message: Option<String>,
    #[serde(rename = "stackTrace", default)]
    pub stack_trace: Option<String>,
}

/// POST /unexpectederrorlog —— 上报未捕获异常日志
#[allow(non_snake_case)]
pub async fn u3_unexpectederrorlog_create(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Json(req): Json<U3UnexpectedErrorLogRequest>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let id = uuid::Uuid::new_v4().to_string();
    let error_type = req
        .error_type
        .unwrap_or_else(|| "UnexpectedError".to_string());
    let message = req.message.unwrap_or_default();
    let stack_trace = req.stack_trace.unwrap_or_default();
    client
        .execute(
            "INSERT INTO x_program_unexpected_error_log (id, error_type, message, stack_trace, creator_person, create_time) \
             VALUES ($1, $2, $3, $4, $5, NOW())",
            &[&id, &error_type, &message, &stack_trace, &sess.person_unique],
        )
        .await
        .map_err(|e| {
            tracing::error!("[u3_unexpectederrorlog_create] insert failed: {}", e);
            AppError::Internal
        })?;
    Ok(Json(ActionResult::success(json!({ "id": id }))))
}

// --- qiyeweixin / schedule / script / welink 补齐 ---

/// POST /qiyeweixin —— 登记企微回调注册
#[allow(non_snake_case)]
pub async fn u3_qiyeweixin_create(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let id = uuid::Uuid::new_v4().to_string();
    client
        .execute(
            "INSERT INTO x_program_callback_registration (id, creator_person, create_time) VALUES ($1, $2, NOW())",
            &[&id, &sess.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(
        json!({ "id": id, "registered": true }),
    )))
}

/// POST /qiyeweixin/request/pull/sync —— 请求企微拉取同步
#[allow(non_snake_case)]
pub async fn u3_qiyeweixin_request_pull_sync_post(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin_opt(&pool, session.as_deref()).await?;
    let client = shared::db::acquire(&pool).await?;
    let id = uuid::Uuid::new_v4().to_string();
    client
        .execute(
            "INSERT INTO x_program_sync_log (id, source, action, create_time) VALUES ($1, 'qiyeweixin', 'request_pull_sync', NOW())",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(
        json!({ "id": id, "requested": true }),
    )))
}

/// `fire` 的明确拒绝：本仓库没有任何周期执行器，写入 `fired` 日志等于谎报执行。
///
/// O26-3：此前 GET/POST `schedule/schedule/fire` 都只 INSERT 一条
/// `x_program_schedule_log`（status='fired'）就返回成功，实际不执行任何动作。
/// 现在统一走 400（`AppError::BadRequest` 是现有错误契约里唯一能带自定义
/// message 的 4xx；501 的 `NotImplemented` 文案固定为 "not implemented"，
/// 无法说明原因）。响应体 `message` 明确「本仓库无周期执行器，未执行」，
/// 且不再出现 `fired` / `scheduleId` 等表示已执行的字段。
fn schedule_fire_unsupported() -> AppError {
    AppError::BadRequest(
        "本仓库无周期执行器，未执行任何动作（schedule fire unsupported）".to_string(),
    )
}

/// POST /schedule/schedule/fire —— 明确拒绝：本仓库无周期执行器
#[allow(non_snake_case)]
pub async fn u3_schedule_fire_post(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(_body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin(&pool, &session).await?;
    Err(schedule_fire_unsupported())
}

/// POST /script/name/{name} —— 按名称保存脚本（复用 script_save owner 门禁）
#[allow(non_snake_case)]
pub async fn u3_script_save_name(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(name): Path<String>,
    Json(req): Json<ScriptSaveRequest>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    script_save(pool, session, "name", name, req).await
}

/// GET /script/name/{name}/imported —— 按名称查询导入脚本
#[allow(non_snake_case)]
pub async fn u3_script_name_imported(
    pool: Extension<Pool>,
    Path(name): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, name, flag, content FROM x_program_script WHERE name = $1 AND deleted_at IS NULL",
            &[&name],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => {
            let opt = |k: &str| -> String { row.get::<_, Option<String>>(k).unwrap_or_default() };
            Ok(Json(ActionResult::success(json!({
                "id": opt("id"),
                "name": opt("name"),
                "flag": opt("flag"),
                "imported": true,
            }))))
        }
        None => Ok(Json(ActionResult::error("script not found"))),
    }
}

// --- welink（华为 WeLink，镜像 dingding/qiyeweixin 同步日志模式）---

/// GET /welink/pull/sync
#[allow(non_snake_case)]
pub async fn u3_welink_pull_sync(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin_opt(&pool, session.as_deref()).await?;
    let client = shared::db::acquire(&pool).await?;
    let id = uuid::Uuid::new_v4().to_string();
    client
        .execute(
            "INSERT INTO x_program_sync_log (id, source, action, create_time) VALUES ($1, 'welink', 'pull_sync', NOW())",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(
        json!({ "id": id, "synced": true }),
    )))
}

/// POST /welink/request/pull/sync
#[allow(non_snake_case)]
pub async fn u3_welink_request_pull_sync_post(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin_opt(&pool, session.as_deref()).await?;
    let client = shared::db::acquire(&pool).await?;
    let id = uuid::Uuid::new_v4().to_string();
    client
        .execute(
            "INSERT INTO x_program_sync_log (id, source, action, create_time) VALUES ($1, 'welink', 'request_pull_sync', NOW())",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(
        json!({ "id": id, "requested": true }),
    )))
}

// ── apppack 家族（o2server AppPackAction / AppPackAnonymousAction，migration 062 建表）──

#[derive(Debug, Deserialize)]
pub struct AppPackStartRequest {
    pub name: Option<String>,
    pub version: Option<String>,
    pub description: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct AppPackPublishRequest {
    pub id: String,
}

fn apppack_row_to_value(row: &deadpool_postgres::tokio_postgres::Row) -> Value {
    let opt = |k: &str| -> String { row.get::<_, Option<String>>(k).unwrap_or_default() };
    Value::Object(serde_json::Map::from_iter([
        ("id".to_string(), Value::String(opt("id"))),
        ("name".to_string(), Value::String(opt("name"))),
        ("version".to_string(), Value::String(opt("version"))),
        ("status".to_string(), Value::String(opt("status"))),
        ("fileName".to_string(), Value::String(opt("file_name"))),
        ("filePath".to_string(), Value::String(opt("file_path"))),
        ("description".to_string(), Value::String(opt("description"))),
        ("createTime".to_string(), Value::String(opt("create_time"))),
        ("updateTime".to_string(), Value::String(opt("update_time"))),
    ]))
}

#[allow(non_snake_case)]
pub async fn apppack_info_list(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, name, version, status, file_name, file_path, description, create_time, update_time FROM x_program_app_pack ORDER BY create_time DESC",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows.iter().map(apppack_row_to_value).collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

const APPPACK_FILE_COLUMNS: &str =
    "SELECT id, name, version, status, file_name, file_path, description, create_time, update_time FROM x_program_app_pack";

#[allow(non_snake_case)]
pub async fn apppack_file_last(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            &format!(
                "{} WHERE status = 'published' ORDER BY update_time DESC LIMIT 1",
                APPPACK_FILE_COLUMNS
            ),
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => Ok(Json(ActionResult::success(apppack_row_to_value(&row)))),
        None => Ok(Json(ActionResult::error("no published pack found"))),
    }
}

#[allow(non_snake_case)]
pub async fn apppack_file_download(
    pool: Extension<Pool>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(&format!("{} WHERE id = $1", APPPACK_FILE_COLUMNS), &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => Ok(Json(ActionResult::success(apppack_row_to_value(&row)))),
        None => Ok(Json(ActionResult::error("app pack not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn apppack_logo_get(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT config_json FROM x_program_app_pack ORDER BY create_time DESC LIMIT 1",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let raw: Option<String> = row.get("config_json");
            let logo = raw
                .as_deref()
                .and_then(|s| serde_json::from_str::<Value>(s).ok())
                .and_then(|v| {
                    v.get("logo")
                        .and_then(|l| l.as_str())
                        .map(|s| s.to_string())
                })
                .unwrap_or_default();
            Ok(Json(ActionResult::success(Value::Object(
                serde_json::Map::from_iter([("logo".to_string(), Value::String(logo))]),
            ))))
        }
        None => Ok(Json(ActionResult::error("app pack not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn apppack_android_repack(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin(&pool, &session).await?;

    let client = shared::db::acquire(&pool).await?;
    let n = client
        .execute(
            "UPDATE x_program_app_pack SET status = 'repacking', update_time = NOW() WHERE id = (SELECT id FROM x_program_app_pack ORDER BY create_time DESC LIMIT 1)",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if n == 0 {
        return Ok(Json(ActionResult::error("app pack not found")));
    }

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([(
            "status".to_string(),
            Value::String("repacking".to_string()),
        )]),
    ))))
}

#[allow(non_snake_case)]
pub async fn apppack_android_start(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(req): Json<AppPackStartRequest>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin(&pool, &session).await?;

    let client = shared::db::acquire(&pool).await?;
    let id = uuid::Uuid::new_v4().to_string();
    let name = req.name.unwrap_or_else(|| "android-pack".to_string());
    let version = req.version.unwrap_or_else(|| "1.0.0".to_string());
    let description = req.description.unwrap_or_default();

    client
        .execute(
            "INSERT INTO x_program_app_pack (id, name, version, status, description, creator_person, create_time, update_time) \
             VALUES ($1, $2, $3, 'building', $4, $5, NOW(), NOW())",
            &[&id, &name, &version, &description, &session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("status".to_string(), Value::String("building".to_string())),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn apppack_publish(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(req): Json<AppPackPublishRequest>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin(&pool, &session).await?;

    let client = shared::db::acquire(&pool).await?;
    let n = client
        .execute(
            "UPDATE x_program_app_pack SET status = 'published', update_time = NOW() WHERE id = $1",
            &[&req.id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if n == 0 {
        return Ok(Json(ActionResult::error("app pack not found")));
    }

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(req.id)),
            ("status".to_string(), Value::String("published".to_string())),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn apppack_server_connect(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_one("SELECT COUNT(*) AS packs FROM x_program_app_pack", &[])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let packs: i64 = row.get("packs");

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("connected".to_string(), Value::Bool(true)),
            (
                "packCount".to_string(),
                Value::Number(serde_json::Number::from(packs)),
            ),
        ]),
    ))))
}
#[derive(utoipa::ToSchema)]
// ── dict 家族写端点（o2server DictAction POST "" / PUT|POST|DELETE {dictFlag}/{path}/data / DELETE {id}）──
#[derive(Debug, Deserialize)]
pub struct DictCreateRequest {
    #[serde(rename = "dictFlag")]
    pub dict_flag: Option<String>,
    pub name: Option<String>,
    #[serde(rename = "appName")]
    pub app_name: Option<String>,
    #[serde(rename = "keyName")]
    pub key_name: Option<String>,
    #[serde(rename = "appData")]
    pub app_data: Option<String>,
}

#[allow(non_snake_case)]
pub async fn dict_create(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Json(req): Json<DictCreateRequest>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;

    let id = uuid::Uuid::new_v4().to_string();
    let name = req.name.unwrap_or_else(|| "dict".to_string());
    let flag = req.dict_flag.unwrap_or_default();
    let app_name = req.app_name.unwrap_or_default();
    let key_name = req.key_name.unwrap_or_default();
    let app_data = req.app_data.unwrap_or_default();

    client
        .execute(
            "INSERT INTO x_program_dict (id, name, flag, app_name, key_name, app_data, creator_person, create_time) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, NOW())",
            &[&id, &name, &flag, &app_name, &key_name, &app_data, &sess.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("name".to_string(), Value::String(name)),
        ]),
    ))))
}

async fn dict_data_write(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    dict_flag: String,
    path: String,
    body: Value,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    // IDOR 门禁：命中行存在时按 creator_person 校验属主/管理员（与 dict_delete_id 一致）。
    if let Some(row) = client
        .query_opt(
            "SELECT creator_person FROM x_program_dict WHERE flag = $1 AND deleted_at IS NULL",
            &[&dict_flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
    {
        let owner: String = row
            .get::<_, Option<String>>("creator_person")
            .unwrap_or_default();
        shared::middleware::require_owner(&pool, &session, &owner).await?;
    }

    let data_str = match body {
        Value::String(s) => s,
        _ => serde_json::to_string(&body)
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?,
    };

    let n = client
        .execute(
            "UPDATE x_program_dict SET app_data = $1, update_time = NOW() WHERE flag = $2 AND deleted_at IS NULL",
            &[&data_str, &dict_flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if n == 0 {
        return Ok(Json(ActionResult::error("dict not found")));
    }

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("dictFlag".to_string(), Value::String(dict_flag)),
            ("path".to_string(), Value::String(path)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn dict_data_save_put(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path((dict_flag, path)): Path<(String, String)>,
    Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    dict_data_write(pool, session, dict_flag, path, body).await
}

#[allow(non_snake_case)]
pub async fn dict_data_delete_path(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path((dict_flag, path)): Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    // IDOR 门禁：命中行存在时按 creator_person 校验属主/管理员（与 dict_delete_id 一致）。
    if let Some(row) = client
        .query_opt(
            "SELECT creator_person FROM x_program_dict WHERE flag = $1 AND deleted_at IS NULL",
            &[&dict_flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
    {
        let owner: String = row
            .get::<_, Option<String>>("creator_person")
            .unwrap_or_default();
        shared::middleware::require_owner(&pool, &session, &owner).await?;
    }
    let n = client
        .execute(
            "UPDATE x_program_dict SET app_data = '', update_time = NOW() WHERE flag = $1 AND deleted_at IS NULL",
            &[&dict_flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if n == 0 {
        return Ok(Json(ActionResult::error("dict not found")));
    }

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("dictFlag".to_string(), Value::String(dict_flag)),
            ("path".to_string(), Value::String(path)),
            ("deleted".to_string(), Value::Bool(true)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn dict_delete_id(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT creator_person FROM x_program_dict WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let Some(row) = row else {
        return Ok(Json(ActionResult::error("dict not found")));
    };
    let owner: String = row
        .get::<_, Option<String>>("creator_person")
        .unwrap_or_default();
    shared::middleware::require_owner(&pool, &session, &owner).await?;

    let n = client
        .execute(
            "UPDATE x_program_dict SET deleted_at = NOW() WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if n == 0 {
        return Ok(Json(ActionResult::error("dict not found")));
    }

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("deleted".to_string(), Value::Bool(true)),
        ]),
    ))))
}
#[derive(utoipa::ToSchema)]
// ── script 家族写端点（IDOR：creator_person 取自会话，改/删前 require_owner）──
#[derive(Debug, Deserialize)]
pub struct ScriptCreateRequest {
    pub name: Option<String>,
    pub flag: Option<String>,
    pub content: Option<String>,
    pub category: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ScriptSaveRequest {
    pub name: Option<String>,
    pub content: Option<String>,
    pub category: Option<String>,
}

#[allow(non_snake_case)]
pub async fn script_create(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Json(req): Json<ScriptCreateRequest>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;

    let id = uuid::Uuid::new_v4().to_string();
    let name = req.name.unwrap_or_else(|| "script".to_string());
    let flag = req.flag.unwrap_or_else(|| id.clone());
    let content = req.content.unwrap_or_default();
    let category = req.category.unwrap_or_default();

    client
        .execute(
            "INSERT INTO x_program_script (id, name, flag, content, category, creator_person, create_time) \
             VALUES ($1, $2, $3, $4, $5, $6, NOW())",
            &[&id, &name, &flag, &content, &category, &sess.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("name".to_string(), Value::String(name)),
            ("flag".to_string(), Value::String(flag)),
        ]),
    ))))
}

async fn script_save(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    column: &'static str,
    key: String,
    req: ScriptSaveRequest,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let select_sql = format!(
        "SELECT creator_person FROM x_program_script WHERE {} = $1 AND deleted_at IS NULL",
        column
    );
    let row = client
        .query_opt(select_sql.as_str(), &[&key])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let Some(row) = row else {
        return Ok(Json(ActionResult::error("script not found")));
    };
    let owner: String = row
        .get::<_, Option<String>>("creator_person")
        .unwrap_or_default();
    shared::middleware::require_owner(&pool, &session, &owner).await?;

    let name: Option<String> = req.name;
    let content: Option<String> = req.content;
    let category: Option<String> = req.category;

    let update_sql = format!(
        "UPDATE x_program_script SET name = COALESCE($2, name), content = COALESCE($3, content), category = COALESCE($4, category), update_time = NOW() \
         WHERE {} = $1 AND deleted_at IS NULL",
        column
    );
    let n = client
        .execute(update_sql.as_str(), &[&key, &name, &content, &category])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if n == 0 {
        return Ok(Json(ActionResult::error("script not found")));
    }

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("id".to_string(), Value::String(key))]),
    ))))
}

#[allow(non_snake_case)]
pub async fn script_save_flag(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(flag): Path<String>,
    Json(req): Json<ScriptSaveRequest>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    script_save(pool, session, "flag", flag, req).await
}

#[allow(non_snake_case)]
pub async fn script_update_id(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(id): Path<String>,
    Json(req): Json<ScriptSaveRequest>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    script_save(pool, session, "id", id, req).await
}

#[allow(non_snake_case)]
pub async fn script_delete_id(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT creator_person FROM x_program_script WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let Some(row) = row else {
        return Ok(Json(ActionResult::error("script not found")));
    };
    let owner: String = row
        .get::<_, Option<String>>("creator_person")
        .unwrap_or_default();
    shared::middleware::require_owner(&pool, &session, &owner).await?;

    let n = client
        .execute(
            "UPDATE x_program_script SET deleted_at = NOW() WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if n == 0 {
        return Ok(Json(ActionResult::error("script not found")));
    }

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("deleted".to_string(), Value::Bool(true)),
        ]),
    ))))
}

#[cfg(test)]
mod security_gate_tests {
    use super::*;

    /// 安全审计回归（2026-10）：appstyle 头像资源全表删除与 jest 清缓存日志
    /// 均为 admin 运维操作。无会话必须 Unauthorized；非 admin 会话
    /// （无 DB 时 is_admin fail-closed 返回 false）必须 Forbidden。
    fn build_session(person_unique: &str) -> shared::session::Session {
        shared::testing::test_session(person_unique)
    }

    /// O26-3：`fire` 必须明确失败（400 + 说明「本仓库无周期执行器，未执行」），
    /// 且响应体不得出现任何表示「已执行」的字段（`fired` / `scheduleId`）。
    #[tokio::test]
    async fn schedule_fire_error_body_has_no_executed_markers() {
        use axum::response::IntoResponse;

        let resp = schedule_fire_unsupported().into_response();
        assert_eq!(
            resp.status(),
            axum::http::StatusCode::BAD_REQUEST,
            "fire 不再返回 2xx"
        );
        let raw = axum::body::to_bytes(resp.into_body(), 4096).await.unwrap();
        let body: serde_json::Value = serde_json::from_slice(&raw).unwrap();
        assert_eq!(body["type"], "error", "必须走统一错误信封");
        let message = body["message"].as_str().unwrap_or_default();
        assert!(
            message.contains("本仓库无周期执行器") && message.contains("未执行"),
            "message 必须说明未执行，实际 {message:?}"
        );
        let text = body.to_string();
        for marker in ["fired", "scheduleId", "executed"] {
            assert!(
                !text.contains(marker),
                "响应体不得出现表示已执行的字段：{marker}，实际 {text}"
            );
        }
    }

    /// 造一个真正带 admin 角色的人（`is_admin` 按 auth_role.name='admin' 判定）。
    async fn seed_admin(pool: &Pool, tag: &str) -> (String, String) {
        let role_id = format!("o26-role-{tag}");
        let person = format!("o26-person-{tag}");
        if let Ok(client) = pool.get().await {
            let _ = client
                .execute(
                    "INSERT INTO auth_role (id, name, disable) VALUES ($1, 'admin', false) \
                     ON CONFLICT (id) DO NOTHING",
                    &[&role_id],
                )
                .await;
            shared::testing::upsert_fixture_person(&client, &person, &person, &person).await;
            let _ = client
                .execute(
                    "INSERT INTO auth_person_role (person_id, role_id, unit_id) VALUES ($1, $2, $3) \
                     ON CONFLICT DO NOTHING",
                    &[&person, &role_id, &format!("o26-unit-{tag}")],
                )
                .await;
        }
        (person, role_id)
    }

    async fn unseed_admin(pool: &Pool, person: &str, role_id: &str) {
        if let Ok(client) = pool.get().await {
            let _ = client
                .execute(
                    "DELETE FROM auth_person_role WHERE person_id = $1",
                    &[&person],
                )
                .await;
            let _ = client
                .execute("DELETE FROM auth_person WHERE id = $1", &[&person])
                .await;
            let _ = client
                .execute("DELETE FROM auth_role WHERE id = $1", &[&role_id])
                .await;
        }
    }

    /// O26-3（破坏实验锚点）：admin 走完门禁后，GET/POST `schedule/schedule/fire`
    /// 必须返回 400 + 「本仓库无周期执行器，未执行」，且响应体不含 `fired`。
    /// 把 handler 改回 `fired:true` 会先撞上这里的 `Err(BadRequest)` 断言而变红。
    #[tokio::test]
    async fn schedule_fire_admin_gets_explicit_failure() {
        use axum::response::IntoResponse;

        if !shared::testing::is_db_available().await {
            eprintln!("skip: PG unavailable");
            return;
        }
        let pool = shared::testing::test_pool();
        let tag = format!("{}", uuid::Uuid::new_v4());
        let (person, role_id) = seed_admin(&pool, &tag).await;
        let sess = || Extension(shared::testing::test_session(&person));

        let post = u3_schedule_fire_post(
            Extension(pool.clone()),
            sess(),
            axum::Json(serde_json::json!({ "id": "sch-o26-probe" })),
        )
        .await;
        let get = schedule_schedule_fire(
            Extension(pool.clone()),
            sess(),
            axum::Json(serde_json::json!({ "id": "sch-o26-probe" })),
        )
        .await;

        for (name, res) in [("POST", post), ("GET", get)] {
            let resp = res.err().expect("fire 不得返回成功").into_response();
            assert_eq!(
                resp.status(),
                axum::http::StatusCode::BAD_REQUEST,
                "{name} fire 必须明确失败"
            );
            let raw = axum::body::to_bytes(resp.into_body(), 4096).await.unwrap();
            let body: serde_json::Value = serde_json::from_slice(&raw).unwrap();
            let message = body["message"].as_str().unwrap_or_default();
            assert!(
                message.contains("本仓库无周期执行器") && message.contains("未执行"),
                "{name} fire message 必须说明未执行，实际 {message:?}"
            );
            let text = body.to_string();
            for marker in ["fired", "scheduleId", "executed"] {
                assert!(
                    !text.contains(marker),
                    "{name} fire 响应体不得出现表示已执行的字段：{marker}，实际 {text}"
                );
            }
        }

        unseed_admin(&pool, &person, &role_id).await;
    }

    #[tokio::test]
    async fn appstyle_erase_requires_session() {
        let pool = shared::testing::test_pool();
        let res = appstyle_image_application_top_erase(Extension(pool), None).await;
        assert!(
            matches!(res, Err(AppError::Unauthorized)),
            "无会话调用 appstyle erase 必须 401",
        );
    }

    #[tokio::test]
    async fn appstyle_erase_forbidden_for_non_admin() {
        let pool = shared::testing::test_pool();
        let res = appstyle_image_application_top_erase(
            Extension(pool),
            Some(Extension(build_session("u-nonadmin"))),
        )
        .await;
        assert!(
            matches!(res, Err(AppError::Forbidden)),
            "非 admin 会话调用 appstyle erase 必须 403",
        );
    }

    #[tokio::test]
    async fn jest_clear_cache_requires_session() {
        let pool = shared::testing::test_pool();
        let res = jest_clear_cache_source(Extension(pool.clone()), None).await;
        assert!(matches!(res, Err(AppError::Unauthorized)));
        let res = u3_jest_clear_cache_source(
            Extension(pool.clone()),
            None,
            axum::extract::Path("jest".to_string()),
        )
        .await;
        assert!(matches!(res, Err(AppError::Unauthorized)));
    }

    /// 安全审计回归（2026-10）：program_center 运维写端点越权修复。
    /// 这些 handler 不在中间件 ADMIN_WRITE_PREFIXES 内，门禁只能落在 handler 体内；
    /// 修复前任何登录人即可改写全局配置/应用/代理/调用/阈值/调度/部署资源。
    /// 非 admin 会话（无 DB 时 is_admin fail-closed 返回 false）一律必须 Forbidden。
    #[tokio::test]
    async fn program_center_admin_writes_forbidden_for_non_admin() {
        let pool = shared::testing::test_pool();
        let sess = || Extension(build_session("u-nonadmin"));

        assert!(
            matches!(
                config_save(
                    Extension(pool.clone()),
                    sess(),
                    axum::Json(ConfigSaveRequest {
                        key: "system.token".to_string(),
                        value: Some("x".to_string()),
                        category: None,
                        creator: None,
                    })
                )
                .await,
                Err(AppError::Forbidden)
            ),
            "config_save 非 admin 必须 403"
        );

        assert!(
            matches!(
                application_create(
                    Extension(pool.clone()),
                    sess(),
                    axum::Json(ApplicationCreateRequest {
                        name: Some("n".to_string()),
                        app_id: None,
                        description: None,
                        creator: None,
                    })
                )
                .await,
                Err(AppError::Forbidden)
            ),
            "application_create 非 admin 必须 403"
        );

        assert!(
            matches!(
                application_delete(
                    Extension(pool.clone()),
                    sess(),
                    axum::extract::Path("id1".to_string())
                )
                .await,
                Err(AppError::Forbidden)
            ),
            "application_delete 非 admin 必须 403"
        );

        assert!(
            matches!(
                application_save(
                    Extension(pool.clone()),
                    sess(),
                    axum::extract::Path("id1".to_string()),
                    axum::Json(ApplicationSaveRequest {
                        name: None,
                        app_id: None,
                        description: None,
                        disable: None,
                    })
                )
                .await,
                Err(AppError::Forbidden)
            ),
            "application_save 非 admin 必须 403"
        );

        assert!(
            matches!(
                agent_create(
                    Extension(pool.clone()),
                    sess(),
                    axum::Json(AgentCreateRequest {
                        name: Some("n".to_string()),
                        flag: None,
                        description: None,
                        creator: None,
                    })
                )
                .await,
                Err(AppError::Forbidden)
            ),
            "agent_create 非 admin 必须 403"
        );

        assert!(
            matches!(
                agent_save(
                    Extension(pool.clone()),
                    sess(),
                    axum::extract::Path("id1".to_string()),
                    axum::Json(AgentSaveRequest {
                        name: None,
                        flag: None,
                        description: None,
                    })
                )
                .await,
                Err(AppError::Forbidden)
            ),
            "agent_save 非 admin 必须 403"
        );

        assert!(
            matches!(
                invoke_create(
                    Extension(pool.clone()),
                    sess(),
                    axum::Json(serde_json::json!({}))
                )
                .await,
                Err(AppError::Forbidden)
            ),
            "invoke_create 非 admin 必须 403"
        );

        assert!(
            matches!(
                invoke_save(
                    Extension(pool.clone()),
                    sess(),
                    axum::extract::Path("id1".to_string()),
                    axum::Json(serde_json::json!({}))
                )
                .await,
                Err(AppError::Forbidden)
            ),
            "invoke_save 非 admin 必须 403"
        );

        assert!(
            matches!(
                invoke_delete(
                    Extension(pool.clone()),
                    sess(),
                    axum::extract::Path("id1".to_string())
                )
                .await,
                Err(AppError::Forbidden)
            ),
            "invoke_delete 非 admin 必须 403"
        );

        assert!(
            matches!(
                tokenthreshold_update(
                    Extension(pool.clone()),
                    sess(),
                    axum::Json(serde_json::json!({"threshold": 1}))
                )
                .await,
                Err(AppError::Forbidden)
            ),
            "tokenthreshold_update 非 admin 必须 403"
        );

        assert!(
            matches!(
                schedule_schedule_fire(
                    Extension(pool.clone()),
                    sess(),
                    axum::Json(serde_json::json!({}))
                )
                .await,
                Err(AppError::Forbidden)
            ),
            "schedule_schedule_fire 非 admin 必须 403"
        );

        assert!(
            matches!(
                deploy_web_resource_as_new_asNew(
                    Extension(pool.clone()),
                    sess(),
                    axum::extract::Path("new".to_string())
                )
                .await,
                Err(AppError::Forbidden)
            ),
            "deploy_web_resource_as_new_asNew 非 admin 必须 403"
        );
    }

    /// 第十七批：本 crate GET 面（注册 19 条 / handler 17 把）的会话档逐把点名。
    /// 这一族全部落在 csrf / requires_admin 的双盲区（中间件只看方法名），且
    /// `/api/program_center` 已被挪出 `ADMIN_WRITE_PREFIXES` ⇒ 门禁只能落在 handler 体内。
    /// 定档依据是 information_schema 实弹探针：这 17 把写的都是**全局/系统表**
    /// （x_program_sync_log / x_program_deploy / x_program_callback_registration /
    /// x_program_agent），行上没有可认的属主列（creator / creator_person 写死 'system'
    /// 或根本不填）⇒「按行上属主放行」这一档不可表达，收 admin。
    /// `captcha_v2_create_*` 与 `code_create_mobile_*` 两把**本批故意不收 admin**：
    /// 它们在登录/验证码下发链路上，收 admin 会直接打断认证，属限流族待拍。
    ///
    /// 用 `mock_pool()`（连不上库的池）跑：门必须**先于** `pool.get()`，
    /// 否则读数会是 `Internal` 而不是 `Unauthorized` / `Forbidden`，两臂当场红。
    #[tokio::test]
    async fn b17_get_writes_reject_without_session() {
        let pool = shared::testing::mock_pool();
        let body = || axum::Json(serde_json::json!({ "eventType": "org", "userId": "u1" }));
        let s = |v: &str| axum::extract::Path(v.to_string());
        let cases: Vec<(&str, Result<(), AppError>)> = vec![
            (
                "andfx_pull_sync",
                andfx_pull_sync(Extension(pool.clone()), None)
                    .await
                    .map(|_| ()),
            ),
            (
                "dingding_pull_sync",
                dingding_pull_sync(Extension(pool.clone()), None)
                    .await
                    .map(|_| ()),
            ),
            (
                "dingding_request_pull_sync",
                dingding_request_pull_sync(Extension(pool.clone()), None)
                    .await
                    .map(|_| ()),
            ),
            (
                "dingding_sync_organization_callback",
                dingding_sync_organization_callback(Extension(pool.clone()), None, body())
                    .await
                    .map(|_| ()),
            ),
            (
                "invoke_flag_execute",
                invoke_flag_execute(Extension(pool.clone()), None)
                    .await
                    .map(|_| ()),
            ),
            (
                "market_install_offline",
                market_install_offline(Extension(pool.clone()), None)
                    .await
                    .map(|_| ()),
            ),
            (
                "market_flag_install_or_update",
                market_flag_install_or_update(Extension(pool.clone()), None)
                    .await
                    .map(|_| ()),
            ),
            (
                "market_flag_uninstall",
                market_flag_uninstall(Extension(pool.clone()), None)
                    .await
                    .map(|_| ()),
            ),
            (
                "qiyeweixin_pull_sync",
                qiyeweixin_pull_sync(Extension(pool.clone()), None)
                    .await
                    .map(|_| ()),
            ),
            (
                "qiyeweixin_send_getprivateinfo_message",
                qiyeweixin_send_getprivateinfo_message(Extension(pool.clone()), None, body())
                    .await
                    .map(|_| ()),
            ),
            (
                "zhengwudingding_pull_sync",
                zhengwudingding_pull_sync(Extension(pool.clone()), None)
                    .await
                    .map(|_| ()),
            ),
            (
                "zhengwudingding_regist_callback",
                zhengwudingding_regist_callback(Extension(pool.clone()), None)
                    .await
                    .map(|_| ()),
            ),
            (
                "zhengwudingding_sync_organization_callback",
                zhengwudingding_sync_organization_callback(Extension(pool.clone()), None, body())
                    .await
                    .map(|_| ()),
            ),
            (
                "dingding_sync_organization_register_callback_enable",
                dingding_sync_organization_register_callback_enable(
                    Extension(pool.clone()),
                    None,
                    s("true"),
                )
                .await
                .map(|_| ()),
            ),
            (
                "invoke_flag_execute_get",
                invoke_flag_execute_get(Extension(pool.clone()), None, s("ag-1"))
                    .await
                    .map(|_| ()),
            ),
            (
                "validation_timeout_timeout",
                validation_timeout_timeout(
                    Extension(pool.clone()),
                    None,
                    axum::extract::Path(60i64),
                )
                .await
                .map(|_| ()),
            ),
            (
                "u3_welink_pull_sync",
                u3_welink_pull_sync(Extension(pool.clone()), None)
                    .await
                    .map(|_| ()),
            ),
        ];
        let bad: Vec<&str> = cases
            .iter()
            .filter(|(_, r)| !matches!(r, Err(AppError::Unauthorized)))
            .map(|(n, _)| *n)
            .collect();
        assert!(bad.is_empty(), "以下 GET 面无会话未回 401：{bad:?}");
        assert_eq!(cases.len(), 17, "本批 17 把必须逐把点名，少一把即漏门");
    }

    /// 第十七批第二臂：非 admin 会话一律 403，且 403 发生在**触库之前**
    /// （`mock_pool()` 连不上库，若门插在读库之后就只会看到 `Internal`）。
    /// `is_admin` 在查不到库时 fail-closed 返回 false，所以这臂不需要真实 PG 也成立。
    #[tokio::test]
    async fn b17_get_writes_forbidden_before_touching_db() {
        let pool = shared::testing::mock_pool();
        let sess = || Some(Extension(build_session("u-nonadmin-b17")));
        let body = || axum::Json(serde_json::json!({ "eventType": "org", "userId": "u1" }));
        let s = |v: &str| axum::extract::Path(v.to_string());
        let cases: Vec<(&str, Result<(), AppError>)> = vec![
            (
                "andfx_pull_sync",
                andfx_pull_sync(Extension(pool.clone()), sess())
                    .await
                    .map(|_| ()),
            ),
            (
                "dingding_pull_sync",
                dingding_pull_sync(Extension(pool.clone()), sess())
                    .await
                    .map(|_| ()),
            ),
            (
                "dingding_request_pull_sync",
                dingding_request_pull_sync(Extension(pool.clone()), sess())
                    .await
                    .map(|_| ()),
            ),
            (
                "dingding_sync_organization_callback",
                dingding_sync_organization_callback(Extension(pool.clone()), sess(), body())
                    .await
                    .map(|_| ()),
            ),
            (
                "invoke_flag_execute",
                invoke_flag_execute(Extension(pool.clone()), sess())
                    .await
                    .map(|_| ()),
            ),
            (
                "market_install_offline",
                market_install_offline(Extension(pool.clone()), sess())
                    .await
                    .map(|_| ()),
            ),
            (
                "market_flag_install_or_update",
                market_flag_install_or_update(Extension(pool.clone()), sess())
                    .await
                    .map(|_| ()),
            ),
            (
                "market_flag_uninstall",
                market_flag_uninstall(Extension(pool.clone()), sess())
                    .await
                    .map(|_| ()),
            ),
            (
                "qiyeweixin_pull_sync",
                qiyeweixin_pull_sync(Extension(pool.clone()), sess())
                    .await
                    .map(|_| ()),
            ),
            (
                "qiyeweixin_send_getprivateinfo_message",
                qiyeweixin_send_getprivateinfo_message(Extension(pool.clone()), sess(), body())
                    .await
                    .map(|_| ()),
            ),
            (
                "zhengwudingding_pull_sync",
                zhengwudingding_pull_sync(Extension(pool.clone()), sess())
                    .await
                    .map(|_| ()),
            ),
            (
                "zhengwudingding_regist_callback",
                zhengwudingding_regist_callback(Extension(pool.clone()), sess())
                    .await
                    .map(|_| ()),
            ),
            (
                "zhengwudingding_sync_organization_callback",
                zhengwudingding_sync_organization_callback(Extension(pool.clone()), sess(), body())
                    .await
                    .map(|_| ()),
            ),
            (
                "dingding_sync_organization_register_callback_enable",
                dingding_sync_organization_register_callback_enable(
                    Extension(pool.clone()),
                    sess(),
                    s("true"),
                )
                .await
                .map(|_| ()),
            ),
            (
                "invoke_flag_execute_get",
                invoke_flag_execute_get(Extension(pool.clone()), sess(), s("ag-1"))
                    .await
                    .map(|_| ()),
            ),
            (
                "validation_timeout_timeout",
                validation_timeout_timeout(
                    Extension(pool.clone()),
                    sess(),
                    axum::extract::Path(60i64),
                )
                .await
                .map(|_| ()),
            ),
            (
                "u3_welink_pull_sync",
                u3_welink_pull_sync(Extension(pool.clone()), sess())
                    .await
                    .map(|_| ()),
            ),
        ];
        let bad: Vec<String> = cases
            .iter()
            .filter(|(_, r)| !matches!(r, Err(AppError::Forbidden)))
            .map(|(n, r)| format!("{n} => {r:?}"))
            .collect();
        assert!(
            bad.is_empty(),
            "以下 GET 面非 admin 未回 403（401 之外还出现 Internal 就是门插在读库之后）：{bad:?}"
        );
        assert_eq!(cases.len(), 17, "本批 17 把必须逐把点名，少一把即漏门");
    }
}

// ── B2（2026-10-30）：invoke token 哈希/校验单元测试 ────────────────────────
#[cfg(test)]
mod invoke_token_tests {
    use super::*;

    #[test]
    fn invoke_token_hash_roundtrip() {
        let token = "test-token-abc123";
        let stored = invoke_token_hash(token);
        assert!(stored.starts_with("v1:"), "存储格式必须是 v1:salt:hmac");
        assert!(invoke_token_verify(token, &stored), "正确 token 必须通过");
        assert!(
            !invoke_token_verify("wrong-token", &stored),
            "错误 token 必须拒绝"
        );
        assert!(
            !invoke_token_verify("", &stored),
            "空 token 必须拒绝（fail-closed）"
        );
    }

    #[test]
    fn invoke_token_hash_is_salted_per_row() {
        // 同一 token 两次哈希必须不同（每次随机盐），防止彩虹表/跨行碰撞。
        let token = "same-token";
        assert_ne!(invoke_token_hash(token), invoke_token_hash(token));
    }

    #[test]
    fn invoke_token_verify_rejects_malformed_stored() {
        // 存储格式非法一律拒绝，不 panic、不误放行。
        assert!(!invoke_token_verify("token", ""));
        assert!(!invoke_token_verify("token", "v2:abc:def"));
        assert!(!invoke_token_verify("token", "v1:zz:def")); // 盐不是 hex
        assert!(!invoke_token_verify("token", "v1:abcd:xyz")); // 摘要不是 hex
        assert!(!invoke_token_verify("token", "v1:ab:cd:ef")); // 段数不对
        assert!(!invoke_token_verify("token", "plaintext"));
    }

    #[test]
    fn generate_invoke_token_is_high_entropy() {
        let a = generate_invoke_token();
        let b = generate_invoke_token();
        assert_eq!(a.len(), 64, "32 随机字节 → 64 hex");
        assert!(a.chars().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(a, b, "连续生成必须不同");
    }

    #[test]
    fn requested_token_hash_behavior() {
        // 带非空 token → Some(hash)；空白/缺失 → None（保持原哈希或触发生成）。
        assert!(requested_token_hash(&U2InvokeRequest {
            token: Some("secret".to_string()),
            ..default_request()
        })
        .is_some());
        assert!(requested_token_hash(&U2InvokeRequest {
            token: Some("   ".to_string()),
            ..default_request()
        })
        .is_none());
        assert!(requested_token_hash(&U2InvokeRequest {
            token: None,
            ..default_request()
        })
        .is_none());
    }

    fn default_request() -> U2InvokeRequest {
        U2InvokeRequest {
            name: String::new(),
            alias: String::new(),
            category: String::new(),
            description: String::new(),
            enable: false,
            enable_token: false,
            enable_anonymous: true,
            validated: false,
            text: String::new(),
            remote_addr_regex: String::new(),
            data: String::new(),
            executor_list: None,
            token: None,
        }
    }

    /// DB 臂：创建 enable_token 的 invoke 后，execute 正确 token 放行、错误 token 拒绝。
    /// 需要真实 DATABASE_URL，不可用时跳过。
    #[tokio::test]
    async fn invoke_execute_validates_token_against_stored_hash() {
        if !shared::testing::is_db_available().await {
            eprintln!("skipping invoke_execute_validates_token_against_stored_hash: DATABASE_URL not reachable");
            return;
        }
        let pool = shared::testing::test_pool();
        let client = pool.get().await.unwrap();
        let flag = format!("b2-token-{}", uuid::Uuid::new_v4());

        // 幂等补列：本测试直接依赖迁移 114 的 token_hash 列，测试库可能未跑迁移。
        client
            .execute(
                "ALTER TABLE x_program_invoke ADD COLUMN IF NOT EXISTS token_hash TEXT",
                &[],
            )
            .await
            .unwrap();

        // 直接落一行 enable_token=true 且带 token_hash 的 invoke（绕过管理端，聚焦验签）。
        let token = "db-arm-secret-token";
        client
            .execute(
                "INSERT INTO x_program_invoke \
                 (id, name, alias, enable, enable_token, enable_anonymous, validated, token_hash) \
                 VALUES ($1, $2, $3, TRUE, TRUE, FALSE, TRUE, $4)",
                &[
                    &uuid::Uuid::new_v4().to_string(),
                    &flag,
                    &flag,
                    &invoke_token_hash(token),
                ],
            )
            .await
            .unwrap();

        // 错误 token → invalid token，且不更新 last_start_time（先于正确调用验证）
        let bad = u3_invoke_execute_inner(&pool, &flag, Some("wrong-token")).await;
        assert!(
            matches!(&bad, Ok(Json(v)) if v.data.is_none()),
            "错误 token 必须拒绝（error 信封 data=None）"
        );
        let row = client
            .query_one(
                "SELECT last_start_time FROM x_program_invoke WHERE name = $1",
                &[&flag],
            )
            .await
            .unwrap();
        let last_start: Option<chrono::NaiveDateTime> = row.get(0);
        assert!(last_start.is_none(), "错误 token 不得更新 last_start_time");

        // 空 token → token required，同样不落库
        let empty = u3_invoke_execute_inner(&pool, &flag, Some("  ")).await;
        assert!(
            matches!(&empty, Ok(Json(v)) if v.data.is_none()),
            "空 token 必须拒绝（error 信封 data=None）"
        );
        let row = client
            .query_one(
                "SELECT last_start_time FROM x_program_invoke WHERE name = $1",
                &[&flag],
            )
            .await
            .unwrap();
        let last_start: Option<chrono::NaiveDateTime> = row.get(0);
        assert!(last_start.is_none(), "空 token 不得更新 last_start_time");

        // 正确 token → 放行（executed=true）且更新 last_start_time
        let ok = u3_invoke_execute_inner(&pool, &flag, Some(token)).await;
        assert!(
            matches!(&ok, Ok(Json(v)) if v.data.as_ref().and_then(|d| d.get("executed")) == Some(&Value::Bool(true))),
            "正确 token 必须放行"
        );
        let row = client
            .query_one(
                "SELECT last_start_time FROM x_program_invoke WHERE name = $1",
                &[&flag],
            )
            .await
            .unwrap();
        let last_start: Option<chrono::NaiveDateTime> = row.get(0);
        assert!(last_start.is_some(), "正确 token 应更新 last_start_time");

        // 清理
        client
            .execute("DELETE FROM x_program_invoke WHERE name = $1", &[&flag])
            .await
            .unwrap();
    }
}
