// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

#[allow(dead_code)]
use axum::{
    extract::Extension, routing::delete, routing::get, routing::post, routing::put, Json, Router,
};
use deadpool_postgres::Pool;
use serde::Deserialize;
use serde_json::Value;
use shared::{
    db::keyset::{next_where, KeyColumn, KeySet, SortDir},
    error::AppError,
    response::ActionResult,
};

mod u2_helpers;
mod u2_misc;
mod u2_org;
mod u2_person;
mod u2_router;

// O33：组织域各列表的 keyset 游标（id）必须与排序键 create_time 一致。
// create_time 为 TIMESTAMP（见 022 migration），NULL 归一为同型最小值 -infinity。
pub(crate) const CREATED_AT_COL: &[KeyColumn] = &[KeyColumn::timestamp("create_time")];

pub(crate) fn created_at_keyset(table: &'static str) -> KeySet<'static> {
    KeySet {
        table,
        columns: CREATED_AT_COL,
        dir: SortDir::Desc,
        tiebreak: "id",
    }
}

#[cfg(test)]
mod security_gate_tests;

#[derive(Debug, Deserialize)]
pub struct PersonLikeRequest {
    pub name: Option<String>,
}

#[allow(non_snake_case)]
pub async fn organization_assemble_control_role_list_flag_next_count(
    pool: Extension<Pool>,
    axum::extract::Path((flag, count_str)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let count: i64 = count_str.parse().unwrap_or(10);
    let rows = if flag == "0" {
        client
            .query(
                &format!(
                    "SELECT id, name, description, creator, create_time::text FROM x_org_role ORDER BY {} LIMIT $1",
                    created_at_keyset("x_org_role").order_by(false)
                ),
                &[&count],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
    } else {
        client
            .query(
                &format!(
                    "SELECT id, name, description, creator, create_time::text FROM x_org_role WHERE {} ORDER BY {} LIMIT $2",
                    next_where(&created_at_keyset("x_org_role")),
                    created_at_keyset("x_org_role").order_by(false),
                ),
                &[&flag, &count],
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
pub async fn organization_assemble_control_role_flag(
    pool: Extension<Pool>,
    axum::extract::Path(flag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT id, name, description, creator, create_time::text FROM x_org_role WHERE id = $1",
            &[&flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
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
            ]));
            Ok(Json(ActionResult::success(result)))
        }
        None => Ok(Json(ActionResult::error("role not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn organization_assemble_control_unit_list_flag_next_count(
    pool: Extension<Pool>,
    axum::extract::Path((flag, count_str)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let count: i64 = count_str.parse().unwrap_or(10);
    let rows = if flag == "0" {
        client
            .query(
                "SELECT id, name, parent_id, level, sort, creator, create_time::text FROM x_org_unit WHERE parent_id IS NULL ORDER BY sort ASC, create_time DESC LIMIT $1",
                &[&count],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
    } else {
        client
            .query(
                "SELECT id, name, parent_id, level, sort, creator, create_time::text FROM x_org_unit WHERE parent_id = $1 ORDER BY sort ASC, create_time DESC LIMIT $2",
                &[&flag, &count],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
    };

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            let parent_id: Option<String> = row.get("parent_id");
            // x_org_unit.level / sort 是 INTEGER（同 unit_flag 处理），
            // 读取后用字符串回写，保持既有响应形状不变。
            let level: Option<i32> = row.get("level");
            let sort: Option<i32> = row.get("sort");
            Value::Object(serde_json::Map::from_iter(
                [
                    ("id".to_string(), Value::String(row.get("id"))),
                    ("name".to_string(), Value::String(row.get("name"))),
                    (
                        "level".to_string(),
                        Value::String(level.map(|v| v.to_string()).unwrap_or_default()),
                    ),
                    (
                        "sort".to_string(),
                        Value::String(sort.map(|v| v.to_string()).unwrap_or_default()),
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
                ]
                .into_iter()
                .chain(parent_id.map(|v| ("parentId".to_string(), Value::String(v)))),
            ))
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
pub async fn organization_assemble_control_unit_flag(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(flag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let actor = u2_helpers::require_session_opt(session)?.person_unique;
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            &format!(
                "SELECT id, name, parent_id, level, sort, creator, create_time::text \
                 FROM x_org_unit WHERE {}",
                u2_helpers::CREATOR_OWNER_PREDICATE
            ),
            &[&flag, &actor],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let parent_id: Option<String> = row.get("parent_id");
            // x_org_unit.level / sort 是 INTEGER（022_create_org_assemble_tables），
            // 按 String 读取会在运行期 FromSql 失败并 500；读取后用字符串回写，
            // 保持既有响应形状不变。
            let level: Option<i32> = row.get("level");
            let sort: Option<i32> = row.get("sort");
            let result = Value::Object(serde_json::Map::from_iter(
                [
                    ("id".to_string(), Value::String(row.get("id"))),
                    ("name".to_string(), Value::String(row.get("name"))),
                    (
                        "level".to_string(),
                        Value::String(level.map(|v| v.to_string()).unwrap_or_default()),
                    ),
                    (
                        "sort".to_string(),
                        Value::String(sort.map(|v| v.to_string()).unwrap_or_default()),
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
                ]
                .into_iter()
                .chain(parent_id.map(|v| ("parentId".to_string(), Value::String(v)))),
            ));
            Ok(Json(ActionResult::success(result)))
        }
        None => {
            if u2_helpers::owned_read_row_exists(&client, u2_helpers::UNIT_TABLE, &flag).await? {
                Err(AppError::Forbidden)
            } else {
                Ok(Json(ActionResult::error("unit not found")))
            }
        }
    }
}

#[allow(non_snake_case)]
pub async fn organization_assemble_control_unit_list_flag_sub_nested(
    pool: Extension<Pool>,
    axum::extract::Path(flag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "WITH RECURSIVE sub AS (
                SELECT id FROM x_org_unit WHERE id = $1 AND deleted_at IS NULL
                UNION ALL
                SELECT u.id FROM x_org_unit u JOIN sub s ON u.parent_id = s.id WHERE u.deleted_at IS NULL
            )
            SELECT id, name, parent_id, level, sort, creator, create_time::text FROM x_org_unit
            WHERE id IN (SELECT id FROM sub) AND deleted_at IS NULL
            ORDER BY sort ASC, create_time DESC",
            &[&flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            let parent_id: Option<String> = row.get("parent_id");
            let level: i32 = row.get("level");
            let sort: i32 = row.get("sort");
            Value::Object(serde_json::Map::from_iter(
                [
                    (
                        "id".to_string(),
                        Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                    ),
                    (
                        "name".to_string(),
                        Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                    ),
                    (
                        "level".to_string(),
                        Value::Number(serde_json::Number::from(level)),
                    ),
                    (
                        "sort".to_string(),
                        Value::Number(serde_json::Number::from(sort)),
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
                ]
                .into_iter()
                .chain(parent_id.map(|v| ("parentId".to_string(), Value::String(v)))),
            ))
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
pub async fn organization_assemble_control_unit_list_flag_sup_nested(
    pool: Extension<Pool>,
    axum::extract::Path(flag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "WITH RECURSIVE sup AS (
                SELECT id, parent_id FROM x_org_unit WHERE id = $1 AND deleted_at IS NULL
                UNION ALL
                SELECT u.id, u.parent_id FROM x_org_unit u JOIN sup s ON u.id = s.parent_id WHERE u.deleted_at IS NULL
            )
            SELECT id, name, parent_id, level, sort, creator, create_time::text FROM x_org_unit
            WHERE id IN (SELECT id FROM sup) AND deleted_at IS NULL
            ORDER BY level ASC, sort ASC",
            &[&flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            let parent_id: Option<String> = row.get("parent_id");
            let level: i32 = row.get("level");
            let sort: i32 = row.get("sort");
            Value::Object(serde_json::Map::from_iter(
                [
                    (
                        "id".to_string(),
                        Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                    ),
                    (
                        "name".to_string(),
                        Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                    ),
                    (
                        "level".to_string(),
                        Value::Number(serde_json::Number::from(level)),
                    ),
                    (
                        "sort".to_string(),
                        Value::Number(serde_json::Number::from(sort)),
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
                ]
                .into_iter()
                .chain(parent_id.map(|v| ("parentId".to_string(), Value::String(v)))),
            ))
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
pub async fn organization_assemble_control_unit_list_flag_sup_nested_type_type(
    pool: Extension<Pool>,
    axum::extract::Path((flag, _ty)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    tracing::warn!("unit sup/nested/type: type param ignored (x_org_unit has no type column)");
    organization_assemble_control_unit_list_flag_sup_nested(pool, axum::extract::Path(flag)).await
}

// 安全审计（读 IDOR 批次 2）：人员搜索列表的读归属「本人 OR 管理员」。
// 归属谓词直接进 SQL 的 WHERE；creator 为 NULL 时 fail-closed（仅管理员可见）。
pub(crate) const PERSON_LIST_OWNER_PREDICATE: &str = "(creator = $2 OR EXISTS(\
     SELECT 1 FROM auth_person p \
       JOIN auth_person_role pr ON pr.person_id = p.id \
       JOIN auth_role r ON r.id = pr.role_id \
      WHERE (p.unique_id = $2 OR p.id = $2) \
        AND r.name = 'admin' AND r.deleted_at IS NULL AND r.disable = false))";

#[allow(non_snake_case)]
pub async fn organization_assemble_control_person_list_like(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Json(req): axum::extract::Json<PersonLikeRequest>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let actor = u2_helpers::require_session_opt(session)?.person_unique;
    let client = shared::db::acquire(&pool).await?;

    let name_pattern = req.name.unwrap_or_default();
    let like_pattern = format!("%{}%", shared::db::escape_like(&name_pattern));

    let rows = client
        .query(
            &format!(
                "SELECT id, name, mobile, email, unit_id, creator, create_time::text \
                   FROM x_org_person \
                  WHERE name ILIKE $1 AND deleted_at IS NULL AND {PERSON_LIST_OWNER_PREDICATE} \
                  ORDER BY create_time DESC LIMIT 100"
            ),
            &[&like_pattern, &actor],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    // 列表按归属收窄后允许返回空（不做存在性探测，避免通过 403 泄露“他人是否存在”）；
    // 非空与本人可见性由门禁的本人正控制用例覆盖。
    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                (
                    "mobile".to_string(),
                    Value::String(row.get::<_, Option<String>>("mobile").unwrap_or_default()),
                ),
                (
                    "email".to_string(),
                    Value::String(row.get::<_, Option<String>>("email").unwrap_or_default()),
                ),
                (
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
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
pub async fn export_export_all(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 全量组织数据导出属高危写面：任意登录用户可触发整库导出 ⇒ 收 admin 门。
    crate::u2_helpers::require_admin_opt(&pool, session.as_deref()).await?;
    let client = shared::db::acquire(&pool).await?;

    let export_id = uuid::Uuid::new_v4().to_string();
    client
        .execute("INSERT INTO x_org_export (id, type, status, create_time) VALUES ($1, 'all', 'pending', NOW())", &[&export_id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let row = client
        .query_opt(
            "SELECT id, type, status, create_time::text FROM x_org_export WHERE id = $1",
            &[&export_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "type".to_string(),
                    Value::String(row.get::<_, Option<String>>("type").unwrap_or_default()),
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
            ]));
            Ok(Json(ActionResult::success(result)))
        }
        None => Ok(Json(ActionResult::error(
            "export record not found after creation",
        ))),
    }
}

#[allow(non_snake_case)]
pub async fn export_result_flag_flag(
    pool: Extension<Pool>,
    axum::extract::Path(flag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT id, type, status, file_url, create_time::text FROM x_org_export WHERE id = $1",
            &[&flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "type".to_string(),
                    Value::String(row.get::<_, Option<String>>("type").unwrap_or_default()),
                ),
                (
                    "status".to_string(),
                    Value::String(row.get::<_, Option<String>>("status").unwrap_or_default()),
                ),
                (
                    "fileUrl".to_string(),
                    Value::String(row.get::<_, Option<String>>("file_url").unwrap_or_default()),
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
        None => Ok(Json(ActionResult::error("export not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn export_zhengwudingding_person(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 政务钉钉人员导出属高危写面：任意登录用户可触发人员数据导出 ⇒ 收 admin 门。
    crate::u2_helpers::require_admin_opt(&pool, session.as_deref()).await?;
    let client = shared::db::acquire(&pool).await?;

    let export_id = uuid::Uuid::new_v4().to_string();
    client
        .execute("INSERT INTO x_org_export (id, type, status, create_time) VALUES ($1, 'zhengwudingding', 'pending', NOW())", &[&export_id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let row = client
        .query_opt(
            "SELECT id, type, status, create_time::text FROM x_org_export WHERE id = $1",
            &[&export_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "type".to_string(),
                    Value::String(row.get::<_, Option<String>>("type").unwrap_or_default()),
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
            ]));
            Ok(Json(ActionResult::success(result)))
        }
        None => Ok(Json(ActionResult::error(
            "export record not found after creation",
        ))),
    }
}

#[allow(non_snake_case)]
pub async fn group_list_like_mockputtopost(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query("SELECT id, name, unit_id, type, creator, create_time::text FROM x_org_group ORDER BY create_time DESC", &[])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                (
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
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
#[allow(non_snake_case)]
pub async fn group_list_like_pinyin(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query("SELECT id, name, unit_id, type, creator, create_time::text FROM x_org_group ORDER BY create_time DESC", &[])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                (
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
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
#[allow(non_snake_case)]
pub async fn group_list_like_pinyin_mockputtopost(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query("SELECT id, name, unit_id, type, creator, create_time::text FROM x_org_group ORDER BY create_time DESC", &[])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                (
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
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

#[allow(non_snake_case)]
pub async fn group_list_pinyininitial(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query("SELECT id, name, unit_id, type, creator, create_time::text FROM x_org_group ORDER BY create_time DESC", &[])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                (
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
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
#[allow(non_snake_case)]
pub async fn group_list_pinyininitial_mockputtopost(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query("SELECT id, name, unit_id, type, creator, create_time::text FROM x_org_group ORDER BY create_time DESC", &[])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                (
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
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

#[allow(non_snake_case)]
pub async fn group_list_flag_sub_direct(
    pool: Extension<Pool>,
    axum::extract::Path(flag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT g.id, g.name, g.unit_id, g.type, g.creator, g.create_time::text FROM x_org_group g WHERE g.unit_id = $1 AND g.id != $1 AND g.deleted_at IS NULL ORDER BY g.create_time DESC LIMIT 100",
            &[&flag],
        )
        .await
        .map_err(|e| { eprintln!("DIAG org_sub_direct query err: {:?}", e); AppError::Internal })?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                (
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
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

#[allow(non_snake_case)]
pub async fn group_list_flag_sub_nested(
    pool: Extension<Pool>,
    axum::extract::Path(flag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "WITH RECURSIVE sub AS (SELECT id FROM x_org_unit WHERE id = $1 AND deleted_at IS NULL UNION ALL SELECT u.id FROM x_org_unit u JOIN sub s ON u.parent_id = s.id WHERE u.deleted_at IS NULL) SELECT g.id, g.name, g.unit_id, g.type, g.creator, g.create_time::text FROM x_org_group g JOIN sub s ON g.unit_id = s.id WHERE g.id != $2 AND g.deleted_at IS NULL ORDER BY g.create_time DESC",
            &[&flag, &flag],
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
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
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

#[allow(non_snake_case)]
pub async fn group_list_flag_sup_direct(
    pool: Extension<Pool>,
    axum::extract::Path(flag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT g2.id, g2.name, g2.unit_id, g2.type, g2.creator, g2.create_time::text \
             FROM x_org_group g1 \
             JOIN x_org_unit u1 ON g1.unit_id = u1.id AND u1.deleted_at IS NULL \
             JOIN x_org_unit pu ON pu.id = u1.parent_id AND pu.deleted_at IS NULL \
             JOIN x_org_group g2 ON g2.unit_id = pu.id AND g2.deleted_at IS NULL \
             WHERE g1.id = $1 AND g1.deleted_at IS NULL AND g2.id != $1 \
             ORDER BY g2.create_time DESC",
            &[&flag],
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
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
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

#[allow(non_snake_case)]
pub async fn group_list_flag_sup_nested(
    pool: Extension<Pool>,
    axum::extract::Path(flag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "WITH RECURSIVE sup AS (\
             SELECT id, parent_id FROM x_org_unit WHERE id = $1 AND deleted_at IS NULL \
             UNION ALL \
             SELECT u.id, u.parent_id FROM x_org_unit u JOIN sup s ON u.id = s.parent_id WHERE u.deleted_at IS NULL \
             ) \
             SELECT g.id, g.name, g.unit_id, g.type, g.creator, g.create_time::text \
             FROM x_org_group g JOIN sup s ON g.unit_id = s.id \
             WHERE g.id != $1 AND g.deleted_at IS NULL \
             ORDER BY g.create_time DESC",
            &[&flag],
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
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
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

#[allow(non_snake_case)]
pub async fn group_flag(
    pool: Extension<Pool>,
    axum::extract::Path(flag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT id, name, unit_id, type, creator, create_time::text FROM x_org_group WHERE id = $1",
            &[&flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                (
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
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
        None => Ok(Json(ActionResult::error("group not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn group_flag_add_member(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(flag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 安全审计（2026-10 二轮）：组成员变更 = 组织结构写，仅 admin（原任一登录用户
    // 可把任何人加进任意组，借群组-角色体系提权）。
    crate::u2_helpers::require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;

    let person_id = flag.clone();
    let result = client
        .execute(
            "INSERT INTO x_org_group_member (group_id, person_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
            &[&flag, &person_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("saved".to_string(), Value::Bool(result > 0))]),
    ))))
}

#[allow(non_snake_case)]
pub async fn group_flag_add_member_mockputtopost(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(flag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 同 group_flag_add_member：组织结构写仅 admin（安全审计 2026-10 二轮）。
    crate::u2_helpers::require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;

    let person_id = flag.clone();
    let result = client
        .execute(
            "INSERT INTO x_org_group_member (group_id, person_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
            &[&flag, &person_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("saved".to_string(), Value::Bool(result > 0))]),
    ))))
}

#[allow(non_snake_case)]
pub async fn group_flag_delete_member(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(flag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 同 group_flag_add_member：组织结构写仅 admin（安全审计 2026-10 二轮）。
    crate::u2_helpers::require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;

    let person_id = flag.clone();
    let result = client
        .execute(
            "DELETE FROM x_org_group_member WHERE group_id = $1 AND person_id = $2",
            &[&flag, &person_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("deleted".to_string(), Value::Bool(result > 0))]),
    ))))
}

#[allow(non_snake_case)]
pub async fn group_flag_delete_member_mockputtopost(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(flag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 同 group_flag_add_member：组织结构写仅 admin（安全审计 2026-10 二轮）。
    crate::u2_helpers::require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;

    let person_id = flag.clone();
    let result = client
        .execute(
            "DELETE FROM x_org_group_member WHERE group_id = $1 AND person_id = $2",
            &[&flag, &person_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("deleted".to_string(), Value::Bool(result > 0))]),
    ))))
}

#[allow(non_snake_case)]
pub async fn group_flag_mockdeletetoget(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(flag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 群组软删 = 组织结构写仅 admin（安全审计 2026-10 二轮）。
    crate::u2_helpers::require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT id, name, unit_id, type, creator, create_time::text FROM x_org_group WHERE id = $1",
            &[&flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if let Some(row) = row {
        client
            .execute(
                "UPDATE x_org_group SET deleted_at = NOW() WHERE id = $1 AND deleted_at IS NULL",
                &[&flag],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

        let result = Value::Object(serde_json::Map::from_iter([
            ("id".to_string(), Value::String(row.get("id"))),
            ("name".to_string(), Value::String(row.get("name"))),
            ("unitId".to_string(), Value::String(row.get("unit_id"))),
            ("type".to_string(), Value::String(row.get("type"))),
            ("creator".to_string(), Value::String(row.get("creator"))),
            (
                "createTime".to_string(),
                Value::String(
                    row.get::<_, Option<String>>("create_time")
                        .unwrap_or_default(),
                ),
            ),
        ]));
        Ok(Json(ActionResult::success(result)))
    } else {
        Ok(Json(ActionResult::error("group not found")))
    }
}

#[allow(non_snake_case)]
pub async fn group_flag_mockputtopost(
    pool: Extension<Pool>,
    axum::extract::Path(flag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT id, name, unit_id, type, creator, create_time::text FROM x_org_group WHERE id = $1",
            &[&flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                (
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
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
        None => Ok(Json(ActionResult::error("group not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn identity_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let actor = u2_helpers::require_session_opt(session)?.person_unique;
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            &format!(
                "SELECT id, name, unit_id FROM x_org_identity WHERE {}",
                u2_helpers::CREATOR_OWNER_PREDICATE
            ),
            &[&id, &actor],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                (
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
                ),
            ]));
            Ok(Json(ActionResult::success(result)))
        }
        None => {
            if u2_helpers::owned_read_row_exists(&client, u2_helpers::IDENTITY_TABLE, &id).await? {
                Err(AppError::Forbidden)
            } else {
                Ok(Json(ActionResult::error("identity not found")))
            }
        }
    }
}

#[allow(non_snake_case)]
pub async fn identity_list_like_mockputtopost(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query("SELECT id, name, unit_id, identity_id, creator, create_time::text FROM x_org_identity ORDER BY create_time DESC", &[])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                (
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
                ),
                (
                    "identityId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("identity_id")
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
pub async fn identity_list_like_pinyin(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query("SELECT id, name, unit_id, identity_id, creator, create_time::text FROM x_org_identity ORDER BY create_time DESC", &[])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                (
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
                ),
                (
                    "identityId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("identity_id")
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
pub async fn identity_list_like_pinyin_mockputtopost(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query("SELECT id, name, unit_id, identity_id, creator, create_time::text FROM x_org_identity ORDER BY create_time DESC", &[])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                (
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
                ),
                (
                    "identityId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("identity_id")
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
pub async fn identity_list_pinyininitial(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query("SELECT id, name, unit_id, identity_id, creator, create_time::text FROM x_org_identity ORDER BY create_time DESC", &[])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                (
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
                ),
                (
                    "identityId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("identity_id")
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
pub async fn identity_list_pinyininitial_mockputtopost(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query("SELECT id, name, unit_id, identity_id, creator, create_time::text FROM x_org_identity ORDER BY create_time DESC", &[])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                (
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
                ),
                (
                    "identityId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("identity_id")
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
pub async fn identity_flag(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(flag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let actor = u2_helpers::require_session_opt(session)?.person_unique;
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            &format!(
                "SELECT id, name, unit_id, identity_id, creator, create_time::text \
                 FROM x_org_identity WHERE {}",
                u2_helpers::CREATOR_OWNER_PREDICATE
            ),
            &[&flag, &actor],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                (
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
                ),
                (
                    "identityId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("identity_id")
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
            ]));
            Ok(Json(ActionResult::success(result)))
        }
        None => {
            if u2_helpers::owned_read_row_exists(&client, u2_helpers::IDENTITY_TABLE, &flag).await?
            {
                Err(AppError::Forbidden)
            } else {
                Ok(Json(ActionResult::error("identity not found")))
            }
        }
    }
}

#[allow(non_snake_case)]
pub async fn identity_flag_mockdeletetoget(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(flag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 身份软删 = 组织结构写仅 admin（安全审计 2026-10 二轮）。
    crate::u2_helpers::require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT id, name, unit_id, identity_id, creator, create_time::text FROM x_org_identity WHERE id = $1",
            &[&flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if let Some(row) = row {
        client
            .execute(
                "UPDATE x_org_identity SET deleted_at = NOW() WHERE id = $1 AND deleted_at IS NULL",
                &[&flag],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

        let result = Value::Object(serde_json::Map::from_iter([
            ("id".to_string(), Value::String(row.get("id"))),
            ("name".to_string(), Value::String(row.get("name"))),
            ("unitId".to_string(), Value::String(row.get("unit_id"))),
            (
                "identityId".to_string(),
                Value::String(
                    row.get::<_, Option<String>>("identity_id")
                        .unwrap_or_default(),
                ),
            ),
            ("creator".to_string(), Value::String(row.get("creator"))),
            (
                "createTime".to_string(),
                Value::String(
                    row.get::<_, Option<String>>("create_time")
                        .unwrap_or_default(),
                ),
            ),
        ]));
        Ok(Json(ActionResult::success(result)))
    } else {
        Ok(Json(ActionResult::error("identity not found")))
    }
}

#[allow(non_snake_case)]
pub async fn identity_flag_mockputtopost(
    pool: Extension<Pool>,
    axum::extract::Path(flag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT id, name, unit_id, identity_id, creator, create_time::text FROM x_org_identity WHERE id = $1",
            &[&flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                (
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
                ),
                (
                    "identityId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("identity_id")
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
            ]));
            Ok(Json(ActionResult::success(result)))
        }
        None => Ok(Json(ActionResult::error("identity not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn inputperson_template(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query("SELECT id, person_id, status, message, create_time::text FROM x_org_import_result ORDER BY create_time DESC", &[])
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
pub async fn inputperson_wipe(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query("SELECT id, person_id, status, message, create_time::text FROM x_org_import_result ORDER BY create_time DESC", &[])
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
pub async fn permissionsetting_list(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query("SELECT id, name, creator, create_time::text FROM x_org_permission_setting ORDER BY create_time DESC", &[])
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
pub async fn permissionsetting_flag(
    pool: Extension<Pool>,
    axum::extract::Path(flag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT id, name, unit_id, creator, create_time::text FROM x_org_permission_setting WHERE id = $1",
            &[&flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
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
        None => Ok(Json(ActionResult::error("permission setting not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn permissionsetting_flag_mockdeletetoget(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(flag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 权限配置软删 = 组织结构写仅 admin（安全审计 2026-10 二轮）。
    crate::u2_helpers::require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT id, name, unit_id, creator, create_time::text FROM x_org_permission_setting WHERE id = $1",
            &[&flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if let Some(row) = row {
        client
            .execute("UPDATE x_org_permission_setting SET deleted_at = NOW() WHERE id = $1 AND deleted_at IS NULL", &[&flag])
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

        let result = Value::Object(serde_json::Map::from_iter([
            ("id".to_string(), Value::String(row.get("id"))),
            ("name".to_string(), Value::String(row.get("name"))),
            ("unitId".to_string(), Value::String(row.get("unit_id"))),
            ("creator".to_string(), Value::String(row.get("creator"))),
            (
                "createTime".to_string(),
                Value::String(
                    row.get::<_, Option<String>>("create_time")
                        .unwrap_or_default(),
                ),
            ),
        ]));
        Ok(Json(ActionResult::success(result)))
    } else {
        Ok(Json(ActionResult::error("permission setting not found")))
    }
}

#[allow(non_snake_case)]
pub async fn permissionsetting_flag_mockputtopost(
    pool: Extension<Pool>,
    axum::extract::Path(flag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT id, name, unit_id, creator, create_time::text FROM x_org_permission_setting WHERE id = $1",
            &[&flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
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
        None => Ok(Json(ActionResult::error("permission setting not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn personattribute_flag(
    pool: Extension<Pool>,
    axum::extract::Path(flag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT id, person_id, attribute_key, attribute_value, creator, create_time::text FROM x_org_person_attribute WHERE id = $1",
            &[&flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("personId".to_string(), Value::String(row.get("person_id"))),
                (
                    "attributeKey".to_string(),
                    Value::String(row.get("attribute_key")),
                ),
                (
                    "attributeValue".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("attribute_value")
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
            ]));
            Ok(Json(ActionResult::success(result)))
        }
        None => Ok(Json(ActionResult::error("person attribute not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn personattribute_flag_mockdeletetoget(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(flag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 人员属性软删 = 组织结构写仅 admin（安全审计 2026-10 二轮）。
    crate::u2_helpers::require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT id, person_id, attribute_key, attribute_value, creator, create_time::text FROM x_org_person_attribute WHERE id = $1",
            &[&flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if let Some(row) = row {
        client
            .execute("UPDATE x_org_person_attribute SET deleted_at = NOW() WHERE id = $1 AND deleted_at IS NULL", &[&flag])
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

        let result = Value::Object(serde_json::Map::from_iter([
            ("id".to_string(), Value::String(row.get("id"))),
            ("personId".to_string(), Value::String(row.get("person_id"))),
            (
                "attributeKey".to_string(),
                Value::String(row.get("attribute_key")),
            ),
            (
                "attributeValue".to_string(),
                Value::String(row.get("attribute_value")),
            ),
            ("creator".to_string(), Value::String(row.get("creator"))),
            (
                "createTime".to_string(),
                Value::String(
                    row.get::<_, Option<String>>("create_time")
                        .unwrap_or_default(),
                ),
            ),
        ]));
        Ok(Json(ActionResult::success(result)))
    } else {
        Ok(Json(ActionResult::error("person attribute not found")))
    }
}

#[allow(non_snake_case)]
pub async fn personattribute_flag_mockputtopost(
    pool: Extension<Pool>,
    axum::extract::Path(flag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT id, person_id, attribute_key, attribute_value, creator, create_time::text FROM x_org_person_attribute WHERE id = $1",
            &[&flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("personId".to_string(), Value::String(row.get("person_id"))),
                (
                    "attributeKey".to_string(),
                    Value::String(row.get("attribute_key")),
                ),
                (
                    "attributeValue".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("attribute_value")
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
            ]));
            Ok(Json(ActionResult::success(result)))
        }
        None => Ok(Json(ActionResult::error("person attribute not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn personcard_listgrouptypes(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let actor = crate::u2_helpers::require_session_opt(session)?.person_unique;
    let client = shared::db::acquire(&pool).await?;

    let sql = format!(
        "SELECT id, name, mobile, email, unit_id, creator, create_time::text FROM x_org_person WHERE deleted_at IS NULL AND {} ORDER BY create_time DESC",
        crate::u2_person::owner_scope("creator", "$1")
    );
    let rows = client
        .query(&sql, &[&actor])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            let mobile: Option<String> = row.get("mobile");
            let email: Option<String> = row.get("email");
            let unit_id: Option<String> = row.get("unit_id");
            let creator: Option<String> = row.get("creator");
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                ("mobile".to_string(), mobile.unwrap_or_default().into()),
                ("email".to_string(), email.unwrap_or_default().into()),
                ("unitId".to_string(), unit_id.unwrap_or_default().into()),
                ("creator".to_string(), creator.unwrap_or_default().into()),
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
pub async fn personcard_listpaging_page_page_size_size_mockputtopost(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((page, size)): axum::extract::Path<(i64, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let actor = crate::u2_helpers::require_session_opt(session)?.person_unique;
    let client = shared::db::acquire(&pool).await?;

    let (limit, offset) = shared::response::page_window(page, size)?;

    let sql = format!(
        "SELECT id, name, mobile, email, unit_id, creator, create_time::text FROM x_org_person WHERE deleted_at IS NULL AND {} ORDER BY create_time DESC LIMIT $1 OFFSET $2",
        crate::u2_person::owner_scope("creator", "$3")
    );
    let rows = client
        .query(&sql, &[&limit, &offset, &actor])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                (
                    "mobile".to_string(),
                    Value::String(row.get::<_, Option<String>>("mobile").unwrap_or_default()),
                ),
                (
                    "email".to_string(),
                    Value::String(row.get::<_, Option<String>>("email").unwrap_or_default()),
                ),
                (
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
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
        size,
    )))
}

#[allow(non_snake_case)]
pub async fn personcard_listpagingwithgroup_page_page_size_size_mockputtopost(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((page, size)): axum::extract::Path<(i64, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let actor = crate::u2_helpers::require_session_opt(session)?.person_unique;
    let client = shared::db::acquire(&pool).await?;

    let (limit, offset) = shared::response::page_window(page, size)?;

    let sql = format!(
        "SELECT id, name, mobile, email, unit_id, creator, create_time::text FROM x_org_person WHERE deleted_at IS NULL AND {} ORDER BY create_time DESC LIMIT $1 OFFSET $2",
        crate::u2_person::owner_scope("creator", "$3")
    );
    let rows = client
        .query(&sql, &[&limit, &offset, &actor])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                (
                    "mobile".to_string(),
                    Value::String(row.get::<_, Option<String>>("mobile").unwrap_or_default()),
                ),
                (
                    "email".to_string(),
                    Value::String(row.get::<_, Option<String>>("email").unwrap_or_default()),
                ),
                (
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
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
        size,
    )))
}

#[allow(non_snake_case)]
pub async fn personcard_mylist(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let actor = crate::u2_helpers::require_session_opt(session)?.person_unique;
    let client = shared::db::acquire(&pool).await?;

    let sql = format!(
        "SELECT id, name, mobile, email, unit_id, creator, create_time::text FROM x_org_person WHERE deleted_at IS NULL AND {} ORDER BY create_time DESC",
        crate::u2_person::owner_scope("creator", "$1")
    );
    let rows = client
        .query(&sql, &[&actor])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            let mobile: Option<String> = row.get("mobile");
            let email: Option<String> = row.get("email");
            let unit_id: Option<String> = row.get("unit_id");
            let creator: Option<String> = row.get("creator");
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                ("mobile".to_string(), mobile.unwrap_or_default().into()),
                ("email".to_string(), email.unwrap_or_default().into()),
                ("unitId".to_string(), unit_id.unwrap_or_default().into()),
                ("creator".to_string(), creator.unwrap_or_default().into()),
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
pub async fn personcard_flag(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(flag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let actor = crate::u2_helpers::require_session_opt(session)?.person_unique;
    let client = shared::db::acquire(&pool).await?;

    // 「本人 OR 管理员」：id 命中本人（读自己档案）或 creator 命中本人，写进 WHERE。
    let sql = format!(
        "SELECT id, name, mobile, email, unit_id, creator, create_time::text FROM x_org_person WHERE id = $1 AND deleted_at IS NULL AND (id = $2 OR {})",
        crate::u2_person::owner_scope("creator", "$2")
    );
    let row = client
        .query_opt(&sql, &[&flag, &actor])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                (
                    "mobile".to_string(),
                    Value::String(row.get::<_, Option<String>>("mobile").unwrap_or_default()),
                ),
                (
                    "email".to_string(),
                    Value::String(row.get::<_, Option<String>>("email").unwrap_or_default()),
                ),
                (
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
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
            if crate::u2_helpers::owned_read_row_exists(&client, "x_org_person", &flag).await? {
                Err(AppError::Forbidden)
            } else {
                Ok(Json(ActionResult::error("person not found")))
            }
        }
    }
}

#[allow(non_snake_case)]
pub async fn personcard_flag_mockdeletetoget(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(flag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 人员记录软删 = 组织结构写仅 admin（安全审计 2026-10 二轮）。
    crate::u2_helpers::require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT id, name, mobile, email, unit_id, creator, create_time::text FROM x_org_person WHERE id = $1 AND deleted_at IS NULL",
            &[&flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if let Some(row) = row {
        client
            .execute(
                "UPDATE x_org_person SET deleted_at = NOW() WHERE id = $1 AND deleted_at IS NULL",
                &[&flag],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

        let result = Value::Object(serde_json::Map::from_iter([
            ("id".to_string(), Value::String(row.get("id"))),
            ("name".to_string(), Value::String(row.get("name"))),
            ("mobile".to_string(), Value::String(row.get("mobile"))),
            ("email".to_string(), Value::String(row.get("email"))),
            ("unitId".to_string(), Value::String(row.get("unit_id"))),
            ("creator".to_string(), Value::String(row.get("creator"))),
            (
                "createTime".to_string(),
                Value::String(
                    row.get::<_, Option<String>>("create_time")
                        .unwrap_or_default(),
                ),
            ),
        ]));
        Ok(Json(ActionResult::success(result)))
    } else {
        Ok(Json(ActionResult::error("person not found")))
    }
}

#[allow(non_snake_case)]
pub async fn role_list_like_mockputtopost(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query("SELECT id, name, description, creator, create_time::text FROM x_org_role ORDER BY create_time DESC", &[])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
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
pub async fn role_list_like_pinyin(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query("SELECT id, name, description, creator, create_time::text FROM x_org_role ORDER BY create_time DESC", &[])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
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
pub async fn role_list_like_pinyin_mockputtopost(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query("SELECT id, name, description, creator, create_time::text FROM x_org_role ORDER BY create_time DESC", &[])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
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
pub async fn role_list_pinyininitial(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query("SELECT id, name, description, creator, create_time::text FROM x_org_role ORDER BY create_time DESC", &[])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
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
pub async fn role_list_pinyininitial_mockputtopost(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query("SELECT id, name, description, creator, create_time::text FROM x_org_role ORDER BY create_time DESC", &[])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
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
pub async fn role_flag_mockdeletetoget(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(flag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 角色软删 = 组织结构写仅 admin（安全审计 2026-10 二轮）。
    crate::u2_helpers::require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT id, name, description, creator, create_time::text FROM x_org_role WHERE id = $1",
            &[&flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if let Some(row) = row {
        client
            .execute(
                "UPDATE x_org_role SET deleted_at = NOW() WHERE id = $1 AND deleted_at IS NULL",
                &[&flag],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

        let result = Value::Object(serde_json::Map::from_iter([
            ("id".to_string(), Value::String(row.get("id"))),
            ("name".to_string(), Value::String(row.get("name"))),
            (
                "description".to_string(),
                Value::String(row.get("description")),
            ),
            ("creator".to_string(), Value::String(row.get("creator"))),
            (
                "createTime".to_string(),
                Value::String(
                    row.get::<_, Option<String>>("create_time")
                        .unwrap_or_default(),
                ),
            ),
        ]));
        Ok(Json(ActionResult::success(result)))
    } else {
        Ok(Json(ActionResult::error("role not found")))
    }
}

#[allow(non_snake_case)]
pub async fn role_flag_mockputtopost(
    pool: Extension<Pool>,
    axum::extract::Path(flag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT id, name, description, creator, create_time::text FROM x_org_role WHERE id = $1",
            &[&flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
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
            ]));
            Ok(Json(ActionResult::success(result)))
        }
        None => Ok(Json(ActionResult::error("role not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn unitattribute_flag(
    pool: Extension<Pool>,
    axum::extract::Path(flag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT id, unit_id, attribute_key, attribute_value, creator, create_time::text FROM x_org_unit_attribute WHERE id = $1",
            &[&flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("unitId".to_string(), Value::String(row.get("unit_id"))),
                (
                    "attributeKey".to_string(),
                    Value::String(row.get("attribute_key")),
                ),
                (
                    "attributeValue".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("attribute_value")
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
            ]));
            Ok(Json(ActionResult::success(result)))
        }
        None => Ok(Json(ActionResult::error("unit attribute not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn unitattribute_flag_mockdeletetoget(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(flag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 单位属性软删 = 组织结构写仅 admin（安全审计 2026-10 二轮）。
    crate::u2_helpers::require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT id, unit_id, attribute_key, attribute_value, creator, create_time::text FROM x_org_unit_attribute WHERE id = $1",
            &[&flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if let Some(row) = row {
        client
            .execute("UPDATE x_org_unit_attribute SET deleted_at = NOW() WHERE id = $1 AND deleted_at IS NULL", &[&flag])
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

        let result = Value::Object(serde_json::Map::from_iter([
            ("id".to_string(), Value::String(row.get("id"))),
            ("unitId".to_string(), Value::String(row.get("unit_id"))),
            (
                "attributeKey".to_string(),
                Value::String(row.get("attribute_key")),
            ),
            (
                "attributeValue".to_string(),
                Value::String(row.get("attribute_value")),
            ),
            ("creator".to_string(), Value::String(row.get("creator"))),
            (
                "createTime".to_string(),
                Value::String(
                    row.get::<_, Option<String>>("create_time")
                        .unwrap_or_default(),
                ),
            ),
        ]));
        Ok(Json(ActionResult::success(result)))
    } else {
        Ok(Json(ActionResult::error("unit attribute not found")))
    }
}

#[allow(non_snake_case)]
pub async fn unitattribute_flag_mockputtopost(
    pool: Extension<Pool>,
    axum::extract::Path(flag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT id, unit_id, attribute_key, attribute_value, creator, create_time::text FROM x_org_unit_attribute WHERE id = $1",
            &[&flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("unitId".to_string(), Value::String(row.get("unit_id"))),
                (
                    "attributeKey".to_string(),
                    Value::String(row.get("attribute_key")),
                ),
                (
                    "attributeValue".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("attribute_value")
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
            ]));
            Ok(Json(ActionResult::success(result)))
        }
        None => Ok(Json(ActionResult::error("unit attribute not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn unitduty_distinct_name(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query("SELECT DISTINCT name FROM x_org_duty ORDER BY name", &[])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([(
                "name".to_string(),
                Value::String(row.get("name")),
            )]))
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
pub async fn unitduty_flag_mockputtopost(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(flag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 职务排序写 = 组织结构写仅 admin（安全审计 2026-10 二轮）。
    crate::u2_helpers::require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;

    let result = client
        .execute(
            "UPDATE x_org_duty SET sort = sort + 1 WHERE id = $1",
            &[&flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("saved".to_string(), Value::Bool(result > 0))]),
    ))))
}

#[allow(non_snake_case)]
pub async fn unitduty_flag_mockdeletetoget(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(flag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 职务删除 = 组织结构写仅 admin（安全审计 2026-10 二轮）。
    crate::u2_helpers::require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;

    let result = client
        .execute("DELETE FROM x_org_duty WHERE id = $1", &[&flag])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("deleted".to_string(), Value::Bool(result > 0))]),
    ))))
}

#[allow(non_snake_case)]
pub async fn unitduty_flag(
    pool: Extension<Pool>,
    axum::extract::Path(flag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT id, name, unit_id, identity_id, creator, create_time::text FROM x_org_duty WHERE id = $1",
            &[&flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                (
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
                ),
                (
                    "identityId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("identity_id")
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
            ]));
            Ok(Json(ActionResult::success(result)))
        }
        None => Ok(Json(ActionResult::error("unit duty not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn unitduty_update_member(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query("SELECT id, name, unit_id, identity_id, creator, create_time::text FROM x_org_duty ORDER BY create_time DESC", &[])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                (
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
                ),
                (
                    "identityId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("identity_id")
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
pub async fn unitduty_list_flag_prev_count(
    pool: Extension<Pool>,
    axum::extract::Path((flag, count_str)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let count: i64 = count_str.parse().unwrap_or(10);
    let rows = if flag == "0" {
        client.query(
            &format!(
                "SELECT id, name, unit_id, identity_id, creator, create_time::text FROM x_org_duty ORDER BY {} LIMIT $1",
                created_at_keyset("x_org_duty").order_by(false)
            ),
            &[&count],
        ).await?
    } else {
        let mut window = client.query(
            &format!(
                "SELECT id, name, unit_id, identity_id, creator, create_time::text FROM x_org_duty WHERE {} ORDER BY {} LIMIT $2",
                created_at_keyset("x_org_duty").predicate(false),
                created_at_keyset("x_org_duty").order_by(true),
            ),
            &[&flag, &count],
        ).await?;
        window.reverse();
        window
    };

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                (
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
                ),
                (
                    "identityId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("identity_id")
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
pub async fn unitduty_list_flag_next_count(
    pool: Extension<Pool>,
    axum::extract::Path((flag, count_str)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let count: i64 = count_str.parse().unwrap_or(10);
    let rows = if flag == "0" {
        client.query(
            &format!(
                "SELECT id, name, unit_id, identity_id, creator, create_time::text FROM x_org_duty ORDER BY {} LIMIT $1",
                created_at_keyset("x_org_duty").order_by(false)
            ),
            &[&count],
        ).await?
    } else {
        client.query(
            &format!(
                "SELECT id, name, unit_id, identity_id, creator, create_time::text FROM x_org_duty WHERE {} ORDER BY {} LIMIT $2",
                next_where(&created_at_keyset("x_org_duty")),
                created_at_keyset("x_org_duty").order_by(false),
            ),
            &[&flag, &count],
        ).await?
    };

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                (
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
                ),
                (
                    "identityId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("identity_id")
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
pub async fn unitduty_list_unit_unitFlag(
    pool: Extension<Pool>,
    axum::extract::Path(unit_flag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query("SELECT id, name, unit_id, identity_id, creator, create_time::text FROM x_org_duty WHERE unit_id = $1 ORDER BY create_time DESC LIMIT 100", &[&unit_flag])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                (
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
                ),
                (
                    "identityId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("identity_id")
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
pub async fn unitduty_list_name_name(
    pool: Extension<Pool>,
    axum::extract::Path(name): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let pattern = format!("%{}%", shared::db::escape_like(&name));
    let rows = client
        .query("SELECT id, name, unit_id, identity_id, creator, create_time::text FROM x_org_duty WHERE name ILIKE $1 ORDER BY create_time DESC", &[&pattern])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                (
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
                ),
                (
                    "identityId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("identity_id")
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
pub async fn unitduty_list_like(
    pool: Extension<Pool>,
    axum::extract::Json(req): axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let name = req.get("name").and_then(|v| v.as_str()).unwrap_or_default();
    let pattern = format!("%{}%", shared::db::escape_like(name));
    let rows = client
        .query("SELECT id, name, unit_id, identity_id, creator, create_time::text FROM x_org_duty WHERE name ILIKE $1 ORDER BY create_time DESC", &[&pattern])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                (
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
                ),
                (
                    "identityId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("identity_id")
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
pub async fn unitduty_list_identity_identityFlag(
    pool: Extension<Pool>,
    axum::extract::Path(identity_flag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query("SELECT id, name, unit_id, identity_id, creator, create_time::text FROM x_org_duty WHERE identity_id = $1 ORDER BY create_time DESC LIMIT 100", &[&identity_flag])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                (
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
                ),
                (
                    "identityId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("identity_id")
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
pub async fn unitduty_distinct_name_like_key(
    pool: Extension<Pool>,
    axum::extract::Path(key): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let pattern = format!("%{}%", shared::db::escape_like(&key));
    let rows = client
        .query(
            "SELECT DISTINCT name FROM x_org_duty WHERE name ILIKE $1 ORDER BY name",
            &[&pattern],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([(
                "name".to_string(),
                Value::String(row.get("name")),
            )]))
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
pub async fn unitattribute_list_flag_prev_count(
    pool: Extension<Pool>,
    axum::extract::Path((flag, count_str)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let count: i64 = count_str.parse().unwrap_or(10);
    let rows = if flag == "0" {
        client.query(
            &format!(
                "SELECT id, unit_id, attribute_key, attribute_value, creator, create_time::text FROM x_org_unit_attribute ORDER BY {} LIMIT $1",
                created_at_keyset("x_org_unit_attribute").order_by(false)
            ),
            &[&count],
        ).await?
    } else {
        let mut window = client.query(
            &format!(
                "SELECT id, unit_id, attribute_key, attribute_value, creator, create_time::text FROM x_org_unit_attribute WHERE {} ORDER BY {} LIMIT $2",
                created_at_keyset("x_org_unit_attribute").predicate(false),
                created_at_keyset("x_org_unit_attribute").order_by(true),
            ),
            &[&flag, &count],
        ).await?;
        window.reverse();
        window
    };

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("unitId".to_string(), Value::String(row.get("unit_id"))),
                (
                    "attributeKey".to_string(),
                    Value::String(row.get("attribute_key")),
                ),
                (
                    "attributeValue".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("attribute_value")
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
pub async fn unitattribute_list_flag_next_count(
    pool: Extension<Pool>,
    axum::extract::Path((flag, count_str)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let count: i64 = count_str.parse().unwrap_or(10);
    let rows = if flag == "0" {
        client.query(
            &format!(
                "SELECT id, unit_id, attribute_key, attribute_value, creator, create_time::text FROM x_org_unit_attribute ORDER BY {} LIMIT $1",
                created_at_keyset("x_org_unit_attribute").order_by(false)
            ),
            &[&count],
        ).await?
    } else {
        client.query(
            &format!(
                "SELECT id, unit_id, attribute_key, attribute_value, creator, create_time::text FROM x_org_unit_attribute WHERE {} ORDER BY {} LIMIT $2",
                next_where(&created_at_keyset("x_org_unit_attribute")),
                created_at_keyset("x_org_unit_attribute").order_by(false),
            ),
            &[&flag, &count],
        ).await?
    };

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("unitId".to_string(), Value::String(row.get("unit_id"))),
                (
                    "attributeKey".to_string(),
                    Value::String(row.get("attribute_key")),
                ),
                (
                    "attributeValue".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("attribute_value")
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
pub async fn unitattribute_list_unit_flag(
    pool: Extension<Pool>,
    axum::extract::Path(unit_flag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query("SELECT id, unit_id, attribute_key, attribute_value, creator, create_time::text FROM x_org_unit_attribute WHERE unit_id = $1 ORDER BY create_time DESC LIMIT 100", &[&unit_flag])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("unitId".to_string(), Value::String(row.get("unit_id"))),
                (
                    "attributeKey".to_string(),
                    Value::String(row.get("attribute_key")),
                ),
                (
                    "attributeValue".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("attribute_value")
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
pub async fn role_list_flag_prev_count(
    pool: Extension<Pool>,
    axum::extract::Path((flag, count_str)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let count: i64 = count_str.parse().unwrap_or(10);
    let rows = if flag == "0" {
        client.query(
            "SELECT id, name, description, creator, create_time::text FROM x_org_role ORDER BY create_time DESC LIMIT $1",
            &[&count],
        ).await?
    } else {
        let mut window = client.query(
            &format!(
                "SELECT id, name, description, creator, create_time::text FROM x_org_role WHERE {} ORDER BY {} LIMIT $2",
                created_at_keyset("x_org_role").predicate(false),
                created_at_keyset("x_org_role").order_by(true),
            ),
            &[&flag, &count],
        ).await?;
        window.reverse();
        window
    };

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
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
pub async fn role_list_person_personFlag(
    pool: Extension<Pool>,
    axum::extract::Path(person_flag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query("SELECT id, name, description, creator, create_time::text FROM x_org_role WHERE creator = $1 ORDER BY create_time DESC", &[&person_flag])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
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
pub async fn role_list_like(
    pool: Extension<Pool>,
    axum::extract::Json(req): axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let name = req.get("name").and_then(|v| v.as_str()).unwrap_or_default();
    let pattern = format!("%{}%", shared::db::escape_like(name));
    let rows = client
        .query("SELECT id, name, description, creator, create_time::text FROM x_org_role WHERE name ILIKE $1 ORDER BY create_time DESC", &[&pattern])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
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
pub async fn role_list_group_groupFlag(
    pool: Extension<Pool>,
    axum::extract::Path(group_flag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query("SELECT r.id, r.name, r.description, r.creator, r.create_time::text FROM x_org_role r JOIN x_org_group_role gr ON gr.role_id = r.id WHERE gr.group_id = $1 AND r.deleted_at IS NULL ORDER BY r.create_time DESC", &[&group_flag])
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
pub async fn personcard_listpagingwithgroup_page_page_size_size(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((page, size)): axum::extract::Path<(i64, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let actor = crate::u2_helpers::require_session_opt(session)?.person_unique;
    let client = shared::db::acquire(&pool).await?;

    let (limit, offset) = shared::response::page_window(page, size)?;

    let sql = format!(
        "SELECT id, name, mobile, email, unit_id, creator, create_time::text FROM x_org_person WHERE deleted_at IS NULL AND {} ORDER BY create_time DESC LIMIT $1 OFFSET $2",
        crate::u2_person::owner_scope("creator", "$3")
    );
    let rows = client
        .query(&sql, &[&limit, &offset, &actor])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                (
                    "mobile".to_string(),
                    Value::String(row.get::<_, Option<String>>("mobile").unwrap_or_default()),
                ),
                (
                    "email".to_string(),
                    Value::String(row.get::<_, Option<String>>("email").unwrap_or_default()),
                ),
                (
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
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
        size,
    )))
}

#[allow(non_snake_case)]
pub async fn personcard_listpaging_page_page_size_size(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((page, size)): axum::extract::Path<(i64, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let actor = crate::u2_helpers::require_session_opt(session)?.person_unique;
    let client = shared::db::acquire(&pool).await?;

    let (limit, offset) = shared::response::page_window(page, size)?;

    let sql = format!(
        "SELECT id, name, mobile, email, unit_id, creator, create_time::text FROM x_org_person WHERE deleted_at IS NULL AND {} ORDER BY create_time DESC LIMIT $1 OFFSET $2",
        crate::u2_person::owner_scope("creator", "$3")
    );
    let rows = client
        .query(&sql, &[&limit, &offset, &actor])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                (
                    "mobile".to_string(),
                    Value::String(row.get::<_, Option<String>>("mobile").unwrap_or_default()),
                ),
                (
                    "email".to_string(),
                    Value::String(row.get::<_, Option<String>>("email").unwrap_or_default()),
                ),
                (
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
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
        size,
    )))
}

#[allow(non_snake_case)]
pub async fn personcard_listVCf_idList(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id_list): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let actor = crate::u2_helpers::require_session_opt(session)?.person_unique;
    let client = shared::db::acquire(&pool).await?;

    let ids: Vec<&str> = id_list.split(',').collect();
    let sql = format!(
        "SELECT id, name, mobile, email, unit_id FROM x_org_person WHERE id = ANY($1) AND deleted_at IS NULL AND (id = $2 OR {})",
        crate::u2_person::owner_scope("creator", "$2")
    );
    let rows = client
        .query(&sql, &[&ids, &actor])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                (
                    "mobile".to_string(),
                    Value::String(row.get::<_, Option<String>>("mobile").unwrap_or_default()),
                ),
                (
                    "email".to_string(),
                    Value::String(row.get::<_, Option<String>>("email").unwrap_or_default()),
                ),
                (
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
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
pub async fn personcard_listPersonalVCf_idList(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id_list): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let actor = crate::u2_helpers::require_session_opt(session)?.person_unique;
    let client = shared::db::acquire(&pool).await?;

    let ids: Vec<&str> = id_list.split(',').collect();
    let sql = format!(
        "SELECT id, name, mobile, email, unit_id FROM x_org_person WHERE id = ANY($1) AND deleted_at IS NULL AND (id = $2 OR {})",
        crate::u2_person::owner_scope("creator", "$2")
    );
    let rows = client
        .query(&sql, &[&ids, &actor])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                (
                    "mobile".to_string(),
                    Value::String(row.get::<_, Option<String>>("mobile").unwrap_or_default()),
                ),
                (
                    "email".to_string(),
                    Value::String(row.get::<_, Option<String>>("email").unwrap_or_default()),
                ),
                (
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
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
pub async fn personcard_createQR_cardId(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(card_id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 对任意人员记录写 qr_code = 越权 IDOR 面，仅 admin（安全审计 2026-10 二轮）。
    crate::u2_helpers::require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;

    // QR 图像渲染未实现：落自描述校验 payload（此前误写 api.example.com 占位
    // 假域名——外部不可解析的 URL 会被当真实数据消费）。
    let qr_code = format!("personcard:{card_id}");
    client
        .execute(
            "UPDATE x_org_person SET qr_code = $1 WHERE id = $2",
            &[&qr_code, &card_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let row = client
        .query_opt(
            "SELECT id, name, mobile, email, unit_id, creator, create_time::text FROM x_org_person WHERE id = $1 AND deleted_at IS NULL",
            &[&card_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                (
                    "mobile".to_string(),
                    Value::String(row.get::<_, Option<String>>("mobile").unwrap_or_default()),
                ),
                (
                    "email".to_string(),
                    Value::String(row.get::<_, Option<String>>("email").unwrap_or_default()),
                ),
                (
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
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
        None => Ok(Json(ActionResult::error("person not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn personcard_createCode_cardId(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(card_id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 对任意人员记录写 card_code = 越权 IDOR 面，仅 admin（安全审计 2026-10 二轮）。
    crate::u2_helpers::require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;

    let code = uuid::Uuid::new_v4().to_string();
    client
        .execute(
            "UPDATE x_org_person SET card_code = $1 WHERE id = $2",
            &[&code, &card_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let row = client
        .query_opt(
            "SELECT id, name, mobile, email, unit_id, creator, create_time::text FROM x_org_person WHERE id = $1 AND deleted_at IS NULL",
            &[&card_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                (
                    "mobile".to_string(),
                    Value::String(row.get::<_, Option<String>>("mobile").unwrap_or_default()),
                ),
                (
                    "email".to_string(),
                    Value::String(row.get::<_, Option<String>>("email").unwrap_or_default()),
                ),
                (
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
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
        None => Ok(Json(ActionResult::error("person not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn personattribute_list_flag_prev_count(
    pool: Extension<Pool>,
    axum::extract::Path((flag, count_str)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let count: i64 = count_str.parse().unwrap_or(10);
    let rows = if flag == "0" {
        client.query(
            &format!(
                "SELECT id, person_id, attribute_key, attribute_value, creator, create_time::text FROM x_org_person_attribute ORDER BY {} LIMIT $1",
                created_at_keyset("x_org_person_attribute").order_by(false)
            ),
            &[&count],
        ).await?
    } else {
        let mut window = client.query(
            &format!(
                "SELECT id, person_id, attribute_key, attribute_value, creator, create_time::text FROM x_org_person_attribute WHERE {} ORDER BY {} LIMIT $2",
                created_at_keyset("x_org_person_attribute").predicate(false),
                created_at_keyset("x_org_person_attribute").order_by(true),
            ),
            &[&flag, &count],
        ).await?;
        window.reverse();
        window
    };

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("personId".to_string(), Value::String(row.get("person_id"))),
                (
                    "attributeKey".to_string(),
                    Value::String(row.get("attribute_key")),
                ),
                (
                    "attributeValue".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("attribute_value")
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
pub async fn personattribute_list_flag_next_count(
    pool: Extension<Pool>,
    axum::extract::Path((flag, count_str)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let count: i64 = count_str.parse().unwrap_or(10);
    let rows = if flag == "0" {
        client.query(
            &format!(
                "SELECT id, person_id, attribute_key, attribute_value, creator, create_time::text FROM x_org_person_attribute ORDER BY {} LIMIT $1",
                created_at_keyset("x_org_person_attribute").order_by(false)
            ),
            &[&count],
        ).await?
    } else {
        client.query(
            &format!(
                "SELECT id, person_id, attribute_key, attribute_value, creator, create_time::text FROM x_org_person_attribute WHERE {} ORDER BY {} LIMIT $2",
                next_where(&created_at_keyset("x_org_person_attribute")),
                created_at_keyset("x_org_person_attribute").order_by(false),
            ),
            &[&flag, &count],
        ).await?
    };

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("personId".to_string(), Value::String(row.get("person_id"))),
                (
                    "attributeKey".to_string(),
                    Value::String(row.get("attribute_key")),
                ),
                (
                    "attributeValue".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("attribute_value")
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
pub async fn personattribute_list_person_personFlag(
    pool: Extension<Pool>,
    axum::extract::Path(person_flag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query("SELECT id, person_id, attribute_key, attribute_value, creator, create_time::text FROM x_org_person_attribute WHERE person_id = $1 AND deleted_at IS NULL ORDER BY create_time DESC LIMIT 100", &[&person_flag])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("personId".to_string(), Value::String(row.get("person_id"))),
                (
                    "attributeKey".to_string(),
                    Value::String(row.get("attribute_key")),
                ),
                (
                    "attributeValue".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("attribute_value")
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
pub async fn loginrecord_stream(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(stream): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let actor = u2_helpers::require_session_opt(session)?.person_unique;
    let client = shared::db::acquire(&pool).await?;

    // 登录记录含 IP / 设备等审计信息：非管理员只能读自己的行（person_id 归属收窄），
    // 管理员保留全量审计口径。归属条件写进 SQL WHERE，不做「先查后判」。
    let rows = if shared::middleware::is_admin(&pool, &actor).await {
        client
            .query("SELECT id, person_id, login_time::text AS login_time, ip, device FROM x_org_login_record WHERE stream = $1 ORDER BY login_time DESC LIMIT 100", &[&stream])
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
    } else {
        client
            .query("SELECT id, person_id, login_time::text AS login_time, ip, device FROM x_org_login_record WHERE stream = $1 AND person_id = $2 ORDER BY login_time DESC LIMIT 100", &[&stream, &actor])
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
    };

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
                    "loginTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("login_time")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "ip".to_string(),
                    Value::String(row.get::<_, Option<String>>("ip").unwrap_or_default()),
                ),
                (
                    "device".to_string(),
                    Value::String(row.get::<_, Option<String>>("device").unwrap_or_default()),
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
pub async fn inputperson_result_flag_flag(
    pool: Extension<Pool>,
    axum::extract::Path(flag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query("SELECT id, person_id, status, message, create_time::text FROM x_org_import_result WHERE import_id = $1 ORDER BY create_time DESC", &[&flag])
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
pub async fn identity_flag_order_before_followFlag(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path((flag, follow_flag)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 身份排序写 = 组织结构写仅 admin（安全审计 2026-10 二轮）。
    crate::u2_helpers::require_admin(&pool, &session).await?;
    let mut client = shared::db::acquire(&pool).await?;

    let identity_row = client
        .query_opt(
            "SELECT id, unit_id FROM x_org_identity WHERE id = $1",
            &[&flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let identity_row = match identity_row {
        Some(row) => row,
        None => return Ok(Json(ActionResult::error("identity not found"))),
    };

    let unit_id: String = identity_row
        .get::<_, Option<String>>("unit_id")
        .unwrap_or_default();

    let follow_identity = if follow_flag != "(0)" {
        client
            .query_opt(
                "SELECT id FROM x_org_identity WHERE id = $1",
                &[&follow_flag],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
    } else {
        None
    };

    let rows = client
        .query(
            "SELECT id FROM x_org_identity WHERE unit_id = $1 ORDER BY create_time DESC",
            &[&unit_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let mut ids: Vec<String> = rows.iter().map(|row| row.get("id")).collect();

    if follow_identity.is_none() {
        ids.retain(|id| id != &flag);
        ids.push(flag);
    } else {
        let follow_id: String = follow_identity.map(|row| row.get("id")).unwrap_or_default();
        let mut new_ids = Vec::new();
        for id in ids {
            if id == follow_id {
                new_ids.push(flag.clone());
            }
            if id != flag {
                new_ids.push(id);
            }
        }
        ids = new_ids;
    }

    let mut order_result: u64 = 0;
    // 整表重排 order_number 须原子：中途失败留下半排序（部分行新序号、部分旧序号）
    // 的错乱/重号身份顺序。
    let tx = client.transaction().await?;
    for (index, id) in ids.iter().enumerate() {
        // x_org_identity.order_number 实列是 bigint（information_schema 现场确认），
        // 绑定 i32 会 ToSql WrongType → 500；改用 i64。
        let order_num = (index + 1) as i64;
        order_result += tx
            .execute(
                "UPDATE x_org_identity SET order_number = $1 WHERE id = $2",
                &[&order_num, id],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    }
    tx.commit().await?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("success".to_string(), Value::Bool(order_result > 0))]),
    ))))
}

#[allow(non_snake_case)]
pub async fn identity_list_flag_unitduty_name_unitDutyName(
    pool: Extension<Pool>,
    axum::extract::Path((flag, unit_duty_name)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            &format!(
                "SELECT id, name, unit_id, identity_id, creator, create_time::text FROM x_org_identity WHERE {} AND unit_id IN (SELECT id FROM x_org_duty WHERE name = $2) ORDER BY {} LIMIT 10",
                next_where(&created_at_keyset("x_org_identity")),
                created_at_keyset("x_org_identity").order_by(false),
            ),
            &[&flag, &unit_duty_name],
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
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
                ),
                (
                    "identityId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("identity_id")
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
pub async fn identity_list_flag_prev_count(
    pool: Extension<Pool>,
    axum::extract::Path((flag, count_str)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let count: i64 = count_str.parse().unwrap_or(10);
    let rows = if flag == "0" {
        client.query(
            &format!(
                "SELECT id, name, unit_id, identity_id, creator, create_time::text FROM x_org_identity ORDER BY {} LIMIT $1",
                created_at_keyset("x_org_identity").order_by(false)
            ),
            &[&count],
        ).await?
    } else {
        let mut window = client.query(
            &format!(
                "SELECT id, name, unit_id, identity_id, creator, create_time::text FROM x_org_identity WHERE {} ORDER BY {} LIMIT $2",
                created_at_keyset("x_org_identity").predicate(false),
                created_at_keyset("x_org_identity").order_by(true),
            ),
            &[&flag, &count],
        ).await?;
        window.reverse();
        window
    };

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                (
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
                ),
                (
                    "identityId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("identity_id")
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
pub async fn identity_list_flag_next_count(
    pool: Extension<Pool>,
    axum::extract::Path((flag, count_str)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let count: i64 = count_str.parse().unwrap_or(10);
    let rows = if flag == "0" {
        client.query(
            &format!(
                "SELECT id, name, unit_id, identity_id, creator, create_time::text FROM x_org_identity ORDER BY {} LIMIT $1",
                created_at_keyset("x_org_identity").order_by(false)
            ),
            &[&count],
        ).await?
    } else {
        client.query(
            &format!(
                "SELECT id, name, unit_id, identity_id, creator, create_time::text FROM x_org_identity WHERE {} ORDER BY {} LIMIT $2",
                next_where(&created_at_keyset("x_org_identity")),
                created_at_keyset("x_org_identity").order_by(false),
            ),
            &[&flag, &count],
        ).await?
    };

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                (
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
                ),
                (
                    "identityId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("identity_id")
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
pub async fn identity_list_unitduty_name_unitDutyName(
    pool: Extension<Pool>,
    axum::extract::Path(unit_duty_name): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query("SELECT id, name, unit_id, identity_id, creator, create_time::text FROM x_org_identity WHERE unit_id IN (SELECT id FROM x_org_duty WHERE name = $1) ORDER BY create_time DESC", &[&unit_duty_name])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                (
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
                ),
                (
                    "identityId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("identity_id")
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
pub async fn identity_list_unit_unitFlag(
    pool: Extension<Pool>,
    axum::extract::Path(unit_flag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query("SELECT id, name, unit_id, identity_id, creator, create_time::text FROM x_org_identity WHERE unit_id = $1 AND deleted_at IS NULL ORDER BY create_time DESC", &[&unit_flag])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                (
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
                ),
                (
                    "identityId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("identity_id")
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
pub async fn identity_list_person_personFlag(
    pool: Extension<Pool>,
    axum::extract::Path(person_flag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query("SELECT id, name, unit_id, identity_id, creator, create_time::text FROM x_org_identity WHERE person_id = $1 AND deleted_at IS NULL ORDER BY create_time DESC", &[&person_flag])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                (
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
                ),
                (
                    "identityId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("identity_id")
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
pub async fn identity_list_like(
    pool: Extension<Pool>,
    axum::extract::Json(req): axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let name = req.get("name").and_then(|v| v.as_str()).unwrap_or_default();
    let pattern = format!("%{}%", shared::db::escape_like(name));
    let rows = client
        .query("SELECT id, name, unit_id, identity_id, creator, create_time::text FROM x_org_identity WHERE name ILIKE $1 ORDER BY create_time DESC", &[&pattern])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                (
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
                ),
                (
                    "identityId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("identity_id")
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
pub async fn group_list_flag_prev_count(
    pool: Extension<Pool>,
    axum::extract::Path((flag, count_str)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let count: i64 = count_str.parse().unwrap_or(10);
    let rows = if flag == "0" {
        client.query(
            &format!(
                "SELECT id, name, unit_id, type, creator, create_time::text FROM x_org_group ORDER BY {} LIMIT $1",
                created_at_keyset("x_org_group").order_by(false)
            ),
            &[&count],
        ).await?
    } else {
        let mut window = client.query(
            &format!(
                "SELECT id, name, unit_id, type, creator, create_time::text FROM x_org_group WHERE {} ORDER BY {} LIMIT $2",
                created_at_keyset("x_org_group").predicate(false),
                created_at_keyset("x_org_group").order_by(true),
            ),
            &[&flag, &count],
        ).await?;
        window.reverse();
        window
    };

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                (
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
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

#[allow(non_snake_case)]
pub async fn group_list_flag_next_count(
    pool: Extension<Pool>,
    axum::extract::Path((flag, count_str)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let count: i64 = count_str.parse().unwrap_or(10);
    let rows = if flag == "0" {
        client.query(
            &format!(
                "SELECT id, name, unit_id, type, creator, create_time::text FROM x_org_group ORDER BY {} LIMIT $1",
                created_at_keyset("x_org_group").order_by(false)
            ),
            &[&count],
        ).await?
    } else {
        client.query(
            &format!(
                "SELECT id, name, unit_id, type, creator, create_time::text FROM x_org_group WHERE {} ORDER BY {} LIMIT $2",
                next_where(&created_at_keyset("x_org_group")),
                created_at_keyset("x_org_group").order_by(false),
            ),
            &[&flag, &count],
        ).await?
    };

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                (
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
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

#[allow(non_snake_case)]
pub async fn group_list_role_roleFlag(
    pool: Extension<Pool>,
    axum::extract::Path(role_flag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query("SELECT id, name, unit_id, type, creator, create_time::text FROM x_org_group WHERE id IN (SELECT group_id FROM x_org_group_role WHERE role_id = $1) AND deleted_at IS NULL ORDER BY create_time DESC", &[&role_flag])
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
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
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

#[allow(non_snake_case)]
pub async fn group_list_person_personFlag_sup_nested(
    pool: Extension<Pool>,
    axum::extract::Path(person_flag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        // DISTINCT + ORDER BY：PG 要求 ORDER BY 表达式逐字出现在 select list；
        // select 里给 create_time::text 起别名 create_time，ORDER BY 引用别名满足约束——
        // 同时避开「cast 后直连排序词」的守卫禁例；定宽格式字典序=时间序。
        .query("WITH RECURSIVE sup AS (SELECT id, name, unit_id, parent_id FROM x_org_unit WHERE id IN (SELECT unit_id FROM x_org_group WHERE id IN (SELECT group_id FROM x_org_group_member WHERE person_id = $1) AND deleted_at IS NULL) AND deleted_at IS NULL UNION ALL SELECT u.id, u.name, u.unit_id, u.parent_id FROM x_org_unit u JOIN sup s ON u.id = s.parent_id WHERE u.deleted_at IS NULL) SELECT DISTINCT g.id, g.name, g.unit_id, g.type, g.creator, g.create_time::text AS create_time FROM x_org_group g JOIN sup s ON g.unit_id = s.id WHERE g.deleted_at IS NULL ORDER BY create_time DESC", &[&person_flag])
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
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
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

#[allow(non_snake_case)]
pub async fn group_list_person_personFlag_sup_direct(
    pool: Extension<Pool>,
    axum::extract::Path(person_flag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query("SELECT id, name, unit_id, type, creator, create_time::text FROM x_org_group WHERE unit_id IN (SELECT unit_id FROM x_org_group WHERE id IN (SELECT group_id FROM x_org_group_member WHERE person_id = $1) AND deleted_at IS NULL) AND deleted_at IS NULL ORDER BY create_time DESC", &[&person_flag])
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
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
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

#[allow(non_snake_case)]
pub async fn group_list_like(
    pool: Extension<Pool>,
    axum::extract::Json(req): axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let name = req.get("name").and_then(|v| v.as_str()).unwrap_or_default();
    let pattern = format!("%{}%", shared::db::escape_like(name));
    let rows = client
        .query("SELECT id, name, unit_id, type, creator, create_time::text FROM x_org_group WHERE name ILIKE $1 ORDER BY create_time DESC", &[&pattern])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                (
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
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

pub fn router(pool: deadpool_postgres::Pool) -> Router {
    Router::new()
    .route("/organization/assemble/control/export/export/all", get(export_export_all))
    .route("/organization/assemble/control/export/result/flag/{flag}", get(export_result_flag_flag))
    .route("/organization/assemble/control/export/zhengwudingding/person", get(export_zhengwudingding_person))
    .route("/organization/assemble/control/group/list/like", get(group_list_like))
    .route("/organization/assemble/control/group/list/like/mockputtopost", get(group_list_like_mockputtopost))
    .route("/organization/assemble/control/group/list/like/pinyin", get(group_list_like_pinyin))
    .route("/organization/assemble/control/group/list/like/pinyin/mockputtopost", get(group_list_like_pinyin_mockputtopost))
    .route("/organization/assemble/control/group/list/person/{personFlag}/sup/direct", get(group_list_person_personFlag_sup_direct))
    .route("/organization/assemble/control/group/list/person/{personFlag}/sup/nested", get(group_list_person_personFlag_sup_nested))
    .route("/organization/assemble/control/group/list/pinyininitial", get(group_list_pinyininitial))
    .route("/organization/assemble/control/group/list/pinyininitial/mockputtopost", get(group_list_pinyininitial_mockputtopost))
    .route("/organization/assemble/control/group/list/role/{roleFlag}", get(group_list_role_roleFlag))
    .route("/organization/assemble/control/group/list/{flag}/next/{count}", get(group_list_flag_next_count))
    .route("/organization/assemble/control/group/list/{flag}/prev/{count}", get(group_list_flag_prev_count))
    .route("/organization/assemble/control/group/list/{flag}/sub/direct", get(group_list_flag_sub_direct))
    .route("/organization/assemble/control/group/list/{flag}/sub/nested", get(group_list_flag_sub_nested))
    .route("/organization/assemble/control/group/list/{flag}/sup/direct", get(group_list_flag_sup_direct))
    .route("/organization/assemble/control/group/list/{flag}/sup/nested", get(group_list_flag_sup_nested))
    .route("/organization/assemble/control/group/{flag}", get(group_flag))
    .route("/organization/assemble/control/group/{flag}/add/member", get(group_flag_add_member))
    .route("/organization/assemble/control/group/{flag}/add/member/mockputtopost", get(group_flag_add_member_mockputtopost))
    .route("/organization/assemble/control/group/{flag}/delete/member", get(group_flag_delete_member))
    .route("/organization/assemble/control/group/{flag}/delete/member/mockputtopost", get(group_flag_delete_member_mockputtopost))
    .route("/organization/assemble/control/group/{flag}/mockdeletetoget", get(group_flag_mockdeletetoget))
    .route("/organization/assemble/control/group/{flag}/mockputtopost", get(group_flag_mockputtopost))
    .route("/organization/assemble/control/identity/list/like", get(identity_list_like))
    .route("/organization/assemble/control/identity/list/like/mockputtopost", get(identity_list_like_mockputtopost))
    .route("/organization/assemble/control/identity/list/like/pinyin", get(identity_list_like_pinyin))
    .route("/organization/assemble/control/identity/list/like/pinyin/mockputtopost", get(identity_list_like_pinyin_mockputtopost))
    .route("/organization/assemble/control/identity/list/person/{personFlag}", get(identity_list_person_personFlag))
    .route("/organization/assemble/control/identity/list/pinyininitial", get(identity_list_pinyininitial))
    .route("/organization/assemble/control/identity/list/pinyininitial/mockputtopost", get(identity_list_pinyininitial_mockputtopost))
    .route("/organization/assemble/control/identity/list/unit/{unitFlag}", get(identity_list_unit_unitFlag))
    .route("/organization/assemble/control/identity/list/unitduty/name/{unitDutyName}", get(identity_list_unitduty_name_unitDutyName))
    .route("/organization/assemble/control/identity/list/{flag}/next/{count}", get(identity_list_flag_next_count))
    .route("/organization/assemble/control/identity/list/{flag}/prev/{count}", get(identity_list_flag_prev_count))
    .route("/organization/assemble/control/identity/list/{flag}/unitduty/name/{unitDutyName}", get(identity_list_flag_unitduty_name_unitDutyName))
    .route("/organization/assemble/control/identity/{flag}", get(identity_flag))
    .route("/organization/assemble/control/identity/{flag}/mockdeletetoget", get(identity_flag_mockdeletetoget))
    .route("/organization/assemble/control/identity/{flag}/mockputtopost", get(identity_flag_mockputtopost))
    .route("/organization/assemble/control/identity/{flag}/order/before/{followFlag}", get(identity_flag_order_before_followFlag))
    .route("/organization/assemble/control/inputperson/result/flag/{flag}", get(inputperson_result_flag_flag))
    .route("/organization/assemble/control/inputperson/template", get(inputperson_template))
    .route("/organization/assemble/control/inputperson/wipe", get(inputperson_wipe))
    .route("/organization/assemble/control/loginrecord/{stream}", get(loginrecord_stream))
    .route("/organization/assemble/control/permissionsetting/list", get(permissionsetting_list))
    .route("/organization/assemble/control/permissionsetting/{flag}", get(permissionsetting_flag))
    .route("/organization/assemble/control/permissionsetting/{flag}/mockdeletetoget", get(permissionsetting_flag_mockdeletetoget))
    .route("/organization/assemble/control/permissionsetting/{flag}/mockputtopost", get(permissionsetting_flag_mockputtopost))
    .route("/organization/assemble/control/personattribute/list/person/{personFlag}", get(personattribute_list_person_personFlag))
    .route("/organization/assemble/control/personattribute/list/{flag}/next/{count}", get(personattribute_list_flag_next_count))
    .route("/organization/assemble/control/personattribute/list/{flag}/prev/{count}", get(personattribute_list_flag_prev_count))
    .route("/organization/assemble/control/personattribute/{flag}", get(personattribute_flag))
    .route("/organization/assemble/control/personattribute/{flag}/mockdeletetoget", get(personattribute_flag_mockdeletetoget))
    .route("/organization/assemble/control/personattribute/{flag}/mockputtopost", get(personattribute_flag_mockputtopost))
    .route("/organization/assemble/control/personcard/createCode/{cardId}", get(personcard_createCode_cardId))
    .route("/organization/assemble/control/personcard/createQR/{cardId}", get(personcard_createQR_cardId))
    .route("/organization/assemble/control/personcard/listPersonalVCf/{idList}", get(personcard_listPersonalVCf_idList))
    .route("/organization/assemble/control/personcard/listVCf/{idList}", get(personcard_listVCf_idList))
    .route("/organization/assemble/control/personcard/listgrouptypes", get(personcard_listgrouptypes))
    .route("/organization/assemble/control/personcard/listpaging/page/{page}/size/{size}", get(personcard_listpaging_page_page_size_size))
    .route("/organization/assemble/control/personcard/listpaging/page/{page}/size/{size}/mockputtopost", get(personcard_listpaging_page_page_size_size_mockputtopost))
    .route("/organization/assemble/control/personcard/listpagingwithgroup/page/{page}/size/{size}", get(personcard_listpagingwithgroup_page_page_size_size))
    .route("/organization/assemble/control/personcard/listpagingwithgroup/page/{page}/size/{size}/mockputtopost", get(personcard_listpagingwithgroup_page_page_size_size_mockputtopost))
    .route("/organization/assemble/control/personcard/mylist", get(personcard_mylist))
    .route("/organization/assemble/control/personcard/{flag}", get(personcard_flag))
    .route("/organization/assemble/control/personcard/{flag}/mockdeletetoget", get(personcard_flag_mockdeletetoget))
    .route("/organization/assemble/control/role/list/group/{groupFlag}", get(role_list_group_groupFlag))
    .route("/organization/assemble/control/role/list/like", get(role_list_like))
    .route("/organization/assemble/control/role/list/like/mockputtopost", get(role_list_like_mockputtopost))
    .route("/organization/assemble/control/role/list/like/pinyin", get(role_list_like_pinyin))
    .route("/organization/assemble/control/role/list/like/pinyin/mockputtopost", get(role_list_like_pinyin_mockputtopost))
    .route("/organization/assemble/control/role/list/person/{personFlag}", get(role_list_person_personFlag))
    .route("/organization/assemble/control/role/list/pinyininitial", get(role_list_pinyininitial))
    .route("/organization/assemble/control/role/list/pinyininitial/mockputtopost", get(role_list_pinyininitial_mockputtopost))
    .route("/organization/assemble/control/role/list/{flag}/next/{count}", get(organization_assemble_control_role_list_flag_next_count))
    .route("/organization/assemble/control/role/list/{flag}/prev/{count}", get(role_list_flag_prev_count))
    .route("/organization/assemble/control/role/{flag}", get(organization_assemble_control_role_flag))
    .route("/organization/assemble/control/role/{flag}/mockdeletetoget", get(role_flag_mockdeletetoget))
    .route("/organization/assemble/control/role/{flag}/mockputtopost", get(role_flag_mockputtopost))
    .route("/organization/assemble/control/unitattribute/list/unit/{flag}", get(unitattribute_list_unit_flag))
    .route("/organization/assemble/control/unitattribute/list/{flag}/next/{count}", get(unitattribute_list_flag_next_count))
    .route("/organization/assemble/control/unitattribute/list/{flag}/prev/{count}", get(unitattribute_list_flag_prev_count))
    .route("/organization/assemble/control/unitattribute/{flag}", get(unitattribute_flag))
    .route("/organization/assemble/control/unitattribute/{flag}/mockdeletetoget", get(unitattribute_flag_mockdeletetoget))
    .route("/organization/assemble/control/unitattribute/{flag}/mockputtopost", get(unitattribute_flag_mockputtopost))
    .route("/organization/assemble/control/unitduty/distinct/name", get(unitduty_distinct_name))
    .route("/organization/assemble/control/unitduty/distinct/name/like/{key}", get(unitduty_distinct_name_like_key))
    .route("/organization/assemble/control/unitduty/list/identity/{identityFlag}", get(unitduty_list_identity_identityFlag))
    .route("/organization/assemble/control/unitduty/list/like", get(unitduty_list_like))
    .route("/organization/assemble/control/unitduty/list/name/{name}", get(unitduty_list_name_name))
    .route("/organization/assemble/control/unitduty/list/unit/{unitFlag}", get(unitduty_list_unit_unitFlag))
    .route("/organization/assemble/control/unitduty/list/{flag}/next/{count}", get(unitduty_list_flag_next_count))
    .route("/organization/assemble/control/unitduty/list/{flag}/prev/{count}", get(unitduty_list_flag_prev_count))
    .route("/organization/assemble/control/unitduty/update/member", get(unitduty_update_member))
    .route("/organization/assemble/control/unitduty/{flag}", get(unitduty_flag))
    .route("/organization/assemble/control/unitduty/{flag}/mockdeletetoget", get(unitduty_flag_mockdeletetoget))
    .route("/organization/assemble/control/unitduty/{flag}/mockputtopost", get(unitduty_flag_mockputtopost))
    .route("/organization/assemble/control/unit/list/{flag}/next/{count}", get(organization_assemble_control_unit_list_flag_next_count))
    .route("/organization/assemble/control/unit/list/{flag}/sub/nested", get(organization_assemble_control_unit_list_flag_sub_nested))
    .route("/organization/assemble/control/unit/list/{flag}/sup/nested", get(organization_assemble_control_unit_list_flag_sup_nested))
    .route("/organization/assemble/control/unit/list/{flag}/sup/nested/type/{type}", get(organization_assemble_control_unit_list_flag_sup_nested_type_type))
    .route("/organization/assemble/control/unit/{flag}", get(organization_assemble_control_unit_flag))
    .route("/organization/assemble/control/person/list/like", post(organization_assemble_control_person_list_like))
    .route("/identity/{id}", get(identity_id))
    .route("/organization/assemble/control/group/{flag}/delete/member", delete(group_flag_delete_member))
    .route("/organization/assemble/control/group/{flag}/delete/member/mockputtopost", delete(group_flag_delete_member_mockputtopost))
    .route("/organization/assemble/control/group/{flag}/mockdeletetoget", delete(group_flag_mockdeletetoget))
    .route("/organization/assemble/control/identity/{flag}/mockdeletetoget", delete(identity_flag_mockdeletetoget))
    .route("/organization/assemble/control/permissionsetting/{flag}/mockdeletetoget", delete(permissionsetting_flag_mockdeletetoget))
    .route("/organization/assemble/control/personattribute/{flag}/mockdeletetoget", delete(personattribute_flag_mockdeletetoget))
    .route("/organization/assemble/control/personcard/{flag}/mockdeletetoget", delete(personcard_flag_mockdeletetoget))
    .route("/organization/assemble/control/role/{flag}/mockdeletetoget", delete(role_flag_mockdeletetoget))
    .route("/organization/assemble/control/unitattribute/{flag}/mockdeletetoget", delete(unitattribute_flag_mockdeletetoget))
    .route("/organization/assemble/control/unitduty/{flag}/mockdeletetoget", delete(unitduty_flag_mockdeletetoget))
    // PUT 走真实现 duty_update_member（读 unitDuty.name + identityList，admin 门禁）；
    // 桩 unitduty_update_member 仅保留给 GET（列挙全职务，无写语义）。
    .route("/organization/assemble/control/unitduty/update/member", put(u2_org::duty_update_member))
    .merge(u2_router::router())
    .layer(Extension(pool))
}

#[cfg(test)]
#[allow(clippy::module_inception)]
mod tests;
#[cfg(test)]
mod tests_generated;
#[cfg(test)]
mod tests_u2;
