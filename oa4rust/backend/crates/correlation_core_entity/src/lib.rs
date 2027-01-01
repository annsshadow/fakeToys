// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use axum::{
    Router,
    extract::{Extension, Json, Path},
    routing::{delete, get, post},
};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, DatabaseConnection, EntityTrait, ExprTrait,
    QueryFilter, QueryOrder, QuerySelect, Set,
};
use serde_json::Value;
use shared::{error::AppError, response::ActionResult};

pub mod dto;
pub mod entities;
pub mod routes;

use crate::dto::data_list_row::DataListRow;
use entities::correlation;

/// 安全审计（round4-b83）：correlation 实体 2 把 sea_orm CRUD 真写收"会话存在档"门禁。
/// 无会话（Option<Extension<Session>> = None）→ 401，门置于首个 DB 访问
/// （`ActiveModel::insert/delete` / `Entity::find_by_id().one()`）之前，杜绝匿名写
/// `correlation` 表。这些是 sea_orm ORM 写，审计尺子"含写"指标不可见
/// （ORM-blindness，§五 尺子缺陷 28），R7 降但含写不变属预期。
fn require_session(
    session: Option<Extension<shared::session::Session>>,
) -> Result<shared::session::Session, AppError> {
    session.map(|Extension(s)| s).ok_or(AppError::Unauthorized)
}

/// 管理员判定（与 bbs_core_entity::is_admin_db 同一条 SQL）。
/// 关联表无 creator/owner 列, delete_by_id 属全局关联元数据管理面动作,
/// 因此采用 admin-only 门; 不用 source_id 当 owner(它是任意对象 id, 非 person_unique)。
async fn is_admin_db(db: &DatabaseConnection, person_unique: &str) -> bool {
    let sql = format!(
        "SELECT EXISTS(SELECT 1 FROM auth_person p LEFT JOIN auth_person_role pr ON pr.person_id = p.id LEFT JOIN auth_role r ON r.id = pr.role_id WHERE p.id = {} AND r.name = 'admin' AND r.deleted_at IS NULL AND r.disable = false) AS is_admin",
        shared::identity::resolve_expr("$1")
    );
    let row = db
        .query_one_raw(sea_orm::Statement::from_sql_and_values(
            sea_orm::DbBackend::Postgres,
            sql,
            vec![person_unique.into()],
        ))
        .await;
    match row {
        Ok(Some(row)) => row.try_get::<bool>("", "is_admin").unwrap_or(false),
        _ => false,
    }
}

// 关联实体 - 表示两个对象之间的关系
#[derive(serde::Serialize, serde::Deserialize, Debug, Clone)]
pub struct Correlation {
    pub id: String,
    pub source_type: String,
    pub source_id: String,
    pub target_type: String,
    pub target_id: String,
    pub weight: i32,
}

/// 获取关联列表
/// 从数据库查询 x_corr_c_correlation 表
pub async fn list(
    db: Extension<DatabaseConnection>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let models = correlation::Entity::find()
        .order_by_desc(correlation::Column::CreateTime)
        .limit(20)
        .all(&db.0)
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = models
        .iter()
        .map(|m| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(m.id.clone())),
                (
                    "sourceType".to_string(),
                    Value::String(m.source_type.clone()),
                ),
                ("sourceId".to_string(), Value::String(m.source_id.clone())),
                (
                    "targetType".to_string(),
                    Value::String(m.target_type.clone()),
                ),
                ("targetId".to_string(), Value::String(m.target_id.clone())),
                (
                    "weight".to_string(),
                    Value::Number(serde_json::Number::from(m.weight)),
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

/// 按类型查询关联
/// 根据 source_type 和 source_id 查询相关关联
pub async fn list_by_source(
    db: Extension<DatabaseConnection>,
    axum::extract::Path((source_type, source_id)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let models = correlation::Entity::find()
        .filter(
            correlation::Column::SourceType
                .eq(&source_type)
                .and(correlation::Column::SourceId.eq(&source_id)),
        )
        .order_by_desc(correlation::Column::Weight)
        .limit(20)
        .all(&db.0)
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = models
        .iter()
        .map(|m| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(m.id.clone())),
                (
                    "sourceType".to_string(),
                    Value::String(m.source_type.clone()),
                ),
                ("sourceId".to_string(), Value::String(m.source_id.clone())),
                (
                    "targetType".to_string(),
                    Value::String(m.target_type.clone()),
                ),
                ("targetId".to_string(), Value::String(m.target_id.clone())),
                (
                    "weight".to_string(),
                    Value::Number(serde_json::Number::from(m.weight)),
                ),
            ]))
        })
        .collect();

    Ok(Json(ActionResult::success(
        serde_json::to_value(DataListRow {
            count: data.len(),
            data,
        })
        .expect("DataListRow 必须可序列化"),
    )))
}

#[axum::debug_handler]
pub async fn create(
    db: Extension<DatabaseConnection>,
    session: Option<Extension<shared::session::Session>>,
    Json(payload): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_session(session)?;
    let id = uuid::Uuid::new_v4().to_string();
    let source_type = payload
        .get("sourceType")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    let source_id = payload
        .get("sourceId")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    let target_type = payload
        .get("targetType")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    let target_id = payload
        .get("targetId")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    let weight = shared::input_validation::json_i32_field(&payload, "weight")
        .map_err(|e| AppError::BadRequest(e.to_string()))?
        .unwrap_or(0);

    let active_model = correlation::ActiveModel {
        id: Set(id.clone()),
        source_type: Set(source_type.clone()),
        source_id: Set(source_id.clone()),
        target_type: Set(target_type.clone()),
        target_id: Set(target_id.clone()),
        weight: Set(weight),
        create_time: Set(Some(chrono::Utc::now().naive_utc())),
        deleted_at: Set(None),
    };

    active_model
        .insert(&db.0)
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("sourceType".to_string(), Value::String(source_type)),
            ("sourceId".to_string(), Value::String(source_id)),
            ("targetType".to_string(), Value::String(target_type)),
            ("targetId".to_string(), Value::String(target_id)),
            (
                "weight".to_string(),
                Value::Number(serde_json::Number::from(weight)),
            ),
        ]),
    ))))
}

pub async fn delete_by_id(
    db: Extension<DatabaseConnection>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = require_session(session)?;
    if !is_admin_db(&db.0, &sess.person_unique).await {
        return Err(AppError::Forbidden);
    }
    let model = correlation::Entity::find_by_id(&id)
        .one(&db.0)
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match model {
        Some(m) => {
            let active = correlation::ActiveModel {
                id: Set(m.id.clone()),
                source_type: Set(m.source_type.clone()),
                source_id: Set(m.source_id.clone()),
                target_type: Set(m.target_type.clone()),
                target_id: Set(m.target_id.clone()),
                weight: Set(m.weight),
                create_time: Set(m.create_time),
                deleted_at: Set(Some(chrono::Utc::now().naive_utc())),
            };
            active.update(&db.0).await?;
            Ok(Json(ActionResult::success(
                serde_json::json!({"success": true}),
            )))
        }
        None => Ok(Json(ActionResult::error("correlation not found"))),
    }
}

/// 创建关联核心实体路由
/// 注册以下路由：
/// - /correlation/core/entity/list - 关联列表
/// - /correlation/core/entity/list/by/{sourceType}/{sourceId} - 按类型查询关联
/// - /correlation/core/entity/create - 创建关联
/// - /correlation/core/entity/delete/{id} - 删除关联
pub fn correlation_core_entity_router(db: DatabaseConnection) -> Router {
    Router::new()
        .route("/correlation/core/entity/list", get(list))
        .route(
            "/correlation/core/entity/list/by/{sourceType}/{sourceId}",
            get(list_by_source),
        )
        .route("/correlation/core/entity/create", post(create))
        .route("/correlation/core/entity/delete/{id}", delete(delete_by_id))
        .layer(Extension(db))
}

#[cfg(test)]
mod security_gate_tests_b83;
#[cfg(test)]
#[allow(clippy::module_inception)]
mod tests;
#[cfg(test)]
mod tests_generated;

pub fn router(db: DatabaseConnection) -> axum::Router {
    crate::correlation_core_entity_router(db)
}

#[cfg(test)]
mod t6_numeric_tests {
    #[test]
    fn t543_weight_narrowing_is_bounds_checked() {
        let src = include_str!("lib.rs")
            .split("#[cfg(test)]\nmod t6_numeric_tests")
            .next()
            .unwrap_or("");
        assert!(
            src.contains("i32_in_range")
                || src.contains("i32::try_from")
                || src.contains("json_i32_field"),
            "weight 收窄为 i32 前必须校验范围"
        );
    }
}
