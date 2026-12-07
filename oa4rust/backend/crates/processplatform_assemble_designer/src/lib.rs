// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

#[allow(dead_code, non_snake_case)]
use axum::{
    extract::{Extension, Path, Query},
    Json,
};
use deadpool_postgres::tokio_postgres::Row;
use deadpool_postgres::Pool;
use serde::Deserialize;
use serde_json::Value;
use shared::session::Session;
use shared::{error::AppError, response::ActionResult};

/// 流程平台设计器组装模块
/// 提供流程设计器相关的接口
pub mod routes;
pub mod u2_script;

/// 会话存在档门：无会话（Option<Extension<Session>> = None）→ 401。
fn require_session(session: Option<Extension<Session>>) -> Result<Session, AppError> {
    session.map(|Extension(s)| s).ok_or(AppError::Unauthorized)
}

#[derive(Debug, Deserialize)]
pub struct ListQuery {
    pub page: Option<i64>,
    pub size: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct CreateFlowRequest {
    pub name: Option<String>,
    pub description: Option<String>,
    pub category: Option<String>,
}

/// 创建流程定义
/// 接收请求创建新的流程定义
#[allow(non_snake_case)]
pub async fn create_flow(
    pool: Extension<Pool>,
    session: Option<Extension<Session>>,
    axum::extract::Json(req): Json<CreateFlowRequest>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = require_session(session)?;
    let name = req.name.unwrap_or_default();
    if name.trim().is_empty() {
        return Ok(Json(ActionResult::error("name is required")));
    }

    let client = shared::db::acquire(&pool).await?;
    let id = uuid::Uuid::new_v4().to_string();
    let category = req.category.unwrap_or_default();
    let description = req.description.unwrap_or_default();
    let version = 1i32;
    let creator = sess.person_unique.clone();

    client
        .execute(
            "INSERT INTO x_process_definition (id, name, category, process_definition, version, creator, create_time, update_time) \
             VALUES ($1, $2, $3, $4, $5, $6, NOW(), NOW())",
            &[&id, &name, &category, &description, &version, &creator],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let result = Value::Object(serde_json::Map::from_iter([
        ("id".to_string(), Value::String(id)),
        ("name".to_string(), Value::String(name)),
    ]));

    Ok(Json(ActionResult::success(result)))
}

/// 获取流程定义
/// 根据指定ID获取流程定义
#[allow(non_snake_case)]
pub async fn get_flow(
    pool: Extension<Pool>,
    session: Option<Extension<Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_one(
            "SELECT id, name, category, process_definition, version, creator, \
             create_time::text AS create_time, update_time::text AS update_time \
             FROM x_process_definition WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|_| AppError::NotFound)?;
    guard_read_creator(
        &pool.0,
        &sess,
        row.get::<_, Option<String>>("creator").as_deref(),
    )
    .await?;

    let mut map = serde_json::Map::from_iter([
        ("id".to_string(), Value::String(row.get("id"))),
        ("name".to_string(), Value::String(row.get("name"))),
        (
            "category".to_string(),
            Value::String(row.get::<_, Option<String>>("category").unwrap_or_default()),
        ),
        (
            "version".to_string(),
            Value::Number(serde_json::Number::from(
                row.get::<_, Option<i32>>("version").unwrap_or(0),
            )),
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
        (
            "updateTime".to_string(),
            Value::String(
                row.get::<_, Option<String>>("update_time")
                    .unwrap_or_default(),
            ),
        ),
    ]);
    if let Some(pd) = row
        .get::<_, Option<String>>("process_definition")
        .and_then(|s| serde_json::from_str(&s).ok())
    {
        map.insert("processDefinition".to_string(), pd);
    }
    let result = Value::Object(map);

    Ok(Json(ActionResult::success(result)))
}

/// 获取流程列表
/// 根据指定分类获取流程定义列表
#[allow(non_snake_case)]
pub async fn list_flows(
    pool: Extension<Pool>,
    axum::extract::Path(category): axum::extract::Path<String>,
    Query(params): Query<ListQuery>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let page = params.page.unwrap_or(1).max(1);
    let size = params.size.unwrap_or(20).clamp(1, 100);
    let offset = (page - 1).saturating_mul(size);

    let total: i64 = if category.is_empty() || category == "all" {
        client
            .query_one(
                "SELECT COUNT(*) as count FROM x_process_definition WHERE 1=1",
                &[],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
            .get("count")
    } else {
        client
            .query_one(
                "SELECT COUNT(*) as count FROM x_process_definition WHERE category = $1",
                &[&category],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
            .get("count")
    };

    let rows = if category.is_empty() || category == "all" {
        client
            .query(
                "SELECT id, name, category, status, version, creator, create_time::text AS create_time FROM x_process_definition \
                 WHERE 1=1 ORDER BY create_time DESC LIMIT $1::bigint OFFSET $2::bigint",
                &[&size, &offset],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
    } else {
        client
            .query(
                "SELECT id, name, category, status, version, creator, create_time::text AS create_time FROM x_process_definition \
                 WHERE category = $1 ORDER BY create_time DESC LIMIT $2::bigint OFFSET $3::bigint",
                &[&category, &size, &offset],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
    };

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                (
                    "category".to_string(),
                    Value::String(row.get::<_, Option<String>>("category").unwrap_or_default()),
                ),
                (
                    "version".to_string(),
                    Value::Number(serde_json::Number::from(
                        row.get::<_, Option<i32>>("version").unwrap_or(0),
                    )),
                ),
                (
                    "creator".to_string(),
                    Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default()),
                ),
                (
                    "status".to_string(),
                    Value::String(row.get::<_, Option<String>>("status").unwrap_or_default()),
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

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(total)),
            ),
            (
                "size".to_string(),
                Value::Number(serde_json::Number::from(data.len() as i64)),
            ),
            (
                "page".to_string(),
                Value::Number(serde_json::Number::from(page)),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

/// GET /api/processplatform/assemble/designer（裸根，桌面 ProcessDesigner 配置串引用）：
/// 返回全部流程定义（等价 category=all，取前 100 条）。
#[allow(non_snake_case)]
pub async fn designer_bare_list(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, name, category, version::text AS version, creator, create_time::text AS create_time \
             FROM x_process_definition ORDER BY create_time DESC LIMIT 100",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                (
                    "category".to_string(),
                    Value::String(row.get::<_, Option<String>>("category").unwrap_or_default()),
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

/// 保存流程定义
/// 根据指定ID更新流程定义到数据库
#[allow(non_snake_case)]
pub async fn save_flow(
    pool: Extension<Pool>,
    session: Option<Extension<Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
    axum::extract::Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 第五十七批：保存流程定义=设计面管理动作，收 admin 档（无会话 401 / 非 admin 403）。
    let Some(Extension(sess)) = session else {
        return Err(AppError::Unauthorized);
    };
    require_admin_gate(&pool, &sess).await?;
    let client = shared::db::acquire(&pool).await?;
    let process_definition: Option<Value> = body
        .get("processDefinition")
        .or_else(|| body.get("process_definition"))
        .cloned();
    let process_definition_str: String = process_definition
        .map(|v| serde_json::to_string(&v))
        .transpose()
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .unwrap_or_default();

    let result = client
        .execute(
            "UPDATE x_process_definition SET process_definition = $1, update_time = NOW() WHERE id = $2",
            &[&process_definition_str, &id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("process definition not found")));
    }

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("saved".to_string(), Value::Bool(result > 0)),
            (
                "updatedAt".to_string(),
                Value::String(chrono::Utc::now().to_rfc3339()),
            ),
        ]),
    ))))
}

/// 删除流程定义
/// 根据ID删除指定的流程定义
#[allow(non_snake_case)]
pub async fn delete_flow(
    pool: Extension<Pool>,
    session: Option<Extension<Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 第五十七批：删除流程定义=设计面管理动作，收 admin 档。
    let Some(Extension(sess)) = session else {
        return Err(AppError::Unauthorized);
    };
    require_admin_gate(&pool, &sess).await?;
    let client = shared::db::acquire(&pool).await?;
    let result = client
        .execute("DELETE FROM x_process_definition WHERE id = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("process definition not found")));
    }

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("deleted".to_string(), Value::Bool(result > 0)),
        ]),
    ))))
}

/// 预览流程定义
/// 返回流程定义的预览信息
#[allow(non_snake_case)]
pub async fn preview_flow(
    pool: Extension<Pool>,
    session: Option<Extension<Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT id, name, category, process_definition, creator FROM x_process_definition WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if let Some(row) = row.as_ref() {
        guard_read_creator(
            &pool.0,
            &sess,
            row.get::<_, Option<String>>("creator").as_deref(),
        )
        .await?;
    }

    match row {
        Some(row) => {
            let process_definition: Option<String> = row.get("process_definition");
            let nodes = process_definition
                .as_ref()
                .and_then(|s| serde_json::from_str::<Value>(s).ok())
                .map(|v| v.get("nodes").cloned().unwrap_or(Value::Array(vec![])))
                .unwrap_or(Value::Array(vec![]));
            let edges = process_definition
                .as_ref()
                .and_then(|s| serde_json::from_str::<Value>(s).ok())
                .map(|v| v.get("edges").cloned().unwrap_or(Value::Array(vec![])))
                .unwrap_or(Value::Array(vec![]));

            Ok(Json(ActionResult::success(Value::Object(
                serde_json::Map::from_iter([
                    ("id".to_string(), Value::String(row.get("id"))),
                    ("name".to_string(), Value::String(row.get("name"))),
                    (
                        "preview_url".to_string(),
                        Value::String(format!("/preview/flow/{}", id)),
                    ),
                    ("nodes".to_string(), nodes),
                    ("edges".to_string(), edges),
                ]),
            ))))
        }
        None => Ok(Json(ActionResult::error("process definition not found"))),
    }
}

/// 流程平台设计器组装路由
/// 路由前缀: /api/processplatform/assemble/designer/*
pub fn router(pool: deadpool_postgres::Pool) -> axum::Router {
    routes::router(pool)
}

// ──────────────────────────────────────────────────────────────────────────────
// Helper: generic row_to_data for PP_E_* tables
// ──────────────────────────────────────────────────────────────────────────────
fn row_to_app_data(row: &Row) -> Value {
    Value::Object(serde_json::Map::from_iter([
        ("id".to_string(), Value::String(row.get("xid"))),
        (
            "createTime".to_string(),
            Value::String(row.get("xcreateTime")),
        ),
        (
            "updateTime".to_string(),
            Value::String(row.get("xupdateTime")),
        ),
    ]))
}

/// W7：脚本行 → JSON（列表与详情共用；详情另附 xcode）
fn row_to_script_data(row: &Row) -> Value {
    Value::Object(serde_json::Map::from_iter([
        ("id".to_string(), Value::String(row.get("xid"))),
        (
            "name".to_string(),
            row.get::<_, Option<String>>("xname").into(),
        ),
        (
            "application".to_string(),
            row.get::<_, Option<String>>("xapplication").into(),
        ),
        (
            "updateTime".to_string(),
            row.get::<_, Option<String>>("xupdateTime").into(),
        ),
    ]))
}

fn row_to_basic_data(row: &Row) -> Value {
    Value::Object(serde_json::Map::from_iter([
        ("id".to_string(), Value::String(row.get("xid"))),
        ("name".to_string(), Value::String(row.get("xname"))),
        (
            "createTime".to_string(),
            Value::String(row.get("xcreateTime")),
        ),
        (
            "updateTime".to_string(),
            Value::String(row.get("xupdateTime")),
        ),
    ]))
}

fn row_to_form_data(row: &Row) -> Value {
    Value::Object(serde_json::Map::from_iter([
        ("id".to_string(), Value::String(row.get("xid"))),
        ("name".to_string(), Value::String(row.get("xname"))),
        (
            "application".to_string(),
            Value::String(
                row.get::<_, Option<String>>("xapplication")
                    .unwrap_or_default(),
            ),
        ),
        (
            "createTime".to_string(),
            Value::String(row.get("xcreateTime")),
        ),
        (
            "updateTime".to_string(),
            Value::String(row.get("xupdateTime")),
        ),
    ]))
}

fn row_to_process_data(row: &Row) -> Value {
    Value::Object(serde_json::Map::from_iter([
        ("id".to_string(), Value::String(row.get("xid"))),
        ("name".to_string(), Value::String(row.get("xname"))),
        (
            "application".to_string(),
            Value::String(
                row.get::<_, Option<String>>("xapplication")
                    .unwrap_or_default(),
            ),
        ),
        (
            "createTime".to_string(),
            Value::String(row.get("xcreateTime")),
        ),
        (
            "updateTime".to_string(),
            Value::String(row.get("xupdateTime")),
        ),
    ]))
}

// ──────────────────────────────────────────────────────────────────────────────
// application 管理
// ──────────────────────────────────────────────────────────────────────────────

#[allow(non_snake_case)]
pub async fn application_list(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, xname, xalias, xdescription, \"xapplicationCategory\", xicon, \"xiconHue\", \"xcreatorPerson\", \"xlastUpdateTime\", \"xlastUpdatePerson\", xproperties, \"xcreateTime\", \"xupdateTime\" FROM PP_E_APPLICATION WHERE 1=1 ORDER BY \"xcreateTime\" DESC",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows.iter().map(row_to_app_data).collect();

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(data.len() as i64)),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn application_list_applicationcategory_applicationCategory(
    pool: Extension<Pool>,
    axum::extract::Path(applicationCategory): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, xname, xalias, xdescription, \"xapplicationCategory\", xicon, \"xiconHue\", \"xcreatorPerson\", \"xlastUpdateTime\", \"xlastUpdatePerson\", xproperties, \"xcreateTime\", \"xupdateTime\" FROM PP_E_APPLICATION WHERE \"xapplicationCategory\" = $1 ORDER BY \"xcreateTime\" DESC",
            &[&applicationCategory],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows.iter().map(row_to_app_data).collect();

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(data.len() as i64)),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn application_list_summary(
    _pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("count".to_string(), Value::Number(0.into())),
            ("data".to_string(), Value::Array(vec![])),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn application_list_summary_applicationcategory_applicationCategory(
    _pool: Extension<Pool>,
    axum::extract::Path(_applicationCategory): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("count".to_string(), Value::Number(0.into())),
            ("data".to_string(), Value::Array(vec![])),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn application_id(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xname, xalias, xdescription, \"xapplicationCategory\", xicon, \"xiconHue\", \"xcreatorPerson\", \"xlastUpdateTime\", \"xlastUpdatePerson\", xproperties, \"xcreateTime\", \"xupdateTime\" FROM PP_E_APPLICATION WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => Ok(Json(ActionResult::success(row_to_app_data(&row)))),
        None => Ok(Json(ActionResult::error("application not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn application_id_icon(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xicon FROM PP_E_APPLICATION WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let icon: Option<String> = row.get("xicon");
            Ok(Json(ActionResult::success(Value::Object(
                serde_json::Map::from_iter([
                    (
                        "id".to_string(),
                        Value::String(row.get::<_, Option<String>>("xid").unwrap_or_default()),
                    ),
                    ("icon".to_string(), Value::String(icon.unwrap_or_default())),
                ]),
            ))))
        }
        None => Ok(Json(ActionResult::error("application not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn application_id_permission(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xproperties FROM PP_E_APPLICATION WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let props: Option<String> = row.get("xproperties");
            let permissions: Value = props
                .as_ref()
                .and_then(|s| serde_json::from_str(s).ok())
                .unwrap_or(Value::Object(serde_json::Map::new()));
            Ok(Json(ActionResult::success(Value::Object(
                serde_json::Map::from_iter([
                    (
                        "id".to_string(),
                        Value::String(row.get::<_, Option<String>>("xid").unwrap_or_default()),
                    ),
                    ("permissions".to_string(), permissions),
                ]),
            ))))
        }
        None => Ok(Json(ActionResult::error("application not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn application_id_onlyRemoveNotCompleted(
    pool: Extension<Pool>,
    axum::extract::Path((id, _)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xname, xalias, xdescription, \"xapplicationCategory\", xicon, \"xiconHue\", \"xcreatorPerson\", \"xlastUpdateTime\", \"xlastUpdatePerson\", xproperties, \"xcreateTime\", \"xupdateTime\" FROM PP_E_APPLICATION WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => Ok(Json(ActionResult::success(row_to_app_data(&row)))),
        None => Ok(Json(ActionResult::error("application not found"))),
    }
}

// ──────────────────────────────────────────────────────────────────────────────
// applicationcategory 管理
// ──────────────────────────────────────────────────────────────────────────────

#[allow(non_snake_case)]
pub async fn applicationcategory_list(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, xname, xdescription, \"xcreateTime\", \"xupdateTime\" FROM PP_E_APPLICATIONCATEGORY WHERE 1=1 ORDER BY \"xcreateTime\" DESC",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows.iter().map(row_to_basic_data).collect();

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(data.len() as i64)),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

// ──────────────────────────────────────────────────────────────────────────────
// applicationdict 管理
// ──────────────────────────────────────────────────────────────────────────────

#[allow(non_snake_case)]
pub async fn applicationdict_list_application_applicationId(
    pool: Extension<Pool>,
    axum::extract::Path(applicationId): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, xname, xapplication, \"xapplicationName\", \"xcreatorPerson\", \"xcreateTime\", \"xupdateTime\" FROM PP_E_APPLICATIONDICT WHERE xapplication = $1 ORDER BY \"xcreateTime\" DESC",
            &[&applicationId],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows.iter().map(row_to_app_data).collect();

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(data.len() as i64)),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn applicationdict_list_paging_page_size_size(
    pool: Extension<Pool>,
    axum::extract::Path((page, size, _s2)): axum::extract::Path<(i64, i64, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let size = size.clamp(1, 100);
    let offset = (page.max(1) - 1).saturating_mul(size);
    let rows = client
        .query(
            "SELECT xid, xname, xapplication, \"xapplicationName\", \"xcreatorPerson\", \"xcreateTime\", \"xupdateTime\" FROM PP_E_APPLICATIONDICT WHERE 1=1 ORDER BY \"xcreateTime\" DESC LIMIT $1::bigint OFFSET $2::bigint",
            &[&size, &offset],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows.iter().map(row_to_app_data).collect();

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(data.len() as i64)),
            ),
            ("data".to_string(), Value::Array(data)),
            (
                "page".to_string(),
                Value::Number(serde_json::Number::from(page)),
            ),
            (
                "size".to_string(),
                Value::Number(serde_json::Number::from(size)),
            ),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn applicationdict_id(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xname, xapplication, \"xapplicationName\", \"xcreatorPerson\", \"xcreateTime\", \"xupdateTime\" FROM PP_E_APPLICATIONDICT WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => Ok(Json(ActionResult::success(row_to_app_data(&row)))),
        None => Ok(Json(ActionResult::error("applicationdict not found"))),
    }
}

// ──────────────────────────────────────────────────────────────────────────────
// elementtool 管理
// ──────────────────────────────────────────────────────────────────────────────

#[allow(non_snake_case)]
pub async fn elementtool_applicationdict_orphan(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT d.xid, d.xname, d.xapplication, d.\"xapplicationName\", d.\"xcreatorPerson\", d.\"xcreateTime\", d.\"xupdateTime\" FROM PP_E_APPLICATIONDICT d LEFT JOIN PP_E_APPLICATION a ON d.xapplication = a.xid WHERE a.xid IS NULL ORDER BY d.\"xcreateTime\" DESC",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows.iter().map(row_to_app_data).collect();

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(data.len() as i64)),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn elementtool_form_orphan(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT f.xid, f.xname, f.xapplication, f.\"xapplicationName\", f.\"xcreatorPerson\", f.\"xcreateTime\", f.\"xupdateTime\" FROM PP_E_FORM f LEFT JOIN PP_E_APPLICATION a ON f.xapplication = a.xid WHERE a.xid IS NULL ORDER BY f.\"xcreateTime\" DESC",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows.iter().map(row_to_form_data).collect();

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(data.len() as i64)),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn elementtool_process_orphan(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT p.xid, p.xname, p.xapplication, p.\"xapplicationName\", p.\"xcreatorPerson\", p.\"xcreateTime\", p.\"xupdateTime\" FROM PP_E_PROCESS p LEFT JOIN PP_E_APPLICATION a ON p.xapplication = a.xid WHERE a.xid IS NULL ORDER BY p.\"xcreateTime\" DESC",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows.iter().map(row_to_process_data).collect();

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(data.len() as i64)),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn elementtool_script_orphan(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT s.xid, s.xname, s.xapplication, s.\"xapplicationName\", s.\"xcreatorPerson\", s.\"xcreateTime\", s.\"xupdateTime\" FROM PP_E_SCRIPT s LEFT JOIN PP_E_APPLICATION a ON s.xapplication = a.xid WHERE a.xid IS NULL ORDER BY s.\"xcreateTime\" DESC",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows.iter().map(row_to_app_data).collect();

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(data.len() as i64)),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

// ──────────────────────────────────────────────────────────────────────────────
// file 管理
// ──────────────────────────────────────────────────────────────────────────────

#[allow(non_snake_case)]
pub async fn file_list_application_applicationFlag(
    pool: Extension<Pool>,
    axum::extract::Path(applicationFlag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, xname, xapplication, \"xapplicationName\", \"xcreateTime\", \"xupdateTime\" FROM PP_E_FILE WHERE xapplication = $1 ORDER BY \"xcreateTime\" DESC",
            &[&applicationFlag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("xid").unwrap_or_default()),
                ),
                (
                    "createTime".to_string(),
                    Value::String(row.get("xcreateTime")),
                ),
                (
                    "updateTime".to_string(),
                    Value::String(row.get("xupdateTime")),
                ),
            ]))
        })
        .collect();

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(data.len() as i64)),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn file_list_id_next_count(
    pool: Extension<Pool>,
    axum::extract::Path((id, _, _)): axum::extract::Path<(String, String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let count: i64 = client
        .query_one("SELECT COUNT(*) FROM PP_E_FILE WHERE xid > $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .get(0);

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([(
            "count".to_string(),
            Value::Number(serde_json::Number::from(count)),
        )]),
    ))))
}

#[allow(non_snake_case)]
pub async fn file_list_id_prev_count(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let count: i64 = client
        .query_one("SELECT COUNT(*) FROM PP_E_FILE WHERE xid < $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .get(0);

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([(
            "count".to_string(),
            Value::Number(serde_json::Number::from(count)),
        )]),
    ))))
}

#[allow(non_snake_case)]
pub async fn file_flag(
    pool: Extension<Pool>,
    axum::extract::Path(flag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xname, xapplication, \"xapplicationName\", \"xcreateTime\", \"xupdateTime\" FROM PP_E_FILE WHERE xid = $1",
            &[&flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("xid").unwrap_or_default()),
                ),
                (
                    "createTime".to_string(),
                    Value::String(row.get("xcreateTime")),
                ),
                (
                    "updateTime".to_string(),
                    Value::String(row.get("xupdateTime")),
                ),
            ]),
        )))),
        None => Ok(Json(ActionResult::error("file not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn file_flag_application_applicationFlag(
    pool: Extension<Pool>,
    axum::extract::Path((flag, _)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xname, xapplication, \"xapplicationName\", \"xcreateTime\", \"xupdateTime\" FROM PP_E_FILE WHERE xid = $1",
            &[&flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("xid").unwrap_or_default()),
                ),
                (
                    "createTime".to_string(),
                    Value::String(row.get("xcreateTime")),
                ),
                (
                    "updateTime".to_string(),
                    Value::String(row.get("xupdateTime")),
                ),
            ]),
        )))),
        None => Ok(Json(ActionResult::error("file not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn file_id(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xname, xapplication, \"xapplicationName\", \"xcreateTime\", \"xupdateTime\" FROM PP_E_FILE WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("xid").unwrap_or_default()),
                ),
                (
                    "createTime".to_string(),
                    Value::String(row.get("xcreateTime")),
                ),
                (
                    "updateTime".to_string(),
                    Value::String(row.get("xupdateTime")),
                ),
            ]),
        )))),
        None => Ok(Json(ActionResult::error("file not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn file_id_content(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xname, xapplication, \"xapplicationName\", xcontent, \"xcreateTime\", \"xupdateTime\" FROM PP_E_FILE WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let content: Option<String> = row.get("xcontent");
            Ok(Json(ActionResult::success(Value::Object(
                serde_json::Map::from_iter([
                    (
                        "id".to_string(),
                        Value::String(row.get::<_, Option<String>>("xid").unwrap_or_default()),
                    ),
                    (
                        "content".to_string(),
                        Value::String(content.unwrap_or_default()),
                    ),
                ]),
            ))))
        }
        None => Ok(Json(ActionResult::error("file not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn file_id_download(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xname, xapplication, \"xapplicationName\", xcontent, \"xcreateTime\", \"xupdateTime\" FROM PP_E_FILE WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let content: Option<String> = row.get("xcontent");
            Ok(Json(ActionResult::success(Value::Object(
                serde_json::Map::from_iter([
                    (
                        "id".to_string(),
                        Value::String(row.get::<_, Option<String>>("xid").unwrap_or_default()),
                    ),
                    (
                        "downloadUrl".to_string(),
                        Value::String(format!("/file/download/{}", id)),
                    ),
                    (
                        "content".to_string(),
                        Value::String(content.unwrap_or_default()),
                    ),
                ]),
            ))))
        }
        None => Ok(Json(ActionResult::error("file not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn file_id_upload(
    pool: Extension<Pool>,
    session: Option<Extension<Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
    axum::extract::Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 第五十七批：设计面文件上传=管理动作，收 admin 档。
    let Some(Extension(sess)) = session else {
        return Err(AppError::Unauthorized);
    };
    require_admin_gate(&pool, &sess).await?;
    let client = shared::db::acquire(&pool).await?;
    let content = body
        .get("content")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    let result = client
        .execute(
            "UPDATE PP_E_FILE SET xcontent = $1, \"xupdateTime\" = NOW() WHERE xid = $2",
            &[&content, &id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("file not found")));
    }

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("uploaded".to_string(), Value::Bool(result > 0)),
        ]),
    ))))
}

// ──────────────────────────────────────────────────────────────────────────────
// form 管理
// ──────────────────────────────────────────────────────────────────────────────

#[allow(non_snake_case)]
pub async fn form_list_application_applicationId(
    pool: Extension<Pool>,
    axum::extract::Path(applicationId): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, xname, xapplication, \"xapplicationName\", \"xcreatorPerson\", \"xcreateTime\", \"xupdateTime\" FROM PP_E_FORM WHERE xapplication = $1 ORDER BY \"xcreateTime\" DESC",
            &[&applicationId],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows.iter().map(row_to_form_data).collect();

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(data.len() as i64)),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn form_list_formfield_application_applicationId(
    pool: Extension<Pool>,
    axum::extract::Path(applicationId): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, xname, xapplication, \"xapplicationName\", \"xcreatorPerson\", \"xcreateTime\", \"xupdateTime\" FROM PP_E_FORM WHERE xapplication = $1 ORDER BY \"xcreateTime\" DESC",
            &[&applicationId],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows.iter().map(row_to_form_data).collect();

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(data.len() as i64)),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn form_list_id_formfield(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xname, xapplication, \"xapplicationName\", \"xcreatorPerson\", \"xcreateTime\", \"xupdateTime\" FROM PP_E_FORM WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => Ok(Json(ActionResult::success(row_to_form_data(&row)))),
        None => Ok(Json(ActionResult::error("form not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn form_list_id_next_count(
    pool: Extension<Pool>,
    axum::extract::Path((id, _, _)): axum::extract::Path<(String, String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let count: i64 = client
        .query_one("SELECT COUNT(*) FROM PP_E_FORM WHERE xid > $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .get(0);

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([(
            "count".to_string(),
            Value::Number(serde_json::Number::from(count)),
        )]),
    ))))
}

#[allow(non_snake_case)]
pub async fn form_list_id_prev_count(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let count: i64 = client
        .query_one("SELECT COUNT(*) FROM PP_E_FORM WHERE xid < $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .get(0);

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([(
            "count".to_string(),
            Value::Number(serde_json::Number::from(count)),
        )]),
    ))))
}

#[allow(non_snake_case)]
pub async fn form_id(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xname, xapplication, \"xapplicationName\", \"xcreatorPerson\", \"xcreateTime\", \"xupdateTime\" FROM PP_E_FORM WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => Ok(Json(ActionResult::success(row_to_form_data(&row)))),
        None => Ok(Json(ActionResult::error("form not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn formversion_list_form_formId(
    pool: Extension<Pool>,
    axum::extract::Path(formId): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, xform, xname, xcontent, xversion, \"xcreatorPerson\", \"xcreateTime\", \"xupdateTime\" FROM PP_E_FORMVERSION WHERE xform = $1 ORDER BY xversion DESC",
            &[&formId],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("xid").unwrap_or_default()),
                ),
                (
                    "form".to_string(),
                    Value::String(row.get::<_, Option<String>>("xform").unwrap_or_default()),
                ),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("xname").unwrap_or_default()),
                ),
                (
                    "version".to_string(),
                    Value::Number(serde_json::Number::from(
                        row.get::<_, Option<i64>>("xversion").unwrap_or(0),
                    )),
                ),
                (
                    "createTime".to_string(),
                    Value::String(row.get("xcreateTime")),
                ),
                (
                    "updateTime".to_string(),
                    Value::String(row.get("xupdateTime")),
                ),
            ]))
        })
        .collect();

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(data.len() as i64)),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn formversion_id(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xform, xname, xcontent, xversion, \"xcreatorPerson\", \"xcreateTime\", \"xupdateTime\" FROM PP_E_FORMVERSION WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let content: Option<String> = row.get("xcontent");
            let mut map = serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("xid").unwrap_or_default()),
                ),
                (
                    "form".to_string(),
                    Value::String(row.get::<_, Option<String>>("xform").unwrap_or_default()),
                ),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("xname").unwrap_or_default()),
                ),
                (
                    "version".to_string(),
                    Value::Number(serde_json::Number::from(
                        row.get::<_, Option<i64>>("xversion").unwrap_or(0),
                    )),
                ),
                (
                    "createTime".to_string(),
                    Value::String(row.get("xcreateTime")),
                ),
                (
                    "updateTime".to_string(),
                    Value::String(row.get("xupdateTime")),
                ),
            ]);
            if let Some(c) = content.as_ref().and_then(|s| serde_json::from_str(s).ok()) {
                map.insert("content".to_string(), c);
            }
            Ok(Json(ActionResult::success(Value::Object(map))))
        }
        None => Ok(Json(ActionResult::error("formversion not found"))),
    }
}

// ──────────────────────────────────────────────────────────────────────────────
// id_count
// ──────────────────────────────────────────────────────────────────────────────

#[allow(non_snake_case)]
pub async fn id_count(
    pool: Extension<Pool>,
    axum::extract::Path((entity, _s1)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let table = match entity.as_str() {
        "application" => "PP_E_APPLICATION",
        "form" => "PP_E_FORM",
        "process" => "PP_E_PROCESS",
        "script" => "PP_E_SCRIPT",
        _ => "PP_E_APPLICATION",
    };
    let count: i64 = client
        .query_one(format!("SELECT COUNT(*) FROM {}", table).as_str(), &[])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .get(0);

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(count)),
            ),
            ("entity".to_string(), Value::String(entity)),
        ]),
    ))))
}

// ──────────────────────────────────────────────────────────────────────────────
// input 管理
// ──────────────────────────────────────────────────────────────────────────────

#[allow(non_snake_case)]
pub async fn input_compare(_pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("matched".to_string(), Value::Bool(false))]),
    ))))
}

#[allow(non_snake_case)]
pub async fn input_cover(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let _client = shared::db::acquire(&pool).await?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("count".to_string(), Value::Number(0.into())),
            ("data".to_string(), Value::Array(vec![])),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn input_create(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let _client = shared::db::acquire(&pool).await?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("count".to_string(), Value::Number(0.into())),
            ("data".to_string(), Value::Array(vec![])),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn input_prepare_cover(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let _client = shared::db::acquire(&pool).await?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("count".to_string(), Value::Number(0.into())),
            ("data".to_string(), Value::Array(vec![])),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn input_prepare_create(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let _client = shared::db::acquire(&pool).await?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("count".to_string(), Value::Number(0.into())),
            ("data".to_string(), Value::Array(vec![])),
        ]),
    ))))
}

// ──────────────────────────────────────────────────────────────────────────────
// item_access 管理
// ──────────────────────────────────────────────────────────────────────────────

#[allow(non_snake_case)]
pub async fn item_access_delete_process_processId_path_path(
    pool: Extension<Pool>,
    session: Option<Extension<Session>>,
    axum::extract::Path(processId): axum::extract::Path<String>,
    axum::extract::Path(path): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 第五十七批：删条目权限=设计面管理动作，收 admin 档。
    let Some(Extension(sess)) = session else {
        return Err(AppError::Unauthorized);
    };
    require_admin_gate(&pool, &sess).await?;
    let client = shared::db::acquire(&pool).await?;
    let result = client
        .execute(
            "DELETE FROM PP_E_ITEM_ACCESS WHERE xprocess = $1 AND xpath = $2",
            &[&processId, &path],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("deleted".to_string(), Value::Bool(result > 0)),
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(result)),
            ),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn item_access_path_path(
    pool: Extension<Pool>,
    axum::extract::Path(path): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, xname, xprocess, xpath, \"xcreateTime\", \"xupdateTime\" FROM PP_E_ITEM_ACCESS WHERE xpath = $1 ORDER BY \"xcreateTime\" DESC",
            &[&path],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("xid").unwrap_or_default()),
                ),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("xname").unwrap_or_default()),
                ),
                (
                    "process".to_string(),
                    Value::String(row.get::<_, Option<String>>("xprocess").unwrap_or_default()),
                ),
                (
                    "path".to_string(),
                    Value::String(row.get::<_, Option<String>>("xpath").unwrap_or_default()),
                ),
                (
                    "createTime".to_string(),
                    Value::String(row.get("xcreateTime")),
                ),
                (
                    "updateTime".to_string(),
                    Value::String(row.get("xupdateTime")),
                ),
            ]))
        })
        .collect();

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(data.len() as i64)),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn item_access_process_processId(
    pool: Extension<Pool>,
    axum::extract::Path(processId): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, xname, xprocess, xpath, \"xcreateTime\", \"xupdateTime\" FROM PP_E_ITEM_ACCESS WHERE xprocess = $1 ORDER BY \"xcreateTime\" DESC",
            &[&processId],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("xid").unwrap_or_default()),
                ),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("xname").unwrap_or_default()),
                ),
                (
                    "process".to_string(),
                    Value::String(row.get::<_, Option<String>>("xprocess").unwrap_or_default()),
                ),
                (
                    "path".to_string(),
                    Value::String(row.get::<_, Option<String>>("xpath").unwrap_or_default()),
                ),
                (
                    "createTime".to_string(),
                    Value::String(row.get("xcreateTime")),
                ),
                (
                    "updateTime".to_string(),
                    Value::String(row.get("xupdateTime")),
                ),
            ]))
        })
        .collect();

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(data.len() as i64)),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn item_access_process_processId_path_path(
    pool: Extension<Pool>,
    axum::extract::Path(processId): axum::extract::Path<String>,
    axum::extract::Path(path): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, xname, xprocess, xpath, \"xcreateTime\", \"xupdateTime\" FROM PP_E_ITEM_ACCESS WHERE xprocess = $1 AND xpath = $2 ORDER BY \"xcreateTime\" DESC",
            &[&processId, &path],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("xid").unwrap_or_default()),
                ),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("xname").unwrap_or_default()),
                ),
                (
                    "process".to_string(),
                    Value::String(row.get::<_, Option<String>>("xprocess").unwrap_or_default()),
                ),
                (
                    "path".to_string(),
                    Value::String(row.get::<_, Option<String>>("xpath").unwrap_or_default()),
                ),
                (
                    "createTime".to_string(),
                    Value::String(row.get("xcreateTime")),
                ),
                (
                    "updateTime".to_string(),
                    Value::String(row.get("xupdateTime")),
                ),
            ]))
        })
        .collect();

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(data.len() as i64)),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn item_access_id(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xname, xprocess, xpath, \"xcreateTime\", \"xupdateTime\" FROM PP_E_ITEM_ACCESS WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("xid").unwrap_or_default()),
                ),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("xname").unwrap_or_default()),
                ),
                (
                    "process".to_string(),
                    Value::String(row.get::<_, Option<String>>("xprocess").unwrap_or_default()),
                ),
                (
                    "path".to_string(),
                    Value::String(row.get::<_, Option<String>>("xpath").unwrap_or_default()),
                ),
                (
                    "createTime".to_string(),
                    Value::String(row.get("xcreateTime")),
                ),
                (
                    "updateTime".to_string(),
                    Value::String(row.get("xupdateTime")),
                ),
            ]),
        )))),
        None => Ok(Json(ActionResult::error("item_access not found"))),
    }
}

// ──────────────────────────────────────────────────────────────────────────────
// mapping 管理
// ──────────────────────────────────────────────────────────────────────────────

#[allow(non_snake_case)]
pub async fn mapping_list_application_applicationFlag(
    pool: Extension<Pool>,
    axum::extract::Path(applicationFlag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, xname, xapplication, \"xapplicationName\", xsource, xtarget, \"xcreateTime\", \"xupdateTime\" FROM PP_E_MAPPING WHERE xapplication = $1 ORDER BY \"xcreateTime\" DESC",
            &[&applicationFlag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("xid").unwrap_or_default()),
                ),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("xname").unwrap_or_default()),
                ),
                (
                    "application".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("xapplication")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "createTime".to_string(),
                    Value::String(row.get("xcreateTime")),
                ),
                (
                    "updateTime".to_string(),
                    Value::String(row.get("xupdateTime")),
                ),
            ]))
        })
        .collect();

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(data.len() as i64)),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn mapping_list_id_next_count(
    pool: Extension<Pool>,
    axum::extract::Path((id, _, _)): axum::extract::Path<(String, String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let count: i64 = client
        .query_one("SELECT COUNT(*) FROM PP_E_MAPPING WHERE xid > $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .get(0);

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([(
            "count".to_string(),
            Value::Number(serde_json::Number::from(count)),
        )]),
    ))))
}

#[allow(non_snake_case)]
pub async fn mapping_list_id_prev_count(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let count: i64 = client
        .query_one("SELECT COUNT(*) FROM PP_E_MAPPING WHERE xid < $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .get(0);

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([(
            "count".to_string(),
            Value::Number(serde_json::Number::from(count)),
        )]),
    ))))
}

#[allow(non_snake_case)]
pub async fn mapping_flag(
    pool: Extension<Pool>,
    axum::extract::Path(flag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xname, xapplication, \"xapplicationName\", xsource, xtarget, \"xcreateTime\", \"xupdateTime\" FROM PP_E_MAPPING WHERE xid = $1",
            &[&flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("xid").unwrap_or_default()),
                ),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("xname").unwrap_or_default()),
                ),
                (
                    "application".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("xapplication")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "source".to_string(),
                    Value::String(row.get::<_, Option<String>>("xsource").unwrap_or_default()),
                ),
                (
                    "target".to_string(),
                    Value::String(row.get::<_, Option<String>>("xtarget").unwrap_or_default()),
                ),
                (
                    "createTime".to_string(),
                    Value::String(row.get("xcreateTime")),
                ),
                (
                    "updateTime".to_string(),
                    Value::String(row.get("xupdateTime")),
                ),
            ]),
        )))),
        None => Ok(Json(ActionResult::error("mapping not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn mapping_flag_execute(
    pool: Extension<Pool>,
    axum::extract::Path(flag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xname, xapplication, \"xapplicationName\", xsource, xtarget, \"xcreateTime\", \"xupdateTime\" FROM PP_E_MAPPING WHERE xid = $1",
            &[&flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let found = row.is_some();
    match row {
        Some(row) => {
            let source: String = row.get::<_, Option<String>>("xsource").unwrap_or_default();
            let target: String = row.get::<_, Option<String>>("xtarget").unwrap_or_default();
            Ok(Json(ActionResult::success(Value::Object(
                serde_json::Map::from_iter([
                    (
                        "id".to_string(),
                        Value::String(row.get::<_, Option<String>>("xid").unwrap_or_default()),
                    ),
                    ("execute".to_string(), Value::Bool(found)),
                    ("source".to_string(), Value::String(source)),
                    ("target".to_string(), Value::String(target)),
                ]),
            ))))
        }
        None => Ok(Json(ActionResult::error("mapping not found"))),
    }
}

// ──────────────────────────────────────────────────────────────────────────────
// mergeitemplan 管理
// ──────────────────────────────────────────────────────────────────────────────

#[allow(non_snake_case)]
pub async fn mergeitemplan_estimate(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let count: i64 = client
        .query_one("SELECT COUNT(*) FROM PP_E_MERGEITEMPLAN", &[])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .get(0);
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("estimated".to_string(), Value::Bool(count > 0)),
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(count)),
            ),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn mergeitemplan_list_application_applicationId_paging_page_size_size(
    pool: Extension<Pool>,
    axum::extract::Path((applicationId, page, size, _s3)): axum::extract::Path<(
        String,
        i64,
        i64,
        String,
    )>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let size = size.clamp(1, 100);
    let offset = (page.max(1) - 1).saturating_mul(size);
    let rows = client
        .query(
            "SELECT xid, xname, xapplication, \"xapplicationName\", \"xcreateTime\", \"xupdateTime\" FROM PP_E_MERGEITEMPLAN WHERE xapplication = $1 ORDER BY \"xcreateTime\" DESC LIMIT $2::bigint OFFSET $3::bigint",
            &[&applicationId, &size, &offset],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows.iter().map(row_to_app_data).collect();

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(data.len() as i64)),
            ),
            ("data".to_string(), Value::Array(data)),
            (
                "page".to_string(),
                Value::Number(serde_json::Number::from(page)),
            ),
            (
                "size".to_string(),
                Value::Number(serde_json::Number::from(size)),
            ),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn mergeitemplan_list_paging_page_size_size(
    pool: Extension<Pool>,
    axum::extract::Path((page, size, _s2)): axum::extract::Path<(i64, i64, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let size = size.clamp(1, 100);
    let offset = (page.max(1) - 1).saturating_mul(size);
    let rows = client
        .query(
            "SELECT xid, xname, xapplication, \"xapplicationName\", \"xcreateTime\", \"xupdateTime\" FROM PP_E_MERGEITEMPLAN WHERE 1=1 ORDER BY \"xcreateTime\" DESC LIMIT $1::bigint OFFSET $2::bigint",
            &[&size, &offset],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows.iter().map(row_to_app_data).collect();

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(data.len() as i64)),
            ),
            ("data".to_string(), Value::Array(data)),
            (
                "page".to_string(),
                Value::Number(serde_json::Number::from(page)),
            ),
            (
                "size".to_string(),
                Value::Number(serde_json::Number::from(size)),
            ),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn mergeitemplan_id(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xname, xapplication, \"xapplicationName\", \"xcreateTime\", \"xupdateTime\" FROM PP_E_MERGEITEMPLAN WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => Ok(Json(ActionResult::success(row_to_app_data(&row)))),
        None => Ok(Json(ActionResult::error("mergeitemplan not found"))),
    }
}

// ──────────────────────────────────────────────────────────────────────────────
// output 管理
// ──────────────────────────────────────────────────────────────────────────────

#[allow(non_snake_case)]
pub async fn output_list(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, xname, xprocess, xoutput, \"xcreateTime\", \"xupdateTime\" FROM PP_E_OUTPUT WHERE 1=1 ORDER BY \"xcreateTime\" DESC",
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
                    Value::String(row.get::<_, Option<String>>("xid").unwrap_or_default()),
                ),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("xname").unwrap_or_default()),
                ),
                (
                    "process".to_string(),
                    Value::String(row.get::<_, Option<String>>("xprocess").unwrap_or_default()),
                ),
                (
                    "output".to_string(),
                    Value::String(row.get::<_, Option<String>>("xoutput").unwrap_or_default()),
                ),
                (
                    "createTime".to_string(),
                    Value::String(row.get("xcreateTime")),
                ),
                (
                    "updateTime".to_string(),
                    Value::String(row.get("xupdateTime")),
                ),
            ]))
        })
        .collect();

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(data.len() as i64)),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn output_applicationFlag_select(
    pool: Extension<Pool>,
    axum::extract::Path(applicationFlag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, xname, xprocess, xoutput, \"xcreateTime\", \"xupdateTime\" FROM PP_E_OUTPUT WHERE xapplication = $1 ORDER BY \"xcreateTime\" DESC",
            &[&applicationFlag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("xid").unwrap_or_default()),
                ),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("xname").unwrap_or_default()),
                ),
                (
                    "process".to_string(),
                    Value::String(row.get::<_, Option<String>>("xprocess").unwrap_or_default()),
                ),
                (
                    "output".to_string(),
                    Value::String(row.get::<_, Option<String>>("xoutput").unwrap_or_default()),
                ),
            ]))
        })
        .collect();

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(data.len() as i64)),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

// ──────────────────────────────────────────────────────────────────────────────
// process_activity 管理
// ──────────────────────────────────────────────────────────────────────────────

#[allow(non_snake_case)]
pub async fn process_activity_flag_activityType_activityType(
    pool: Extension<Pool>,
    axum::extract::Path((_, activityType, _)): axum::extract::Path<(String, String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, xname, \"xactivityType\", xdescription, \"xcreateTime\", \"xupdateTime\" FROM PP_E_PROCESS_ACTIVITY WHERE xactivitytype = $1 ORDER BY \"xcreateTime\" DESC",
            &[&activityType],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("xid").unwrap_or_default()),
                ),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("xname").unwrap_or_default()),
                ),
                (
                    "activityType".to_string(),
                    Value::String(row.get("xactivityType")),
                ),
                (
                    "createTime".to_string(),
                    Value::String(row.get("xcreateTime")),
                ),
                (
                    "updateTime".to_string(),
                    Value::String(row.get("xupdateTime")),
                ),
            ]))
        })
        .collect();

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(data.len() as i64)),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

// ──────────────────────────────────────────────────────────────────────────────
// process 管理
// ──────────────────────────────────────────────────────────────────────────────

#[allow(non_snake_case)]
pub async fn process_application_applicationId(
    pool: Extension<Pool>,
    axum::extract::Path(applicationId): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, xname, xalias, xdescription, xapplication, xicon, \"xafterBeginScript\", \"xafterEndScript\", \"xserialTexture\", \"xserialActivity\", \"xserialPhase\", \"xexpireType\", \"xexpireDay\", \"xexpireHour\", \"xexpireWorkTime\", \"xcreatorPerson\", \"xcreateTime\", \"xupdateTime\" FROM PP_E_PROCESS WHERE xapplication = $1 ORDER BY \"xcreateTime\" DESC",
            &[&applicationId],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows.iter().map(row_to_process_data).collect();

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(data.len() as i64)),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn process_application_applicationId_disable_edition(
    pool: Extension<Pool>,
    axum::extract::Path(applicationId): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, xname, xalias, xdescription, xapplication, xicon, \"xcreateTime\", \"xupdateTime\" FROM PP_E_PROCESS WHERE xapplication = $1 AND xstatus = 'disabled' ORDER BY \"xcreateTime\" DESC",
            &[&applicationId],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("xid").unwrap_or_default()),
                ),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("xname").unwrap_or_default()),
                ),
                ("edition".to_string(), Value::String("disabled".to_string())),
                (
                    "createTime".to_string(),
                    Value::String(row.get("xcreateTime")),
                ),
                (
                    "updateTime".to_string(),
                    Value::String(row.get("xupdateTime")),
                ),
            ]))
        })
        .collect();

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(data.len() as i64)),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn process_application_applicationId_edition_edition(
    pool: Extension<Pool>,
    axum::extract::Path(applicationId): axum::extract::Path<String>,
    axum::extract::Path(edition): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, xname, xalias, xdescription, xapplication, xicon, \"xcreateTime\", \"xupdateTime\" FROM PP_E_PROCESS WHERE xapplication = $1 AND xedition = $2 ORDER BY \"xcreateTime\" DESC",
            &[&applicationId, &edition],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("xid").unwrap_or_default()),
                ),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("xname").unwrap_or_default()),
                ),
                ("edition".to_string(), Value::String(edition.clone())),
                (
                    "createTime".to_string(),
                    Value::String(row.get("xcreateTime")),
                ),
                (
                    "updateTime".to_string(),
                    Value::String(row.get("xupdateTime")),
                ),
            ]))
        })
        .collect();

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(data.len() as i64)),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn process_form_formId(
    pool: Extension<Pool>,
    axum::extract::Path(formId): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xname, xapplication, \"xapplicationName\", xformId, \"xcreatorPerson\", \"xcreateTime\", \"xupdateTime\" FROM PP_E_PROCESS WHERE xformid = $1",
            &[&formId],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => Ok(Json(ActionResult::success(row_to_process_data(&row)))),
        None => Ok(Json(ActionResult::error("process not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn process_upgrade_all(
    pool: Extension<Pool>,
    session: Extension<Session>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // W12 收敛：对齐 o2server ActionUpgradeAll——Wo extends WrapBoolean（仅 value 键）。
    // 语义 = effectivePerson.isManager()：管理员执行全量流程 edition 升级并回 true，
    // 非管理员跳过升级回 false。比对恒以 testadmin（管理员）发起 → value:true。
    let is_manager = shared::middleware::is_admin(&pool, &session.person_unique).await;
    if is_manager {
        let client = shared::db::acquire(&pool).await?;
        client
            .execute(
                "UPDATE PP_E_PROCESS SET \"xupdateTime\" = NOW(), xversion = xversion + 1 WHERE 1=1",
                &[],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    }

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("value".to_string(), Value::Bool(is_manager))]),
    ))))
}

#[allow(non_snake_case)]
pub async fn process_id(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xname, xalias, xdescription, xapplication, xicon, \"xafterBeginScript\", \"xafterEndScript\", \"xserialTexture\", \"xserialActivity\", \"xserialPhase\", \"xexpireType\", \"xexpireDay\", \"xexpireHour\", \"xexpireWorkTime\", \"xcreatorPerson\", \"xcreateTime\", \"xupdateTime\" FROM PP_E_PROCESS WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => Ok(Json(ActionResult::success(row_to_process_data(&row)))),
        None => Ok(Json(ActionResult::error("process not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn process_id_disable(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    // 归属门：进程属主或 admin 可禁用（对齐本 crate guard_write 口径）。
    if !guard_write(&pool, &session, &client, "pp_e_process", &id).await? {
        return Ok(Json(ActionResult::error("process not found")));
    }
    let result = client
        .execute(
            "UPDATE PP_E_PROCESS SET xstatus = 'disabled', \"xupdateTime\" = NOW() WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("process not found")));
    }
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("disabled".to_string(), Value::Bool(result > 0)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn process_id_enable(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    // 归属门：进程属主或 admin 可启用（对齐本 crate guard_write 口径）。
    if !guard_write(&pool, &session, &client, "pp_e_process", &id).await? {
        return Ok(Json(ActionResult::error("process not found")));
    }
    let result = client
        .execute(
            "UPDATE PP_E_PROCESS SET xstatus = 'enabled', \"xupdateTime\" = NOW() WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("process not found")));
    }
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("enabled".to_string(), Value::Bool(result > 0)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn process_id_enabled(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xname, xapplication, xstatus FROM PP_E_PROCESS WHERE xid = $1 AND xstatus = 'enabled'",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("xid").unwrap_or_default()),
                ),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("xname").unwrap_or_default()),
                ),
                (
                    "enabled".to_string(),
                    Value::Bool(
                        row.get::<_, Option<String>>("xstatus")
                            .map(|s| s == "enabled")
                            .unwrap_or(false),
                    ),
                ),
            ]),
        )))),
        None => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                ("id".to_string(), Value::String(id)),
                ("enabled".to_string(), Value::Bool(false)),
            ]),
        )))),
    }
}

#[allow(non_snake_case)]
pub async fn process_id_execute_projection(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xname, \"xserialTexture\", \"xserialActivity\", \"xserialPhase\" FROM PP_E_PROCESS WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let texture: Option<String> = row.get("xserialTexture");
            let activity: Option<String> = row.get("xserialActivity");
            let phase: Option<String> = row.get("xserialPhase");
            Ok(Json(ActionResult::success(Value::Object(
                serde_json::Map::from_iter([
                    (
                        "id".to_string(),
                        Value::String(row.get::<_, Option<String>>("xid").unwrap_or_default()),
                    ),
                    (
                        "projection".to_string(),
                        Value::Object(serde_json::Map::from_iter([
                            (
                                "texture".to_string(),
                                Value::String(texture.unwrap_or_default()),
                            ),
                            (
                                "activity".to_string(),
                                Value::String(activity.unwrap_or_default()),
                            ),
                            (
                                "phase".to_string(),
                                Value::String(phase.unwrap_or_default()),
                            ),
                        ])),
                    ),
                ]),
            ))))
        }
        None => Ok(Json(ActionResult::error("process not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn process_id_lead_out(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xname, xalias, xdescription, xapplication, xicon, \"xafterBeginScript\", \"xafterEndScript\", \"xserialTexture\", \"xserialActivity\", \"xserialPhase\", \"xexpireType\", \"xexpireDay\", \"xexpireHour\", \"xexpireWorkTime\", \"xcreatorPerson\", \"xcreateTime\", \"xupdateTime\" FROM PP_E_PROCESS WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let _process_def: Option<String> = row.get("xname");
            Ok(Json(ActionResult::success(Value::Object(
                serde_json::Map::from_iter([
                    (
                        "id".to_string(),
                        Value::String(row.get::<_, Option<String>>("xid").unwrap_or_default()),
                    ),
                    (
                        "exportUrl".to_string(),
                        Value::String(format!("/export/process/{}", id)),
                    ),
                    (
                        "name".to_string(),
                        Value::String(row.get::<_, Option<String>>("xname").unwrap_or_default()),
                    ),
                ]),
            ))))
        }
        None => Ok(Json(ActionResult::error("process not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn process_id_list_element(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, xname, \"xprocessId\", \"xelementType\", \"xcreateTime\", \"xupdateTime\" FROM PP_E_PROCESS_ELEMENT WHERE xprocessid = $1 ORDER BY \"xcreateTime\" DESC",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("xid").unwrap_or_default()),
                ),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("xname").unwrap_or_default()),
                ),
                (
                    "processId".to_string(),
                    Value::String(row.get("xprocessId")),
                ),
                (
                    "elementType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("xelementType")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "createTime".to_string(),
                    Value::String(row.get("xcreateTime")),
                ),
                (
                    "updateTime".to_string(),
                    Value::String(row.get("xupdateTime")),
                ),
            ]))
        })
        .collect();

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(data.len() as i64)),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn process_id_permission(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xproperties FROM PP_E_PROCESS WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let props: Option<String> = row.get("xproperties");
            let permissions: Value = props
                .as_ref()
                .and_then(|s| serde_json::from_str(s).ok())
                .unwrap_or(Value::Object(serde_json::Map::new()));
            Ok(Json(ActionResult::success(Value::Object(
                serde_json::Map::from_iter([
                    (
                        "id".to_string(),
                        Value::String(row.get::<_, Option<String>>("xid").unwrap_or_default()),
                    ),
                    ("permissions".to_string(), permissions),
                ]),
            ))))
        }
        None => Ok(Json(ActionResult::error("process not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn process_id_process(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xname, xalias, xdescription, xapplication, xicon, \"xafterBeginScript\", \"xafterEndScript\", \"xserialTexture\", \"xserialActivity\", \"xserialPhase\", \"xexpireType\", \"xexpireDay\", \"xexpireHour\", \"xexpireWorkTime\", \"xcreatorPerson\", \"xcreateTime\", \"xupdateTime\" FROM PP_E_PROCESS WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => Ok(Json(ActionResult::success(row_to_process_data(&row)))),
        None => Ok(Json(ActionResult::error("process not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn process_id_upgrade(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    // 归属门：进程属主或 admin 可升级版本（对齐本 crate guard_write 口径）。
    if !guard_write(&pool, &session, &client, "pp_e_process", &id).await? {
        return Ok(Json(ActionResult::error("process not found")));
    }
    let result = client
        .execute(
            "UPDATE PP_E_PROCESS SET \"xupdateTime\" = NOW(), xversion = COALESCE(xversion, 0) + 1 WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("process not found")));
    }
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("upgraded".to_string(), Value::Bool(result > 0)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn process_id_onlyRemoveNotCompleted(
    pool: Extension<Pool>,
    axum::extract::Path((id, _)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xname, xalias, xdescription, xapplication, xicon, \"xcreateTime\", \"xupdateTime\" FROM PP_E_PROCESS WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => Ok(Json(ActionResult::success(row_to_process_data(&row)))),
        None => Ok(Json(ActionResult::error("process not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn process_id_onlyRemoveNotCompleted_edition(
    pool: Extension<Pool>,
    axum::extract::Path((id, _)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xname, xalias, xdescription, xapplication, xicon, xedition, \"xcreateTime\", \"xupdateTime\" FROM PP_E_PROCESS WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let edition: Option<String> = row.get("xedition");
            Ok(Json(ActionResult::success(Value::Object(
                serde_json::Map::from_iter([
                    (
                        "id".to_string(),
                        Value::String(row.get::<_, Option<String>>("xid").unwrap_or_default()),
                    ),
                    (
                        "name".to_string(),
                        Value::String(row.get::<_, Option<String>>("xname").unwrap_or_default()),
                    ),
                    (
                        "edition".to_string(),
                        Value::String(edition.unwrap_or_default()),
                    ),
                ]),
            ))))
        }
        None => Ok(Json(ActionResult::error("process not found"))),
    }
}

// ──────────────────────────────────────────────────────────────────────────────
// processversion 管理
// ──────────────────────────────────────────────────────────────────────────────

#[allow(non_snake_case)]
pub async fn processversion_list_process_processId(
    pool: Extension<Pool>,
    axum::extract::Path(processId): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, xprocess, xname, xcontent, xversion, \"xcreatorPerson\", \"xcreateTime\", \"xupdateTime\" FROM PP_E_PROCESSVERSION WHERE xprocess = $1 ORDER BY xversion DESC",
            &[&processId],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("xid").unwrap_or_default()),
                ),
                (
                    "process".to_string(),
                    Value::String(row.get::<_, Option<String>>("xprocess").unwrap_or_default()),
                ),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("xname").unwrap_or_default()),
                ),
                (
                    "version".to_string(),
                    Value::Number(serde_json::Number::from(
                        row.get::<_, Option<i64>>("xversion").unwrap_or(0),
                    )),
                ),
                (
                    "createTime".to_string(),
                    Value::String(row.get("xcreateTime")),
                ),
                (
                    "updateTime".to_string(),
                    Value::String(row.get("xupdateTime")),
                ),
            ]))
        })
        .collect();

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(data.len() as i64)),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn processversion_id(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xprocess, xname, xcontent, xversion, \"xcreatorPerson\", \"xcreateTime\", \"xupdateTime\" FROM PP_E_PROCESSVERSION WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let content: Option<String> = row.get("xcontent");
            let mut map = serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("xid").unwrap_or_default()),
                ),
                (
                    "process".to_string(),
                    Value::String(row.get::<_, Option<String>>("xprocess").unwrap_or_default()),
                ),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("xname").unwrap_or_default()),
                ),
                (
                    "version".to_string(),
                    Value::Number(serde_json::Number::from(
                        row.get::<_, Option<i64>>("xversion").unwrap_or(0),
                    )),
                ),
                (
                    "createTime".to_string(),
                    Value::String(row.get("xcreateTime")),
                ),
                (
                    "updateTime".to_string(),
                    Value::String(row.get("xupdateTime")),
                ),
            ]);
            if let Some(c) = content.as_ref().and_then(|s| serde_json::from_str(s).ok()) {
                map.insert("content".to_string(), c);
            }
            Ok(Json(ActionResult::success(Value::Object(map))))
        }
        None => Ok(Json(ActionResult::error("processversion not found"))),
    }
}

// ──────────────────────────────────────────────────────────────────────────────
// script 管理
// ──────────────────────────────────────────────────────────────────────────────

#[allow(non_snake_case)]
pub async fn script_application_applicationId(
    pool: Extension<Pool>,
    axum::extract::Path(applicationId): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, xname, xapplication, \"xapplicationName\", \"xcreatorPerson\", \"xcreateTime\", \"xupdateTime\" FROM PP_E_SCRIPT WHERE xapplication = $1 ORDER BY \"xcreateTime\" DESC",
            &[&applicationId],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows.iter().map(row_to_app_data).collect();

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(data.len() as i64)),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn script_application_applicationId_name_name(
    pool: Extension<Pool>,
    axum::extract::Path((applicationId, name, _s2)): axum::extract::Path<(String, String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, xname, xapplication, \"xapplicationName\", \"xcreatorPerson\", \"xcreateTime\", \"xupdateTime\" FROM PP_E_SCRIPT WHERE xapplication = $1 AND xname = $2 ORDER BY \"xcreateTime\" DESC",
            &[&applicationId, &name],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows.iter().map(row_to_app_data).collect();

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(data.len() as i64)),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn script_list_manager(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, xname, xapplication, \"xapplicationName\", \"xcreatorPerson\", \"xcreateTime\", \"xupdateTime\" FROM PP_E_SCRIPT WHERE 1=1 ORDER BY \"xcreateTime\" DESC",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows.iter().map(row_to_app_data).collect();

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(data.len() as i64)),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn script_list_paging_page_size_size(
    pool: Extension<Pool>,
    axum::extract::Path((page, size, _s2)): axum::extract::Path<(i64, i64, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let size = size.clamp(1, 100);
    let offset = (page.max(1) - 1).saturating_mul(size);
    let rows = client
        .query(
            "SELECT xid, xname, xapplication, \"xapplicationName\", \"xcreatorPerson\", \"xcreateTime\", \"xupdateTime\" FROM PP_E_SCRIPT WHERE 1=1 ORDER BY \"xcreateTime\" DESC LIMIT $1::bigint OFFSET $2::bigint",
            &[&size, &offset],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows.iter().map(row_to_script_data).collect();

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(data.len() as i64)),
            ),
            ("data".to_string(), Value::Array(data)),
            (
                "page".to_string(),
                Value::Number(serde_json::Number::from(page)),
            ),
            (
                "size".to_string(),
                Value::Number(serde_json::Number::from(size)),
            ),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn script_list_id_next_count(
    pool: Extension<Pool>,
    axum::extract::Path((id, _, _)): axum::extract::Path<(String, String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let count: i64 = client
        .query_one("SELECT COUNT(*) FROM PP_E_SCRIPT WHERE xid > $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .get(0);

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([(
            "count".to_string(),
            Value::Number(serde_json::Number::from(count)),
        )]),
    ))))
}

#[allow(non_snake_case)]
pub async fn script_list_id_prev_count(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let count: i64 = client
        .query_one("SELECT COUNT(*) FROM PP_E_SCRIPT WHERE xid < $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .get(0);

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([(
            "count".to_string(),
            Value::Number(serde_json::Number::from(count)),
        )]),
    ))))
}

#[allow(non_snake_case)]
pub async fn script_id(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xname, xapplication, \"xapplicationName\", xcode, \"xcreatorPerson\", \"xcreateTime\", \"xupdateTime\" FROM PP_E_SCRIPT WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            // W7：设计器加载需要 name/code（原 row_to_app_data 缺失）
            let mut data = match row_to_script_data(&row) {
                Value::Object(map) => map,
                _ => serde_json::Map::new(),
            };
            data.insert(
                "code".to_string(),
                row.get::<_, Option<String>>("xcode").into(),
            );
            data.insert(
                "creator".to_string(),
                row.get::<_, Option<String>>("xcreatorPerson").into(),
            );
            data.insert(
                "createTime".to_string(),
                row.get::<_, Option<String>>("xcreateTime").into(),
            );
            Ok(Json(ActionResult::success(Value::Object(data))))
        }
        None => Ok(Json(ActionResult::error("script not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn scriptversion_list_script_scriptId(
    pool: Extension<Pool>,
    axum::extract::Path(scriptId): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, xscript, xname, xcode, xversion, \"xcreatorPerson\", \"xcreateTime\", \"xupdateTime\" FROM PP_E_SCRIPTVERSION WHERE xscript = $1 ORDER BY xversion DESC",
            &[&scriptId],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("xid").unwrap_or_default()),
                ),
                (
                    "script".to_string(),
                    Value::String(row.get::<_, Option<String>>("xscript").unwrap_or_default()),
                ),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("xname").unwrap_or_default()),
                ),
                // W7：版本快照携带内容，供设计器版本历史还原
                (
                    "code".to_string(),
                    row.get::<_, Option<String>>("xcode").into(),
                ),
                (
                    "version".to_string(),
                    Value::Number(serde_json::Number::from(
                        row.get::<_, Option<i64>>("xversion").unwrap_or(0),
                    )),
                ),
                (
                    "createTime".to_string(),
                    Value::String(row.get("xcreateTime")),
                ),
                (
                    "updateTime".to_string(),
                    Value::String(row.get("xupdateTime")),
                ),
            ]))
        })
        .collect();

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(data.len() as i64)),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn scriptversion_id(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xscript, xname, xcode, xversion, \"xcreatorPerson\", \"xcreateTime\", \"xupdateTime\" FROM PP_E_SCRIPTVERSION WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let code: Option<String> = row.get("xcode");
            Ok(Json(ActionResult::success(Value::Object(
                serde_json::Map::from_iter([
                    (
                        "id".to_string(),
                        Value::String(row.get::<_, Option<String>>("xid").unwrap_or_default()),
                    ),
                    (
                        "script".to_string(),
                        Value::String(row.get::<_, Option<String>>("xscript").unwrap_or_default()),
                    ),
                    (
                        "name".to_string(),
                        Value::String(row.get::<_, Option<String>>("xname").unwrap_or_default()),
                    ),
                    (
                        "version".to_string(),
                        Value::Number(serde_json::Number::from(
                            row.get::<_, Option<i64>>("xversion").unwrap_or(0),
                        )),
                    ),
                    ("code".to_string(), Value::String(code.unwrap_or_default())),
                    (
                        "createTime".to_string(),
                        Value::String(row.get("xcreateTime")),
                    ),
                    (
                        "updateTime".to_string(),
                        Value::String(row.get("xupdateTime")),
                    ),
                ]),
            ))))
        }
        None => Ok(Json(ActionResult::error("scriptversion not found"))),
    }
}

// ──────────────────────────────────────────────────────────────────────────────
// templateform 管理
// ──────────────────────────────────────────────────────────────────────────────

#[allow(non_snake_case)]
pub async fn templateform_list(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, xname, xcategory, xcontent, \"xcreatorPerson\", \"xcreateTime\", \"xupdateTime\" FROM PP_E_TEMPLATEFORM WHERE 1=1 ORDER BY xname",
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
                    Value::String(row.get::<_, Option<String>>("xid").unwrap_or_default()),
                ),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("xname").unwrap_or_default()),
                ),
                (
                    "category".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("xcategory")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "createTime".to_string(),
                    Value::String(row.get("xcreateTime")),
                ),
                (
                    "updateTime".to_string(),
                    Value::String(row.get("xupdateTime")),
                ),
            ]))
        })
        .collect();

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(data.len() as i64)),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn templateform_list_category(
    pool: Extension<Pool>,
    axum::extract::Path(category): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, xname, xcategory, xcontent, \"xcreatorPerson\", \"xcreateTime\", \"xupdateTime\" FROM PP_E_TEMPLATEFORM WHERE xcategory = $1 ORDER BY xname",
            &[&category],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("xid").unwrap_or_default()),
                ),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("xname").unwrap_or_default()),
                ),
                (
                    "category".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("xcategory")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "createTime".to_string(),
                    Value::String(row.get("xcreateTime")),
                ),
                (
                    "updateTime".to_string(),
                    Value::String(row.get("xupdateTime")),
                ),
            ]))
        })
        .collect();

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(data.len() as i64)),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn templateform_id(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xname, xcategory, xcontent, \"xcreatorPerson\", \"xcreateTime\", \"xupdateTime\" FROM PP_E_TEMPLATEFORM WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let content: Option<String> = row.get("xcontent");
            let mut map = serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("xid").unwrap_or_default()),
                ),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("xname").unwrap_or_default()),
                ),
                (
                    "category".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("xcategory")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "createTime".to_string(),
                    Value::String(row.get("xcreateTime")),
                ),
                (
                    "updateTime".to_string(),
                    Value::String(row.get("xupdateTime")),
                ),
            ]);
            if let Some(c) = content.as_ref().and_then(|s| serde_json::from_str(s).ok()) {
                map.insert("content".to_string(), c);
            }
            Ok(Json(ActionResult::success(Value::Object(map))))
        }
        None => Ok(Json(ActionResult::error("templateform not found"))),
    }
}

// ──────────────────────────────────────────────────────────────────────────────
// workcompleted 管理
// ──────────────────────────────────────────────────────────────────────────────

#[allow(non_snake_case)]
pub async fn workcompleted_application_applicationFlag_merge_data(
    pool: Extension<Pool>,
    axum::extract::Path(applicationFlag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT wc.xid, wc.\"xworkId\", wc.\"xcompletedTime\", wc.xcreator, wc.\"xcreateTime\" FROM PP_E_WORKCOMPLETED wc JOIN PP_E_PROCESS p ON wc.\"xworkId\" = p.xid WHERE p.xapplication = $1 ORDER BY wc.\"xcompletedTime\" DESC",
            &[&applicationFlag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("xid").unwrap_or_default()),
                ),
                ("workId".to_string(), Value::String(row.get("xworkId"))),
                (
                    "completedTime".to_string(),
                    Value::String(row.get("xcompletedTime")),
                ),
                (
                    "creator".to_string(),
                    Value::String(row.get::<_, Option<String>>("xcreator").unwrap_or_default()),
                ),
                (
                    "createTime".to_string(),
                    Value::String(row.get("xcreateTime")),
                ),
            ]))
        })
        .collect();

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(data.len() as i64)),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn workcompleted_process_processFlag_merge_data(
    pool: Extension<Pool>,
    axum::extract::Path(processFlag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT wc.xid, wc.\"xworkId\", wc.\"xcompletedTime\", wc.xcreator, wc.\"xcreateTime\" FROM PP_E_WORKCOMPLETED wc JOIN PP_E_PROCESS p ON wc.\"xworkId\" = p.xid WHERE p.xid = $1 ORDER BY wc.\"xcompletedTime\" DESC",
            &[&processFlag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("xid").unwrap_or_default()),
                ),
                ("workId".to_string(), Value::String(row.get("xworkId"))),
                (
                    "completedTime".to_string(),
                    Value::String(row.get("xcompletedTime")),
                ),
                (
                    "creator".to_string(),
                    Value::String(row.get::<_, Option<String>>("xcreator").unwrap_or_default()),
                ),
                (
                    "createTime".to_string(),
                    Value::String(row.get("xcreateTime")),
                ),
            ]))
        })
        .collect();

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(data.len() as i64)),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

#[cfg(test)]
mod security_gate_tests;
#[cfg(test)]
#[allow(clippy::module_inception)]
mod tests;
#[cfg(test)]
mod tests_generated;

#[cfg(test)]
mod tests_manual;
// ──────────────────────────────────────────────────────────────────────────────
// plan002 U2 · o2server 端点缺口闭合（51 个）
//
// 约定（对齐 docs/solutions/security-issues/idor-vulnerability-write-handlers.md）：
//   - 写端点（PUT/POST/DELETE）先取记录归属（"xcreatorPerson"，回退 creator_person），
//     经 shared::middleware::require_owner 校验；管理员放行，否则 403。
//   - 新建时 creator 取会话（session.person_unique），绝不信任请求体。
//   - 命名类实体写入前做归一化查重（trim + 折叠内部空白 + 小写）。
//   - 时间列（TEXT 型 xcreateTime/xupdateTime）统一写 to_char(NOW(),...) 字符串。
// ──────────────────────────────────────────────────────────────────────────────

use deadpool_postgres::Object;

/// 归一化名称键：trim + 折叠内部空白 + 小写（与 ai/meeting 模块同口径）。
pub(crate) fn normalize_name_key(name: &str) -> String {
    name.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

async fn require_admin_gate(pool: &Pool, session: &Session) -> Result<(), AppError> {
    if shared::middleware::is_admin(pool, &session.person_unique).await {
        Ok(())
    } else {
        Err(AppError::Forbidden)
    }
}

/// 读归属档：创建人非空 → 本人或 admin（`require_owner`，admin 旁路）；
/// 为空 / NULL / 行不存在 → 仅 admin（fail-closed）。
async fn guard_read_creator(
    pool: &Pool,
    session: &Session,
    creator: Option<&str>,
) -> Result<(), AppError> {
    match creator.map(str::trim).filter(|c| !c.is_empty()) {
        Some(creator) => shared::middleware::require_owner(pool, session, creator).await,
        None => require_admin_gate(pool, session).await,
    }
}

/// 写端点统一 IDOR 门禁：
///   Ok(false) —— 记录不存在，由调用方按模块约定转 ActionResult::error；
///   Err(403) —— 非属主且非管理员；
/// 存量行归属列为空时降级为管理员门禁（fail-closed）。
async fn guard_write(
    pool: &Pool,
    session: &Session,
    client: &Object,
    table: &str,
    id: &str,
) -> Result<bool, AppError> {
    // 归属列按表对齐真实 schema（O10 PG 日志实证 42703 → 500）：
    // pp_e_process/application/applicationdict 有驼峰 "xcreatorPerson"（优先）+ 小写 creator_person；
    // pp_e_mapping/mergeitemplan 只有小写 creator_person（迁移 032 定义），引用驼峰列必炸。
    let owner_expr = match table {
        "pp_e_mapping" | "pp_e_mergeitemplan" => "COALESCE(creator_person, '')",
        _ => "COALESCE(\"xcreatorPerson\", creator_person, '')",
    };
    let sql = format!(
        "SELECT {} AS owner FROM {} WHERE xid = $1",
        owner_expr, table
    );
    match client
        .query_opt(sql.as_str(), &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
    {
        None => Ok(false),
        Some(row) => {
            let owner: String = row.get::<_, Option<String>>("owner").unwrap_or_default();
            if owner.is_empty() {
                require_admin_gate(pool, session).await?;
            } else {
                shared::middleware::require_owner(pool, session, &owner).await?;
            }
            Ok(true)
        }
    }
}

/// 归一化查重：返回命中数。sql 需含 $1 = 归一化名，可选 $2 = 作用域值。
async fn normalized_dup_count(
    client: &Object,
    sql: &str,
    name: &str,
    scope: Option<&str>,
) -> Result<i64, AppError> {
    let norm = normalize_name_key(name);
    let cnt: i64 = match scope {
        Some(s) => client
            .query_one(sql, &[&norm, &s])
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
            .get(0),
        None => client
            .query_one(sql, &[&norm])
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
            .get(0),
    };
    Ok(cnt)
}

fn now_text() -> String {
    chrono::Utc::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

fn body_str<'a>(body: &'a Value, keys: &[&str]) -> Option<&'a str> {
    keys.iter()
        .find_map(|k| body.get(*k).and_then(|v| v.as_str()))
}

// ── application 族 ───────────────────────────────────────────────────────────

/// PUT /application/{id} —— 更新应用基础信息（IDOR 门禁 + 归一化查重排除自身）。
#[allow(non_snake_case)]
pub async fn application_id_update(
    pool: Extension<Pool>,
    session: Extension<Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
    axum::extract::Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let name = body_str(&body, &["name", "xname"]).unwrap_or_default();
    if name.trim().is_empty() {
        return Ok(Json(ActionResult::error("name is required")));
    }
    let client = shared::db::acquire(&pool).await?;
    if !guard_write(&pool, &session, &client, "pp_e_application", &id).await? {
        return Ok(Json(ActionResult::error("application not found")));
    }

    let dup = normalized_dup_count(
        &client,
        "SELECT COUNT(*)::bigint FROM pp_e_application WHERE \"xname\" IS NOT NULL AND LOWER(TRIM(\"xname\")) = $1 AND xid <> $2",
        name,
        Some(&id),
    )
    .await?;
    if dup > 0 {
        return Ok(Json(ActionResult::error("duplicate application name")));
    }

    let alias = body_str(&body, &["alias", "xalias"]).unwrap_or_default();
    let description = body_str(&body, &["description", "xdescription"]).unwrap_or_default();
    let category =
        body_str(&body, &["applicationCategory", "xapplicationCategory"]).unwrap_or_default();
    let ts = now_text();
    client
        .execute(
            "UPDATE pp_e_application SET \"xname\" = $2, \"xalias\" = $3, \"xdescription\" = $4, \
             \"xapplicationCategory\" = $5, \"xlastUpdateTime\" = $6, \"xupdateTime\" = $6, update_time = $6 \
             WHERE xid = $1",
            &[&id, &name, &alias, &description, &category, &ts],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("updated".to_string(), Value::Bool(true)),
        ]),
    ))))
}

/// PUT /application/{id}/icon —— 更新应用图标（o2server 精确路径形态）。
#[allow(non_snake_case)]
pub async fn application_id_icon_update(
    pool: Extension<Pool>,
    session: Extension<Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
    axum::extract::Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    if !guard_write(&pool, &session, &client, "pp_e_application", &id).await? {
        return Ok(Json(ActionResult::error("application not found")));
    }

    let icon = body_str(&body, &["icon", "xicon"]).unwrap_or_default();
    let hue = body_str(&body, &["hue", "iconHue", "xiconHue"]).unwrap_or("");
    let ts = now_text();
    let result = client
        .execute(
            "UPDATE pp_e_application SET \"xicon\" = $2, \"xiconHue\" = $3, \"xupdateTime\" = $4, update_time = $4 WHERE xid = $1",
            &[&id, &icon, &hue, &ts],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if result == 0 {
        return Ok(Json(ActionResult::error("application not found")));
    }
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("icon".to_string(), Value::String(icon.to_string())),
        ]),
    ))))
}

/// POST /application/{id}/permission —— 保存应用权限配置到 xproperties（JSON 文本列）。
#[allow(non_snake_case)]
pub async fn application_id_permission_save(
    pool: Extension<Pool>,
    session: Extension<Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
    axum::extract::Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    if !guard_write(&pool, &session, &client, "pp_e_application", &id).await? {
        return Ok(Json(ActionResult::error("application not found")));
    }

    let props_json = serde_json::to_string(&body)
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let result = client
        .execute(
            "UPDATE pp_e_application SET xproperties = $2, \"xupdateTime\" = $3, update_time = $3 WHERE xid = $1",
            &[&id, &props_json, &now_text()],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if result == 0 {
        return Ok(Json(ActionResult::error("application not found")));
    }
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("saved".to_string(), Value::Bool(true)),
        ]),
    ))))
}

// ── applicationdict 族 ───────────────────────────────────────────────────────

/// POST /applicationdict —— 新建数据字典（创建者取会话；同应用内归一化查重）。
#[allow(non_snake_case)]
pub async fn applicationdict_create(
    pool: Extension<Pool>,
    session: Option<Extension<Session>>,
    axum::extract::Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = require_session(session)?;
    let name = body_str(&body, &["name", "xname"]).unwrap_or_default();
    if name.trim().is_empty() {
        return Ok(Json(ActionResult::error("name is required")));
    }
    let application =
        body_str(&body, &["applicationId", "application", "xapplication"]).unwrap_or_default();
    if application.trim().is_empty() {
        return Ok(Json(ActionResult::error("applicationId is required")));
    }
    let client = shared::db::acquire(&pool).await?;
    let dup = normalized_dup_count(
        &client,
        "SELECT COUNT(*)::bigint FROM pp_e_applicationdict WHERE \"xname\" IS NOT NULL AND LOWER(TRIM(\"xname\")) = $1 AND xapplication = $2 AND deleted_at IS NULL",
        name,
        Some(application),
    )
    .await?;
    if dup > 0 {
        return Ok(Json(ActionResult::error("duplicate applicationdict name")));
    }

    let id = uuid::Uuid::new_v4().to_string();
    let ts = now_text();
    let creator = sess.person_unique.clone();
    client
        .execute(
            "INSERT INTO pp_e_applicationdict (xid, \"xname\", xapplication, \"xcreatorPerson\", \"xcreateTime\", \"xupdateTime\", creator_person) \
             VALUES ($1, $2, $3, $4, $5, $5, $4)",
            &[&id, &name, &application, &creator, &ts],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("created".to_string(), Value::Bool(true)),
        ]),
    ))))
}

/// POST /applicationdict/list/paging/{page}/size/{size} —— o2server 分页精确形态（POST 动词）。
#[allow(non_snake_case)]
pub async fn applicationdict_paging_post(
    pool: Extension<Pool>,
    axum::extract::Path((page, size)): axum::extract::Path<(i64, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    if page < 1 || size < 1 {
        return Ok(Json(ActionResult::error("page and size must be >= 1")));
    }
    let client = shared::db::acquire(&pool).await?;
    let (size, offset) = shared::response::page_window(page, size)?;
    let total: i64 = client
        .query_one(
            "SELECT COUNT(*)::bigint FROM pp_e_applicationdict WHERE deleted_at IS NULL",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .get(0);
    let rows = client
        .query(
            "SELECT xid, \"xname\", xapplication, \"xcreateTime\", \"xupdateTime\" FROM pp_e_applicationdict \
             ORDER BY \"xcreateTime\" DESC NULLS LAST LIMIT $1 OFFSET $2",
            &[&size, &offset],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows.iter().map(row_to_app_data).collect();
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(total)),
            ),
            (
                "page".to_string(),
                Value::Number(serde_json::Number::from(page)),
            ),
            (
                "size".to_string(),
                Value::Number(serde_json::Number::from(size)),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

/// DELETE /applicationdict/{id} —— 物理删除（IDOR 门禁）。
#[allow(non_snake_case)]
pub async fn applicationdict_id_delete(
    pool: Extension<Pool>,
    session: Extension<Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    if !guard_write(&pool, &session, &client, "pp_e_applicationdict", &id).await? {
        return Ok(Json(ActionResult::error("applicationdict not found")));
    }
    let result = client
        .execute("DELETE FROM pp_e_applicationdict WHERE xid = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if result == 0 {
        return Ok(Json(ActionResult::error("applicationdict not found")));
    }
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("deleted".to_string(), Value::Bool(true)),
        ]),
    ))))
}

// ── file / form 导航族 ───────────────────────────────────────────────────────

/// GET /file/{flag}/application/{applicationFlag} —— 校验文件归属指定应用。
#[allow(non_snake_case)]
pub async fn file_flag_in_application(
    pool: Extension<Pool>,
    axum::extract::Path((flag, application_flag)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, \"xname\", xapplication, \"xcreateTime\", \"xupdateTime\" FROM pp_e_file WHERE xid = $1 AND xapplication = $2",
            &[&flag, &application_flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(row_to_app_data(&row)))),
        None => Ok(Json(ActionResult::error("file not found"))),
    }
}

/// GET /form/list/{id}/next/{count} —— 按 id 升序向后取 count 条真实记录。
#[allow(non_snake_case)]
pub async fn form_list_next_exact(
    pool: Extension<Pool>,
    axum::extract::Path((id, count)): axum::extract::Path<(String, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, \"xname\", xapplication, \"xcreateTime\", \"xupdateTime\" FROM pp_e_form \
             WHERE xid > $1 AND deleted_at IS NULL ORDER BY xid LIMIT $2",
            &[&id, &count.clamp(1, 100)],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows.iter().map(row_to_form_data).collect();
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(data.len() as i64)),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

/// GET /form/list/{id}/prev/{count} —— 按 id 降序向前取 count 条真实记录。
#[allow(non_snake_case)]
pub async fn form_list_prev_exact(
    pool: Extension<Pool>,
    axum::extract::Path((id, count)): axum::extract::Path<(String, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, \"xname\", xapplication, \"xcreateTime\", \"xupdateTime\" FROM pp_e_form \
             WHERE xid < $1 AND deleted_at IS NULL ORDER BY xid DESC LIMIT $2",
            &[&id, &count.clamp(1, 100)],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows.iter().map(row_to_form_data).collect();
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(data.len() as i64)),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

// ── item-access 族 ───────────────────────────────────────────────────────────

/// POST /item-access —— 新建条目权限（同 process+归一化 path 查重）。
#[allow(non_snake_case)]
pub async fn item_access_create(
    pool: Extension<Pool>,
    session: Option<Extension<Session>>,
    axum::extract::Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = require_session(session)?;
    let process = body_str(&body, &["process", "processId", "xprocess"]).unwrap_or_default();
    let path = body_str(&body, &["path", "xpath"]).unwrap_or_default();
    if process.trim().is_empty() || path.trim().is_empty() {
        return Ok(Json(ActionResult::error("process and path are required")));
    }
    let client = shared::db::acquire(&pool).await?;
    let dup = normalized_dup_count(
        &client,
        "SELECT COUNT(*)::bigint FROM pp_e_item_access WHERE xpath IS NOT NULL AND LOWER(TRIM(xpath)) = $1 AND xprocess = $2",
        path,
        Some(process),
    )
    .await?;
    if dup > 0 {
        return Ok(Json(ActionResult::error("duplicate item access path")));
    }
    let id = uuid::Uuid::new_v4().to_string();
    let name = body_str(&body, &["name", "xname"])
        .unwrap_or("item access")
        .to_string();
    let ts = now_text();
    let creator = sess.person_unique.clone();
    client
        .execute(
            "INSERT INTO pp_e_item_access (xid, \"xname\", xprocess, xpath, \"xcreateTime\", \"xupdateTime\", creator_person) \
             VALUES ($1, $2, $3, $4, $5, $5, $6)",
            &[&id, &name, &process, &path, &ts, &creator],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("created".to_string(), Value::Bool(true)),
        ]),
    ))))
}

/// POST /item-access/bach/save —— 批量保存：有 id 且存在则更新，否则插入。
#[allow(non_snake_case)]
pub async fn item_access_bach_save(
    pool: Extension<Pool>,
    session: Option<Extension<Session>>,
    axum::extract::Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = require_session(session)?;
    let items: Vec<Value> = body
        .get("items")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    if body.get("items").is_none() {
        return Ok(Json(ActionResult::error("items is required")));
    }
    let mut client = shared::db::acquire(&pool).await?;
    let ts = now_text();
    let creator = sess.person_unique.clone();
    // 整批保存包同一事务，且 UPDATE 失败必须传播（此前 `unwrap_or(0)` 吞错：
    // 更新失败被静默当 0 行计入，响应仍报成功，且批次中途失败留半保存态）。
    let tx = client.transaction().await?;
    let mut saved = 0i64;
    for item in &items {
        let name = item.get("name").and_then(|v| v.as_str()).unwrap_or("");
        let process = item.get("process").and_then(|v| v.as_str()).unwrap_or("");
        let path = item.get("path").and_then(|v| v.as_str()).unwrap_or("");
        match item.get("id").and_then(|v| v.as_str()) {
            Some(id) if !id.is_empty() => {
                saved += tx
                    .execute(
                        "UPDATE pp_e_item_access SET \"xname\" = $2, xprocess = $3, xpath = $4, \"xupdateTime\" = $5 WHERE xid = $1",
                        &[&id, &name, &process, &path, &ts],
                    )
                    .await
                    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))? as i64;
            }
            _ => {
                let id = uuid::Uuid::new_v4().to_string();
                saved += tx
                    .execute(
                        "INSERT INTO pp_e_item_access (xid, \"xname\", xprocess, xpath, \"xcreateTime\", \"xupdateTime\", creator_person) \
                         VALUES ($1, $2, $3, $4, $5, $5, $6)",
                        &[&id, &name, &process, &path, &ts, &creator],
                    )
                    .await
                    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))? as i64;
            }
        }
    }
    tx.commit().await?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("saved".to_string(), Value::Bool(saved > 0)),
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(saved)),
            ),
        ]),
    ))))
}

/// DELETE /item-access/delete/process/{processId}/path/{path} —— o2server 精确形态删除。
#[allow(non_snake_case)]
pub async fn item_access_delete_exact(
    pool: Extension<Pool>,
    session: Option<Extension<Session>>,
    axum::extract::Path((process_id, path)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 第五十七批：精确删条目权限=设计面管理动作，收 admin 档。
    let Some(Extension(sess)) = session else {
        return Err(AppError::Unauthorized);
    };
    require_admin_gate(&pool, &sess).await?;
    let client = shared::db::acquire(&pool).await?;
    let result = client
        .execute(
            "DELETE FROM pp_e_item_access WHERE xprocess = $1 AND xpath = $2",
            &[&process_id, &path],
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

/// GET /item-access/path/{path} —— 按路径列条目权限。
#[allow(non_snake_case)]
pub async fn item_access_path_list(
    pool: Extension<Pool>,
    axum::extract::Path(path): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, \"xname\", xprocess, xpath, \"xcreateTime\", \"xupdateTime\" FROM pp_e_item_access \
             WHERE xpath = $1 ORDER BY \"xcreateTime\" DESC NULLS LAST",
            &[&path],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows.iter().map(row_to_item_access_data).collect();
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(data.len() as i64)),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

/// GET /item-access/process/{processId}/path/{path} —— 双条件精确查询。
#[allow(non_snake_case)]
pub async fn item_access_process_path_list(
    pool: Extension<Pool>,
    axum::extract::Path((process_id, path)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, \"xname\", xprocess, xpath, \"xcreateTime\", \"xupdateTime\" FROM pp_e_item_access \
             WHERE xprocess = $1 AND xpath = $2 ORDER BY \"xcreateTime\" DESC NULLS LAST",
            &[&process_id, &path],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows.iter().map(row_to_item_access_data).collect();
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(data.len() as i64)),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

fn row_to_item_access_data(row: &Row) -> Value {
    Value::Object(serde_json::Map::from_iter([
        (
            "id".to_string(),
            Value::String(row.get::<_, Option<String>>("xid").unwrap_or_default()),
        ),
        (
            "name".to_string(),
            Value::String(row.get::<_, Option<String>>("xname").unwrap_or_default()),
        ),
        (
            "process".to_string(),
            Value::String(row.get::<_, Option<String>>("xprocess").unwrap_or_default()),
        ),
        (
            "path".to_string(),
            Value::String(row.get::<_, Option<String>>("xpath").unwrap_or_default()),
        ),
        (
            "createTime".to_string(),
            Value::String(
                row.get::<_, Option<String>>("xcreateTime")
                    .unwrap_or_default(),
            ),
        ),
        (
            "updateTime".to_string(),
            Value::String(
                row.get::<_, Option<String>>("xupdateTime")
                    .unwrap_or_default(),
            ),
        ),
    ]))
}

// ── mapping 族 ───────────────────────────────────────────────────────────────

/// POST /mapping —— 新建映射（同应用内归一化查重；创建者取会话）。
#[allow(non_snake_case)]
pub async fn mapping_create(
    pool: Extension<Pool>,
    session: Option<Extension<Session>>,
    axum::extract::Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = require_session(session)?;
    let name = body_str(&body, &["name", "xname"]).unwrap_or_default();
    if name.trim().is_empty() {
        return Ok(Json(ActionResult::error("name is required")));
    }
    let application =
        body_str(&body, &["applicationId", "application", "xapplication"]).unwrap_or_default();
    let client = shared::db::acquire(&pool).await?;
    let dup = normalized_dup_count(
        &client,
        "SELECT COUNT(*)::bigint FROM pp_e_mapping WHERE \"xname\" IS NOT NULL AND LOWER(TRIM(\"xname\")) = $1 AND xapplication IS NOT DISTINCT FROM $2",
        name,
        Some(application),
    )
    .await?;
    if dup > 0 {
        return Ok(Json(ActionResult::error("duplicate mapping name")));
    }
    let id = uuid::Uuid::new_v4().to_string();
    let source = body_str(&body, &["source", "xsource"]).unwrap_or_default();
    let target = body_str(&body, &["target", "xtarget"]).unwrap_or_default();
    let ts = now_text();
    let creator = sess.person_unique.clone();
    client
        .execute(
            "INSERT INTO pp_e_mapping (xid, \"xname\", xapplication, xsource, xtarget, \"xcreateTime\", \"xupdateTime\", creator_person) \
             VALUES ($1, $2, NULLIF($3, ''), $4, $5, $6, $6, $7)",
            &[&id, &name, &application, &source, &target, &ts, &creator],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("created".to_string(), Value::Bool(true)),
        ]),
    ))))
}

/// GET /mapping/list/{id}/next/{count} —— 向后导航真实记录。
#[allow(non_snake_case)]
pub async fn mapping_list_next_exact(
    pool: Extension<Pool>,
    axum::extract::Path((id, count)): axum::extract::Path<(String, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, \"xname\", xapplication, \"xcreateTime\", \"xupdateTime\" FROM pp_e_mapping WHERE xid > $1 ORDER BY xid LIMIT $2",
            &[&id, &count.clamp(1, 100)],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows.iter().map(row_to_app_data).collect();
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(data.len() as i64)),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

/// GET /mapping/list/{id}/prev/{count} —— 向前导航真实记录。
#[allow(non_snake_case)]
pub async fn mapping_list_prev_exact(
    pool: Extension<Pool>,
    axum::extract::Path((id, count)): axum::extract::Path<(String, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, \"xname\", xapplication, \"xcreateTime\", \"xupdateTime\" FROM pp_e_mapping WHERE xid < $1 ORDER BY xid DESC LIMIT $2",
            &[&id, &count.clamp(1, 100)],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows.iter().map(row_to_app_data).collect();
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(data.len() as i64)),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

/// PUT /mapping/{flag} —— 更新映射（IDOR 门禁 + 归一化查重排除自身）。
#[allow(non_snake_case)]
pub async fn mapping_id_update(
    pool: Extension<Pool>,
    session: Extension<Session>,
    axum::extract::Path(flag): axum::extract::Path<String>,
    axum::extract::Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    if !guard_write(&pool, &session, &client, "pp_e_mapping", &flag).await? {
        return Ok(Json(ActionResult::error("mapping not found")));
    }

    if let Some(name) = body_str(&body, &["name", "xname"]) {
        let dup = normalized_dup_count(
            &client,
            "SELECT COUNT(*)::bigint FROM pp_e_mapping WHERE \"xname\" IS NOT NULL AND LOWER(TRIM(\"xname\")) = $1 AND xid <> $2",
            name,
            Some(&flag),
        )
        .await?;
        if dup > 0 {
            return Ok(Json(ActionResult::error("duplicate mapping name")));
        }
        client
            .execute(
                "UPDATE pp_e_mapping SET \"xname\" = $2, \"xupdateTime\" = $3, update_time = $3 WHERE xid = $1",
                &[&flag, &name, &now_text()],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    }
    let source = body_str(&body, &["source", "xsource"]);
    let target = body_str(&body, &["target", "xtarget"]);
    if source.is_some() || target.is_some() {
        client
            .execute(
                "UPDATE pp_e_mapping SET xsource = COALESCE($2, xsource), xtarget = COALESCE($3, xtarget), \"xupdateTime\" = $4, update_time = $4 WHERE xid = $1",
                &[&flag, &source.unwrap_or_default(), &target.unwrap_or_default(), &now_text()],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    }
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(flag)),
            ("updated".to_string(), Value::Bool(true)),
        ]),
    ))))
}

/// DELETE /mapping/{flag} —— 物理删除（IDOR 门禁）。
#[allow(non_snake_case)]
pub async fn mapping_id_delete(
    pool: Extension<Pool>,
    session: Extension<Session>,
    axum::extract::Path(flag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    if !guard_write(&pool, &session, &client, "pp_e_mapping", &flag).await? {
        return Ok(Json(ActionResult::error("mapping not found")));
    }
    let result = client
        .execute("DELETE FROM pp_e_mapping WHERE xid = $1", &[&flag])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if result == 0 {
        return Ok(Json(ActionResult::error("mapping not found")));
    }
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(flag)),
            ("deleted".to_string(), Value::Bool(true)),
        ]),
    ))))
}

// ── mergeitemplan 族 ─────────────────────────────────────────────────────────

/// POST /mergeitemplan —— 新建合并项计划（同应用内归一化查重）。
#[allow(non_snake_case)]
pub async fn mergeitemplan_create(
    pool: Extension<Pool>,
    session: Option<Extension<Session>>,
    axum::extract::Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = require_session(session)?;
    let name = body_str(&body, &["name", "xname"]).unwrap_or_default();
    if name.trim().is_empty() {
        return Ok(Json(ActionResult::error("name is required")));
    }
    let application =
        body_str(&body, &["applicationId", "application", "xapplication"]).unwrap_or_default();
    let client = shared::db::acquire(&pool).await?;
    let dup = normalized_dup_count(
        &client,
        "SELECT COUNT(*)::bigint FROM pp_e_mergeitemplan WHERE \"xname\" IS NOT NULL AND LOWER(TRIM(\"xname\")) = $1 AND xapplication IS NOT DISTINCT FROM $2",
        name,
        Some(application),
    )
    .await?;
    if dup > 0 {
        return Ok(Json(ActionResult::error("duplicate mergeitemplan name")));
    }
    let id = uuid::Uuid::new_v4().to_string();
    let ts = now_text();
    let creator = sess.person_unique.clone();
    client
        .execute(
            "INSERT INTO pp_e_mergeitemplan (xid, \"xname\", xapplication, \"xcreateTime\", \"xupdateTime\", creator_person) \
             VALUES ($1, $2, NULLIF($3, ''), $4, $4, $5)",
            &[&id, &name, &application, &ts, &creator],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("created".to_string(), Value::Bool(true)),
        ]),
    ))))
}

/// GET /mergeitemplan/list/application/{applicationId}/paging/{page}/size/{size} —— o2server 精确形态分页。
#[allow(non_snake_case)]
pub async fn mergeitemplan_paging_by_application(
    pool: Extension<Pool>,
    axum::extract::Path((application_id, page, size)): axum::extract::Path<(String, i64, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    if page < 1 || size < 1 {
        return Ok(Json(ActionResult::error("page and size must be >= 1")));
    }
    let client = shared::db::acquire(&pool).await?;
    let (size, offset) = shared::response::page_window(page, size)?;
    let total: i64 = client
        .query_one(
            "SELECT COUNT(*)::bigint FROM pp_e_mergeitemplan WHERE xapplication = $1",
            &[&application_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .get(0);
    let rows = client
        .query(
            "SELECT xid, \"xname\", xapplication, \"xcreateTime\", \"xupdateTime\" FROM pp_e_mergeitemplan \
             WHERE xapplication = $1 ORDER BY \"xcreateTime\" DESC NULLS LAST LIMIT $2 OFFSET $3",
            &[&application_id, &size, &offset],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows.iter().map(row_to_app_data).collect();
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(total)),
            ),
            (
                "page".to_string(),
                Value::Number(serde_json::Number::from(page)),
            ),
            (
                "size".to_string(),
                Value::Number(serde_json::Number::from(size)),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

/// GET /mergeitemplan/list/paging/{page}/size/{size} —— 全量精确形态分页。
#[allow(non_snake_case)]
pub async fn mergeitemplan_paging_exact(
    pool: Extension<Pool>,
    axum::extract::Path((page, size)): axum::extract::Path<(i64, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    if page < 1 || size < 1 {
        return Ok(Json(ActionResult::error("page and size must be >= 1")));
    }
    let client = shared::db::acquire(&pool).await?;
    let (size, offset) = shared::response::page_window(page, size)?;
    let total: i64 = client
        .query_one("SELECT COUNT(*)::bigint FROM pp_e_mergeitemplan", &[])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .get(0);
    let rows = client
        .query(
            "SELECT xid, \"xname\", xapplication, \"xcreateTime\", \"xupdateTime\" FROM pp_e_mergeitemplan \
             ORDER BY \"xcreateTime\" DESC NULLS LAST LIMIT $1 OFFSET $2",
            &[&size, &offset],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows.iter().map(row_to_app_data).collect();
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(total)),
            ),
            (
                "page".to_string(),
                Value::Number(serde_json::Number::from(page)),
            ),
            (
                "size".to_string(),
                Value::Number(serde_json::Number::from(size)),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

/// PUT /mergeitemplan/{id} —— 更新（IDOR 门禁 + 归一化查重排除自身）。
#[allow(non_snake_case)]
pub async fn mergeitemplan_id_update(
    pool: Extension<Pool>,
    session: Extension<Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
    axum::extract::Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let name = body_str(&body, &["name", "xname"]).unwrap_or_default();
    if name.trim().is_empty() {
        return Ok(Json(ActionResult::error("name is required")));
    }
    let client = shared::db::acquire(&pool).await?;
    if !guard_write(&pool, &session, &client, "pp_e_mergeitemplan", &id).await? {
        return Ok(Json(ActionResult::error("mergeitemplan not found")));
    }
    let dup = normalized_dup_count(
        &client,
        "SELECT COUNT(*)::bigint FROM pp_e_mergeitemplan WHERE \"xname\" IS NOT NULL AND LOWER(TRIM(\"xname\")) = $1 AND xid <> $2",
        name,
        Some(&id),
    )
    .await?;
    if dup > 0 {
        return Ok(Json(ActionResult::error("duplicate mergeitemplan name")));
    }
    client
        .execute(
            "UPDATE pp_e_mergeitemplan SET \"xname\" = $2, \"xupdateTime\" = $3, update_time = $3 WHERE xid = $1",
            &[&id, &name, &now_text()],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("updated".to_string(), Value::Bool(true)),
        ]),
    ))))
}

/// DELETE /mergeitemplan/{id} —— 物理删除（IDOR 门禁）。
#[allow(non_snake_case)]
pub async fn mergeitemplan_id_delete(
    pool: Extension<Pool>,
    session: Extension<Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    if !guard_write(&pool, &session, &client, "pp_e_mergeitemplan", &id).await? {
        return Ok(Json(ActionResult::error("mergeitemplan not found")));
    }
    let result = client
        .execute("DELETE FROM pp_e_mergeitemplan WHERE xid = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if result == 0 {
        return Ok(Json(ActionResult::error("mergeitemplan not found")));
    }
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("deleted".to_string(), Value::Bool(true)),
        ]),
    ))))
}

// ── process 族 ───────────────────────────────────────────────────────────────

/// GET /process/application/{applicationId}/disable/edition —— 停用流程及其版本列表。
#[allow(non_snake_case)]
pub async fn process_disable_edition_list(
    pool: Extension<Pool>,
    axum::extract::Path(application_id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT p.xid, p.\"xname\", COALESCE(p.xedition, '') AS edition, \
             (SELECT COUNT(*)::bigint FROM pp_e_processversion v WHERE v.xprocess = p.xid) AS versions \
             FROM pp_e_process p WHERE p.xapplication = $1 AND p.\"xstatus\" = 'disabled' \
             ORDER BY p.\"xcreateTime\" DESC NULLS LAST",
            &[&application_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows
        .iter()
        .map(|r| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(r.get::<_, Option<String>>("xid").unwrap_or_default()),
                ),
                (
                    "name".to_string(),
                    Value::String(r.get::<_, Option<String>>("xname").unwrap_or_default()),
                ),
                ("edition".to_string(), Value::String(r.get("edition"))),
                (
                    "versionCount".to_string(),
                    Value::Number(serde_json::Number::from(r.get::<_, i64>("versions"))),
                ),
                ("status".to_string(), Value::String("disabled".to_string())),
            ]))
        })
        .collect();
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(data.len() as i64)),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

/// GET /process/application/{applicationId}/edition/{edition} —— 按版本名列流程。
#[allow(non_snake_case)]
pub async fn process_edition_list(
    pool: Extension<Pool>,
    axum::extract::Path((application_id, edition)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, \"xname\", xalias, xdescription, xapplication, \"xcreateTime\", \"xupdateTime\" \
             FROM pp_e_process WHERE xapplication = $1 AND COALESCE(xedition, '') = $2 \
             ORDER BY \"xcreateTime\" DESC NULLS LAST",
            &[&application_id, &edition],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows.iter().map(row_to_process_data).collect();
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(data.len() as i64)),
            ),
            ("edition".to_string(), Value::String(edition)),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

/// PUT /process/{id} —— 更新流程基础信息（IDOR 门禁）。
#[allow(non_snake_case)]
pub async fn process_id_update(
    pool: Extension<Pool>,
    session: Extension<Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
    axum::extract::Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    if !guard_write(&pool, &session, &client, "pp_e_process", &id).await? {
        return Ok(Json(ActionResult::error("process not found")));
    }

    let name = body_str(&body, &["name", "xname"]);
    if let Some(n) = name {
        if n.trim().is_empty() {
            return Ok(Json(ActionResult::error("name cannot be blank")));
        }
    }
    let result = client
        .execute(
            "UPDATE pp_e_process SET \
             \"xname\" = COALESCE($2, \"xname\"), \
             \"xalias\" = COALESCE(NULLIF($3, ''), \"xalias\"), \
             \"xdescription\" = COALESCE(NULLIF($4, ''), \"xdescription\"), \
             \"xupdateTime\" = $5, update_time = $5 \
             WHERE xid = $1",
            &[
                &id,
                &name.map(|s| s.to_string()),
                &body_str(&body, &["alias", "xalias"]).map(|s| s.to_string()),
                &body_str(&body, &["description", "xdescription"]).map(|s| s.to_string()),
                &now_text(),
            ],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if result == 0 {
        return Ok(Json(ActionResult::error("process not found")));
    }
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("updated".to_string(), Value::Bool(true)),
        ]),
    ))))
}

/// POST /process/{id}/permission —— 保存流程权限配置到 xproperties（migration 081 列）。
#[allow(non_snake_case)]
pub async fn process_id_permission_save(
    pool: Extension<Pool>,
    session: Extension<Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
    axum::extract::Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    if !guard_write(&pool, &session, &client, "pp_e_process", &id).await? {
        return Ok(Json(ActionResult::error("process not found")));
    }
    let props_json = serde_json::to_string(&body)
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let result = client
        .execute(
            "UPDATE pp_e_process SET xproperties = $2, \"xupdateTime\" = $3, update_time = $3 WHERE xid = $1",
            &[&id, &props_json, &now_text()],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if result == 0 {
        return Ok(Json(ActionResult::error("process not found")));
    }
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("saved".to_string(), Value::Bool(true)),
        ]),
    ))))
}

/// DELETE /process/{id}/{flag}/edition —— 删除流程版本（flag 语义：仅移除未完成实例时先归档在途数据由引擎负责，此处物理删除设计定义本身）。
#[allow(non_snake_case)]
pub async fn process_edition_delete(
    pool: Extension<Pool>,
    session: Extension<Session>,
    axum::extract::Path((id, flag)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    if !guard_write(&pool, &session, &client, "pp_e_process", &id).await? {
        return Ok(Json(ActionResult::error("process not found")));
    }
    let result = client
        .execute("DELETE FROM pp_e_process WHERE xid = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if result == 0 {
        return Ok(Json(ActionResult::error("process not found")));
    }
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            (
                "onlyRemoveNotCompleted".to_string(),
                Value::Bool(flag == "true"),
            ),
            ("deleted".to_string(), Value::Bool(true)),
        ]),
    ))))
}

// ── script 族 ────────────────────────────────────────────────────────────────

/// GET /script/application/{applicationId}/name/{name} —— 按名称精确查询脚本。
#[allow(non_snake_case)]
pub async fn script_by_name_exact(
    pool: Extension<Pool>,
    axum::extract::Path((application_id, name)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
        "SELECT xid, \"xname\", xapplication, \"xcreatorPerson\", \"xcreateTime\", \"xupdateTime\" FROM pp_e_script \
             WHERE xapplication = $1 AND \"xname\" = $2 ORDER BY \"xcreateTime\" DESC NULLS LAST",
        &[&application_id, &name],
    )
    .await
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows.iter().map(row_to_app_data).collect();
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(data.len() as i64)),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

// ─────────────────────────────────────────────────────────────────────────────
// dict / form / xform 斜杠路径家族（设计器桌面视图 + shared::crud 通用参数化写）
// dict/form 复用既有 pp_e_* 双轨表（以 list SQL 为准），xform 查 x_pp_xform（097）
// ─────────────────────────────────────────────────────────────────────────────

// ── dict/list（流程字典设计器，查 pp_e_applicationdict）──
#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn dict_list(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, xname, xapplication, \"xcreateTime\", \"xupdateTime\" FROM PP_E_APPLICATIONDICT WHERE deleted_at IS NULL ORDER BY \"xcreateTime\" DESC",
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
                    Value::String(row.get::<_, Option<String>>("xid").unwrap_or_default()),
                ),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("xname").unwrap_or_default()),
                ),
                (
                    "application".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("xapplication")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "createTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("xcreateTime")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "updateTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("xupdateTime")
                            .unwrap_or_default(),
                    ),
                ),
            ]))
        })
        .collect();

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(data.len() as i64)),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

// ── dict 家族 CRUD（pp_e_applicationdict，通用参数化写）──
fn dict_spec() -> shared::crud::CrudSpec {
    shared::crud::CrudSpec {
        table: "pp_e_applicationdict",
        columns: &[("name", "xname"), ("application", "xapplication")],
        soft_delete: true,
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn dict_create(
    pool: Extension<Pool>,
    session: Option<Extension<Session>>,
    body: Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // A3-N9：应用字典为设计器元数据，写入收 admin 门（无会话 401 / 非 admin 403）。
    let Some(Extension(sess)) = session else {
        return Err(AppError::Unauthorized);
    };
    require_admin_gate(&pool, &sess).await?;
    let id = shared::crud_create(&pool, &dict_spec(), &body.0).await?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("created".to_string(), Value::Bool(true)),
        ]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn dict_save(
    pool: Extension<Pool>,
    session: Option<Extension<Session>>,
    Path(id): Path<String>,
    body: Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // A3-N9：应用字典为设计器元数据，写入收 admin 门。
    let Some(Extension(sess)) = session else {
        return Err(AppError::Unauthorized);
    };
    require_admin_gate(&pool, &sess).await?;
    let saved = shared::crud_save(&pool, &dict_spec(), &id, &body.0).await?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("saved".to_string(), Value::Bool(saved)),
        ]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn dict_delete(
    pool: Extension<Pool>,
    session: Option<Extension<Session>>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // A3-N9：应用字典为设计器元数据，写入收 admin 门。
    let Some(Extension(sess)) = session else {
        return Err(AppError::Unauthorized);
    };
    require_admin_gate(&pool, &sess).await?;
    let deleted = shared::crud_delete(&pool, &dict_spec(), &id).await?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("deleted".to_string(), Value::Bool(deleted)),
        ]),
    ))))
}

// ── form/list（流程表单设计器，查 pp_e_form）──
#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn form_list(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, xname, xapplication, \"xcreateTime\", \"xupdateTime\" FROM PP_E_FORM WHERE deleted_at IS NULL ORDER BY \"xcreateTime\" DESC",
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
                    Value::String(row.get::<_, Option<String>>("xid").unwrap_or_default()),
                ),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("xname").unwrap_or_default()),
                ),
                (
                    "application".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("xapplication")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "createTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("xcreateTime")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "updateTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("xupdateTime")
                            .unwrap_or_default(),
                    ),
                ),
            ]))
        })
        .collect();

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(data.len() as i64)),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

// ── form 家族 CRUD（pp_e_form，通用参数化写）──
fn form_spec() -> shared::crud::CrudSpec {
    shared::crud::CrudSpec {
        table: "pp_e_form",
        columns: &[("name", "xname"), ("application", "xapplication")],
        soft_delete: true,
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn form_create(
    pool: Extension<Pool>,
    session: Option<Extension<Session>>,
    body: Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // A3-N9：流程表单为设计器元数据，写入收 admin 门。
    let Some(Extension(sess)) = session else {
        return Err(AppError::Unauthorized);
    };
    require_admin_gate(&pool, &sess).await?;
    let id = shared::crud_create(&pool, &form_spec(), &body.0).await?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("created".to_string(), Value::Bool(true)),
        ]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn form_save(
    pool: Extension<Pool>,
    session: Option<Extension<Session>>,
    Path(id): Path<String>,
    body: Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // A3-N9：流程表单为设计器元数据，写入收 admin 门。
    let Some(Extension(sess)) = session else {
        return Err(AppError::Unauthorized);
    };
    require_admin_gate(&pool, &sess).await?;
    let saved = shared::crud_save(&pool, &form_spec(), &id, &body.0).await?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("saved".to_string(), Value::Bool(saved)),
        ]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn form_delete(
    pool: Extension<Pool>,
    session: Option<Extension<Session>>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // A3-N9：流程表单为设计器元数据，写入收 admin 门。
    let Some(Extension(sess)) = session else {
        return Err(AppError::Unauthorized);
    };
    require_admin_gate(&pool, &sess).await?;
    let deleted = shared::crud_delete(&pool, &form_spec(), &id).await?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("deleted".to_string(), Value::Bool(deleted)),
        ]),
    ))))
}

// ── xform/list（流程 XForm 设计器，查 x_pp_xform 097）──
#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn xform_list(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, name, definition, status, creator, create_time::text AS create_time, update_time::text AS update_time \
             FROM x_pp_xform WHERE deleted_at IS NULL ORDER BY create_time DESC",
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
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "definition".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("definition")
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
                (
                    "updateTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("update_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]))
        })
        .collect();

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(data.len() as i64)),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

// ── xform 家族 CRUD（x_pp_xform 097，通用参数化写）──
fn xform_spec() -> shared::crud::CrudSpec {
    shared::crud::CrudSpec {
        table: "x_pp_xform",
        columns: &[
            ("name", "name"),
            ("definition", "definition"),
            ("status", "status"),
        ],
        soft_delete: true,
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn xform_create(
    pool: Extension<Pool>,
    session: Option<Extension<Session>>,
    body: Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // A3-N9：扩展表单为设计器元数据，写入收 admin 门。
    let Some(Extension(sess)) = session else {
        return Err(AppError::Unauthorized);
    };
    require_admin_gate(&pool, &sess).await?;
    let id = shared::crud_create(&pool, &xform_spec(), &body.0).await?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("created".to_string(), Value::Bool(true)),
        ]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn xform_save(
    pool: Extension<Pool>,
    session: Option<Extension<Session>>,
    Path(id): Path<String>,
    body: Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // A3-N9：扩展表单为设计器元数据，写入收 admin 门。
    let Some(Extension(sess)) = session else {
        return Err(AppError::Unauthorized);
    };
    require_admin_gate(&pool, &sess).await?;
    let saved = shared::crud_save(&pool, &xform_spec(), &id, &body.0).await?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("saved".to_string(), Value::Bool(saved)),
        ]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn xform_delete(
    pool: Extension<Pool>,
    session: Option<Extension<Session>>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // A3-N9：扩展表单为设计器元数据，写入收 admin 门。
    let Some(Extension(sess)) = session else {
        return Err(AppError::Unauthorized);
    };
    require_admin_gate(&pool, &sess).await?;
    let deleted = shared::crud_delete(&pool, &xform_spec(), &id).await?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("deleted".to_string(), Value::Bool(deleted)),
        ]),
    ))))
}
