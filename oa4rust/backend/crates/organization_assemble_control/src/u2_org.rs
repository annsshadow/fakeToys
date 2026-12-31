// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::u2_helpers::*;
use crate::dto::org_person_brief_row::OrgPersonBriefRow;
use axum::{
    Json,
    extract::{Extension, Path},
};
use deadpool_postgres::Pool;
use serde_json::Value;
use shared::{error::AppError, response::ActionResult};

fn unit_row_json(row: &deadpool_postgres::tokio_postgres::Row) -> Value {
    entity_row_json(row, UNIT_EXTRA)
}

#[allow(non_snake_case)]
pub async fn unit_create(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(body): Json<Value>,
) -> HandlerResult {
    require_admin(&pool, &session).await?;
    let client = client_of(&pool).await?;
    let name = normalize_key(opt(&body, &["name"]).unwrap_or_default());
    if name.is_empty() {
        return Err(AppError::BadRequest("name is required".to_string()));
    }
    let parent_flag = opt(&body, &["parentId", "superior"])
        .unwrap_or_default()
        .to_string();
    let parent_id = if parent_flag.is_empty() {
        String::new()
    } else {
        match resolve_generic_id(&client, UNIT_TABLE, &parent_flag).await? {
            Some(id) => id,
            None => return Err(AppError::BadRequest("parent unit not found".to_string())),
        }
    };
    if normalized_name_dup(&client, UNIT_TABLE, "parent_id", &parent_id, &name).await? {
        return err("unit already exists");
    }
    let unit_type = opt(&body, &["type"]).unwrap_or_default().to_string();
    let sort = shared::input_validation::json_i32_field(&body, "sort")
        .map_err(|e| AppError::BadRequest(e.to_string()))?
        .unwrap_or_default();
    let creator = session.person_unique.clone();
    let id = uuid::Uuid::new_v4().to_string();
    client
        .execute(
            "INSERT INTO x_org_unit (id, name, parent_id, level, sort, type, creator)
             VALUES ($1, $2, NULLIF($3,''),
                     COALESCE((SELECT level + 1 FROM x_org_unit WHERE id = NULLIF($3,'')), 0),
                     $4::int, NULLIF($5,''), $6)",
            &[&id, &name, &parent_id, &sort, &unit_type, &creator],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    ok(Value::Object(
        vec![
            ("id".to_string(), Value::String(id)),
            ("name".to_string(), Value::String(name)),
        ]
        .into_iter()
        .collect(),
    ))
}

#[allow(non_snake_case)]
pub async fn unit_edit(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(flag): Path<String>,
    Json(body): Json<Value>,
) -> HandlerResult {
    require_admin(&pool, &session).await?;
    let client = client_of(&pool).await?;
    let Some(uid) = resolve_generic_id(&client, UNIT_TABLE, &flag).await? else {
        return err("unit not found");
    };
    let name = normalize_key(opt(&body, &["name"]).unwrap_or_default());
    let unit_type = opt(&body, &["type"]).unwrap_or_default().to_string();
    let pinyin = opt(&body, &["pinyinInitial"])
        .unwrap_or_default()
        .to_string();
    let sort = match shared::input_validation::json_i32_field(&body, "sort")
        .map_err(|e| AppError::BadRequest(e.to_string()))?
    {
        Some(v) => v.to_string(),
        None => String::new(),
    };
    let updated = client
        .execute(
            "UPDATE x_org_unit SET
                name = CASE WHEN $2 = '' THEN name ELSE $2 END,
                type = CASE WHEN $3 = '' THEN type ELSE NULLIF($3, '') END,
                pinyin_initial = CASE WHEN $4 = '' THEN pinyin_initial ELSE $4 END,
                sort = CASE WHEN $5 = '' THEN sort ELSE $5::int END
             WHERE id = $1 AND deleted_at IS NULL",
            &[&uid, &name, &unit_type, &pinyin, &sort],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if updated == 0 {
        return err("unit not updated");
    }
    ok(Value::Object(
        vec![
            ("id".to_string(), Value::String(uid)),
            ("value".to_string(), Value::Bool(true)),
        ]
        .into_iter()
        .collect(),
    ))
}

#[allow(non_snake_case)]
pub async fn unit_mock_put_to_post(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(flag): Path<String>,
    Json(body): Json<Value>,
) -> HandlerResult {
    unit_edit(pool, session, Path(flag), Json(body)).await
}

#[allow(non_snake_case)]
pub async fn unit_delete(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(flag): Path<String>,
) -> HandlerResult {
    require_admin(&pool, &session).await?;
    let client = client_of(&pool).await?;
    match soft_delete_generic(&client, UNIT_TABLE, &flag).await? {
        Some(id) => ok(Value::Object(
            vec![("id".to_string(), Value::String(id))]
                .into_iter()
                .collect(),
        )),
        None => err("unit not found"),
    }
}

#[allow(non_snake_case)]
pub async fn unit_mock_delete_to_get(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(flag): Path<String>,
) -> HandlerResult {
    unit_delete(pool, session, Path(flag)).await
}

async fn top_units(pool: &Pool, unit_type: Option<&str>, legacy_bare: bool) -> HandlerResult {
    let client = client_of(pool).await?;
    let rows = match unit_type {
        Some(t) => {
            client
                .query(
                    "SELECT id, name, parent_id, level, sort, creator, create_time::text FROM x_org_unit WHERE parent_id IS NULL AND deleted_at IS NULL AND type = $1 ORDER BY sort ASC, create_time DESC",
                    &[&t.to_string()],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        }
        None => {
            client
                .query(
                    "SELECT id, name, parent_id, level, sort, creator, create_time::text FROM x_org_unit WHERE parent_id IS NULL AND deleted_at IS NULL ORDER BY sort ASC, create_time DESC",
                    &[],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        }
    };
    if legacy_bare {
        list_ok_legacy(rows.iter().map(unit_row_json).collect())
    } else {
        list_ok(rows.iter().map(unit_row_json).collect())
    }
}

#[allow(non_snake_case)]
pub async fn unit_get_root(pool: Extension<Pool>) -> HandlerResult {
    top_units(&pool, None, false).await
}

#[allow(non_snake_case)]
pub async fn unit_list_top_root(pool: Extension<Pool>) -> HandlerResult {
    top_units(&pool, None, true).await
}

#[allow(non_snake_case)]
pub async fn unit_list_top_with_type(
    pool: Extension<Pool>,
    Path(unit_type): Path<String>,
) -> HandlerResult {
    top_units(&pool, Some(&unit_type), true).await
}

#[allow(non_snake_case)]
pub async fn unit_control_top(pool: Extension<Pool>) -> HandlerResult {
    top_units(&pool, None, true).await
}

#[allow(non_snake_case)]
pub async fn unit_list_types(pool: Extension<Pool>) -> HandlerResult {
    let client = client_of(&pool).await?;
    let rows = client
        .query(
            "SELECT DISTINCT type FROM x_org_unit WHERE type IS NOT NULL AND type <> '' AND deleted_at IS NULL ORDER BY type",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows
        .iter()
        .filter_map(|r| r.try_get::<_, Option<String>>(0).ok().flatten())
        .map(Value::String)
        .collect();
    list_ok(data)
}

#[allow(non_snake_case)]
pub async fn unit_list_prev(
    pool: Extension<Pool>,
    Path((flag, count)): Path<(String, i64)>,
) -> HandlerResult {
    let client = client_of(&pool).await?;
    // LIMIT 参数 PG 定 int8：String 绑定 WrongType 客户端 500（O10 实证）——保留 i64。
    let limit = count.clamp(1, MAX_BATCH_IDS as i64);
    let rows = if flag == "0" || flag == "(0)" {
        client
            .query(
                "SELECT id, name, parent_id, level, sort, creator, create_time::text FROM x_org_unit WHERE parent_id IS NULL AND deleted_at IS NULL ORDER BY sort ASC, create_time ASC LIMIT $1",
                &[&limit],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
    } else {
        client
            .query(
                "SELECT id, name, parent_id, level, sort, creator, create_time::text FROM x_org_unit WHERE parent_id = $1 AND deleted_at IS NULL ORDER BY sort ASC, create_time ASC LIMIT $2",
                &[&flag, &limit],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
    };
    list_ok(rows.iter().map(unit_row_json).collect())
}

#[allow(non_snake_case)]
pub async fn unit_list_sub_direct(
    pool: Extension<Pool>,
    Path(flag): Path<String>,
) -> HandlerResult {
    let client = client_of(&pool).await?;
    let rows = client
        .query(
            "SELECT id, name, parent_id, level, sort, creator, create_time::text FROM x_org_unit WHERE parent_id = $1 AND deleted_at IS NULL ORDER BY sort ASC, create_time DESC LIMIT 100",
            &[&flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    list_ok(rows.iter().map(unit_row_json).collect())
}

#[allow(non_snake_case)]
pub async fn unit_list_sub_direct_with_type(
    pool: Extension<Pool>,
    Path((flag, unit_type)): Path<(String, String)>,
) -> HandlerResult {
    let client = client_of(&pool).await?;
    let rows = client
        .query(
            "SELECT id, name, parent_id, level, sort, creator, create_time::text FROM x_org_unit WHERE parent_id = $1 AND type = $2 AND deleted_at IS NULL ORDER BY sort ASC, create_time DESC LIMIT 100",
            &[&flag, &unit_type],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    list_ok(rows.iter().map(unit_row_json).collect())
}

async fn identity_unit_id(
    client: &deadpool_postgres::Client,
    identity_flag: &str,
) -> Result<Option<String>, AppError> {
    let row = client
        .query_opt(
            "SELECT unit_id FROM x_org_identity WHERE (id = $1 OR name = $1) AND deleted_at IS NULL",
            &[&identity_flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(row.and_then(|r| r.try_get::<_, Option<String>>(0).ok().flatten()))
}

const ANCESTOR_CTE: &str = "WITH RECURSIVE chain(id, depth) AS (
    SELECT id, 0 FROM x_org_unit WHERE id = $1 AND deleted_at IS NULL
    UNION ALL
    SELECT u.id, c.depth + 1 FROM x_org_unit u JOIN chain c ON u.parent_id = c.id WHERE c.depth < 32
)";

#[allow(non_snake_case)]
pub async fn unit_get_with_identity_level(
    pool: Extension<Pool>,
    Path((identity_flag, level)): Path<(String, i32)>,
) -> HandlerResult {
    let client = client_of(&pool).await?;
    let Some(unit_id) = identity_unit_id(&client, &identity_flag).await? else {
        return err("identity not found");
    };
    let level_str = level.to_string();
    let sql = format!(
        "{ANCESTOR_CTE}
         SELECT u.id, u.name, u.parent_id, u.level, u.sort, u.creator, u.create_time::text
           FROM x_org_unit u JOIN chain c ON c.id = u.id
          WHERE u.level = $2::int ORDER BY c.depth ASC LIMIT 1"
    );
    match client
        .query_opt(&sql, &[&unit_id, &level_str])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
    {
        Some(row) => ok(unit_row_json(&row)),
        None => err("unit with level not found"),
    }
}

#[allow(non_snake_case)]
pub async fn unit_get_with_identity_type(
    pool: Extension<Pool>,
    Path((identity_flag, unit_type)): Path<(String, String)>,
) -> HandlerResult {
    let client = client_of(&pool).await?;
    let Some(unit_id) = identity_unit_id(&client, &identity_flag).await? else {
        return err("identity not found");
    };
    let sql = format!(
        "{ANCESTOR_CTE}
         SELECT u.id, u.name, u.parent_id, u.level, u.sort, u.creator, u.create_time::text
           FROM x_org_unit u JOIN chain c ON c.id = u.id
          WHERE u.type = $2 ORDER BY c.depth ASC"
    );
    let rows = client
        .query(&sql, &[&unit_id, &unit_type])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    list_ok(rows.iter().map(unit_row_json).collect())
}

#[allow(non_snake_case)]
pub async fn unit_get_sup_direct(pool: Extension<Pool>, Path(flag): Path<String>) -> HandlerResult {
    let client = client_of(&pool).await?;
    let row = client
        .query_opt(
            "SELECT u2.id, u2.name, u2.parent_id, u2.level, u2.sort, u2.creator, u2.create_time::text
               FROM x_org_unit u1 JOIN x_org_unit u2 ON u2.id = u1.parent_id
              WHERE u1.id = $1 AND u1.deleted_at IS NULL AND u2.deleted_at IS NULL",
            &[&flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => ok(unit_row_json(&row)),
        None => err("superior unit not found"),
    }
}

async fn units_by_flags(pool: &Pool, flags: &[String]) -> HandlerResult {
    check_batch_len(flags.len())?;
    let client = client_of(pool).await?;
    // Single query instead of 2N serial round-trips: the old loop ran, per flag,
    // a resolve_generic_id (SELECT id WHERE id/name) plus a full-row fetch by id —
    // both against x_org_unit. Fetch every flagged unit at once, then assemble in
    // flag order so duplicates (same flag repeated) are preserved. More robust
    // than the old query_opt resolve, which 500s when a name matches >1 row.
    let rows = client
        .query(
            "SELECT id, name, parent_id, level, sort, creator, create_time::text FROM x_org_unit WHERE (id = ANY($1) OR name = ANY($1)) AND deleted_at IS NULL",
            &[&flags],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    use std::collections::HashMap;
    type Row = deadpool_postgres::tokio_postgres::Row;
    let mut by_id: HashMap<&str, &Row> = HashMap::new();
    let mut by_name: HashMap<&str, &Row> = HashMap::new();
    for row in &rows {
        if let Some(id) = row.get::<_, Option<&str>>("id") {
            by_id.entry(id).or_insert(row);
        }
        if let Some(name) = row.get::<_, Option<&str>>("name") {
            by_name.entry(name).or_insert(row);
        }
    }
    let mut data = Vec::new();
    for f in flags {
        if let Some(&row) = by_id.get(f.as_str()).or_else(|| by_name.get(f.as_str())) {
            data.push(unit_row_json(row));
        }
    }
    list_ok_legacy(data)
}

#[allow(non_snake_case)]
pub async fn unit_list_by_body(pool: Extension<Pool>, Json(body): Json<Value>) -> HandlerResult {
    let flags = json_str_list(&body, &["unitList"]);
    if flags.is_empty() {
        return generic_list_all(&pool, UNIT_TABLE, UNIT_EXTRA).await;
    }
    units_by_flags(&pool, &flags).await
}

#[allow(non_snake_case)]
pub async fn unit_list_controller(pool: Extension<Pool>, Json(body): Json<Value>) -> HandlerResult {
    let flags = json_str_list(&body, &["unitList", "controllerList"]);
    if flags.is_empty() {
        return generic_list_all(&pool, UNIT_TABLE, UNIT_EXTRA).await;
    }
    units_by_flags(&pool, &flags).await
}

#[allow(non_snake_case)]
pub async fn unit_list_with_unit_type(
    pool: Extension<Pool>,
    Json(body): Json<Value>,
) -> HandlerResult {
    let client = client_of(&pool).await?;
    let unit_type = opt(&body, &["type"])
        .filter(|v| !v.trim().is_empty())
        .ok_or_else(|| AppError::BadRequest("type is required".to_string()))?
        .to_string();
    let flags = json_str_list(&body, &["unitList"]);
    check_batch_len(flags.len())?;
    let rows = if flags.is_empty() {
        client
            .query(
                "SELECT id, name, parent_id, level, sort, creator, create_time::text FROM x_org_unit WHERE type = $1 AND deleted_at IS NULL ORDER BY sort ASC",
                &[&unit_type],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
    } else {
        // Single query instead of per-flag resolve_generic_id (N+1): filter the
        // typed units directly by (id or name) in the flag batch. Equivalent to
        // the old resolve-then-id=ANY path, and robust to a name that matches
        // multiple units (query_opt in resolve_generic_id would 500 on that).
        client
            .query(
                "SELECT id, name, parent_id, level, sort, creator, create_time::text FROM x_org_unit WHERE type = $1 AND (id = ANY($2) OR name = ANY($2)) AND deleted_at IS NULL ORDER BY sort ASC",
                &[&unit_type, &flags],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
    };
    list_ok(rows.iter().map(unit_row_json).collect())
}

#[allow(non_snake_case)]
pub async fn unit_list_pinyininitial(
    pool: Extension<Pool>,
    Json(body): Json<Value>,
) -> HandlerResult {
    let initials = initials_from_body(&body);
    generic_pinyininitial_filter(&pool, UNIT_TABLE, &initials, UNIT_EXTRA, true).await
}

#[allow(non_snake_case)]
pub async fn unit_list_like(pool: Extension<Pool>, Json(body): Json<Value>) -> HandlerResult {
    let key = opt(&body, &["key", "name"]).unwrap_or_default();
    generic_like_search(&pool, UNIT_TABLE, key, false, UNIT_EXTRA, true).await
}

#[allow(non_snake_case)]
pub async fn unit_list_like_pinyin(
    pool: Extension<Pool>,
    Json(body): Json<Value>,
) -> HandlerResult {
    let key = opt(&body, &["key"]).unwrap_or_default();
    generic_like_search(&pool, UNIT_TABLE, key, true, UNIT_EXTRA, true).await
}

// 鈹€鈹€ identity 鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€

#[allow(non_snake_case)]
pub async fn identity_create(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(body): Json<Value>,
) -> HandlerResult {
    require_admin(&pool, &session).await?;
    let client = client_of(&pool).await?;
    let name = normalize_key(opt(&body, &["name"]).unwrap_or_default());
    if name.is_empty() {
        return Err(AppError::BadRequest("name is required".to_string()));
    }
    let unit_flag = opt(&body, &["unitId"]).unwrap_or_default().to_string();
    let unit_id = if unit_flag.is_empty() {
        String::new()
    } else {
        resolve_generic_id(&client, UNIT_TABLE, &unit_flag)
            .await?
            .ok_or_else(|| AppError::BadRequest("unit not found".to_string()))?
    };
    if normalized_name_dup(&client, IDENTITY_TABLE, "unit_id", &unit_id, &name).await? {
        return err("identity already exists");
    }
    let person_flag = opt(&body, &["personId", "person"])
        .unwrap_or_default()
        .to_string();
    let person_id = if person_flag.is_empty() {
        String::new()
    } else {
        super::u2_person::resolve_person_id(&client, &person_flag)
            .await?
            .ok_or_else(|| AppError::BadRequest("person not found".to_string()))?
    };
    let creator = session.person_unique.clone();
    let id = uuid::Uuid::new_v4().to_string();
    client
        .execute(
            "INSERT INTO x_org_identity (id, name, unit_id, person_id, creator) VALUES ($1, $2, NULLIF($3,''), NULLIF($4,''), $5)",
            &[&id, &name, &unit_id, &person_id, &creator],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    ok(Value::Object(
        vec![
            ("id".to_string(), Value::String(id)),
            ("name".to_string(), Value::String(name)),
        ]
        .into_iter()
        .collect(),
    ))
}

#[allow(non_snake_case)]
pub async fn identity_edit(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(flag): Path<String>,
    Json(body): Json<Value>,
) -> HandlerResult {
    require_admin(&pool, &session).await?;
    let client = client_of(&pool).await?;
    let Some(iid) = resolve_generic_id(&client, IDENTITY_TABLE, &flag).await? else {
        return err("identity not found");
    };
    let name = normalize_key(opt(&body, &["name"]).unwrap_or_default());
    let unit_id = opt(&body, &["unitId"]).unwrap_or_default().to_string();
    let updated = client
        .execute(
            "UPDATE x_org_identity SET
                name = CASE WHEN $2 = '' THEN name ELSE $2 END,
                unit_id = CASE WHEN $3 = '' THEN unit_id ELSE NULLIF($3, '') END
             WHERE id = $1 AND deleted_at IS NULL",
            &[&iid, &name, &unit_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if updated == 0 {
        return err("identity not updated");
    }
    ok(Value::Object(
        vec![
            ("id".to_string(), Value::String(iid)),
            ("value".to_string(), Value::Bool(true)),
        ]
        .into_iter()
        .collect(),
    ))
}

#[allow(non_snake_case)]
pub async fn identity_mock_put_to_post(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(flag): Path<String>,
    Json(body): Json<Value>,
) -> HandlerResult {
    identity_edit(pool, session, Path(flag), Json(body)).await
}

#[allow(non_snake_case)]
pub async fn identity_delete(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(flag): Path<String>,
) -> HandlerResult {
    require_admin(&pool, &session).await?;
    let client = client_of(&pool).await?;
    match soft_delete_generic(&client, IDENTITY_TABLE, &flag).await? {
        Some(id) => ok(Value::Object(
            vec![("id".to_string(), Value::String(id))]
                .into_iter()
                .collect(),
        )),
        None => err("identity not found"),
    }
}

#[allow(non_snake_case)]
pub async fn identity_list_like(pool: Extension<Pool>, Json(body): Json<Value>) -> HandlerResult {
    let key = opt(&body, &["key", "name"]).unwrap_or_default();
    generic_like_search(&pool, IDENTITY_TABLE, key, false, IDENTITY_EXTRA, false).await
}

#[allow(non_snake_case)]
pub async fn identity_list_like_pinyin(
    pool: Extension<Pool>,
    Json(body): Json<Value>,
) -> HandlerResult {
    let key = opt(&body, &["key"]).unwrap_or_default();
    generic_like_search(&pool, IDENTITY_TABLE, key, true, IDENTITY_EXTRA, false).await
}

#[allow(non_snake_case)]
pub async fn identity_list_pinyininitial(
    pool: Extension<Pool>,
    Json(body): Json<Value>,
) -> HandlerResult {
    let initials = initials_from_body(&body);
    generic_pinyininitial_filter(&pool, IDENTITY_TABLE, &initials, IDENTITY_EXTRA, false).await
}

// 鈹€鈹€ group 鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€

#[allow(non_snake_case)]
pub async fn group_create(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(body): Json<Value>,
) -> HandlerResult {
    require_admin(&pool, &session).await?;
    let client = client_of(&pool).await?;
    let name = normalize_key(opt(&body, &["name"]).unwrap_or_default());
    if name.is_empty() {
        return Err(AppError::BadRequest("name is required".to_string()));
    }
    let unit_flag = opt(&body, &["unitId"]).unwrap_or_default().to_string();
    let unit_id = if unit_flag.is_empty() {
        String::new()
    } else {
        resolve_generic_id(&client, UNIT_TABLE, &unit_flag)
            .await?
            .ok_or_else(|| AppError::BadRequest("unit not found".to_string()))?
    };
    if normalized_name_dup(&client, GROUP_TABLE, "unit_id", &unit_id, &name).await? {
        return err("group already exists");
    }
    let group_type = opt(&body, &["type", "groupType"])
        .unwrap_or_default()
        .to_string();
    let description = opt(&body, &["description"]).unwrap_or_default().to_string();
    let creator = session.person_unique.clone();
    let id = uuid::Uuid::new_v4().to_string();
    client
        .execute(
            "INSERT INTO x_org_group (id, name, unit_id, type, description, creator) VALUES ($1, $2, NULLIF($3,''), NULLIF($4,''), $5, $6)",
            &[&id, &name, &unit_id, &group_type, &description, &creator],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    ok(Value::Object(
        vec![
            ("id".to_string(), Value::String(id)),
            ("name".to_string(), Value::String(name)),
        ]
        .into_iter()
        .collect(),
    ))
}

#[allow(non_snake_case)]
pub async fn group_edit(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(flag): Path<String>,
    Json(body): Json<Value>,
) -> HandlerResult {
    require_admin(&pool, &session).await?;
    let client = client_of(&pool).await?;
    let Some(gid) = resolve_generic_id(&client, GROUP_TABLE, &flag).await? else {
        return err("group not found");
    };
    let name = normalize_key(opt(&body, &["name"]).unwrap_or_default());
    let group_type = opt(&body, &["type"]).unwrap_or_default().to_string();
    let description = opt(&body, &["description"]).unwrap_or_default().to_string();
    let updated = client
        .execute(
            "UPDATE x_org_group SET
                name = CASE WHEN $2 = '' THEN name ELSE $2 END,
                type = CASE WHEN $3 = '' THEN type ELSE NULLIF($3, '') END,
                description = CASE WHEN $4 = '' THEN description ELSE $4 END
             WHERE id = $1 AND deleted_at IS NULL",
            &[&gid, &name, &group_type, &description],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if updated == 0 {
        return err("group not updated");
    }
    ok(Value::Object(
        vec![
            ("id".to_string(), Value::String(gid)),
            ("value".to_string(), Value::Bool(true)),
        ]
        .into_iter()
        .collect(),
    ))
}

#[allow(non_snake_case)]
pub async fn group_mock_put_to_post(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(flag): Path<String>,
    Json(body): Json<Value>,
) -> HandlerResult {
    group_edit(pool, session, Path(flag), Json(body)).await
}

#[allow(non_snake_case)]
pub async fn group_delete(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(flag): Path<String>,
) -> HandlerResult {
    require_admin(&pool, &session).await?;
    // 软删群组 + 级联清成员/角色三写必须原子：中途失败留孤儿成员/角色。
    let mut client = client_of(&pool).await?;
    let tx = client.transaction().await?;
    let find_sql =
        format!("SELECT id FROM {GROUP_TABLE} WHERE (id = $1 OR name = $1) AND deleted_at IS NULL");
    let Some(gid) = tx
        .query_opt(&find_sql, &[&flag])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .map(|r| r.get::<_, String>(0))
    else {
        tx.commit().await?;
        return err("group not found");
    };
    let del_sql =
        format!("UPDATE {GROUP_TABLE} SET deleted_at = NOW() WHERE id = $1 AND deleted_at IS NULL");
    tx.execute(&del_sql, &[&gid])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    tx.execute(
        "DELETE FROM x_org_group_member WHERE group_id = $1",
        &[&gid],
    )
    .await
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    tx.execute("DELETE FROM x_org_group_role WHERE group_id = $1", &[&gid])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    tx.commit().await?;
    ok(Value::Object(
        vec![("id".to_string(), Value::String(gid))]
            .into_iter()
            .collect(),
    ))
}

#[allow(non_snake_case)]
pub async fn group_add_member(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(flag): Path<String>,
    Json(body): Json<Value>,
) -> HandlerResult {
    require_admin(&pool, &session).await?;
    let client = client_of(&pool).await?;
    let Some(gid) = resolve_generic_id(&client, GROUP_TABLE, &flag).await? else {
        return err("group not found");
    };
    // 三个字面量各自调用（非变量键循环）：键名显式可见，静态契约审计可解析。
    let mut members = json_str_list(&body, &["personList"]);
    members.extend(json_str_list(&body, &["identityList"]));
    members.extend(json_str_list(&body, &["unitList"]));
    check_batch_len(members.len())?;
    let mut added: i64 = 0;
    for m in &members {
        let pid = match super::u2_person::resolve_person_id(&client, m).await? {
            Some(p) => p,
            None => m.clone(),
        };
        added += client
            .execute(
                "INSERT INTO x_org_group_member (group_id, person_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
                &[&gid, &pid],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))? as i64;
    }
    ok(Value::Object(
        vec![
            ("id".to_string(), Value::String(gid)),
            ("added".to_string(), Value::Number(added.into())),
        ]
        .into_iter()
        .collect(),
    ))
}

#[allow(non_snake_case)]
pub async fn group_add_member_mock_put_to_post(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(flag): Path<String>,
    Json(body): Json<Value>,
) -> HandlerResult {
    group_add_member(pool, session, Path(flag), Json(body)).await
}

#[allow(non_snake_case)]
pub async fn group_delete_member(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(flag): Path<String>,
    Json(body): Json<Value>,
) -> HandlerResult {
    require_admin(&pool, &session).await?;
    let client = client_of(&pool).await?;
    let Some(gid) = resolve_generic_id(&client, GROUP_TABLE, &flag).await? else {
        return err("group not found");
    };
    // 三个字面量各自调用（非变量键循环）：键名显式可见，静态契约审计可解析。
    let mut members = json_str_list(&body, &["personList"]);
    members.extend(json_str_list(&body, &["identityList"]));
    members.extend(json_str_list(&body, &["unitList"]));
    check_batch_len(members.len())?;
    let mut removed: i64 = 0;
    for m in &members {
        removed += client
            .execute(
                "DELETE FROM x_org_group_member WHERE group_id = $1 AND person_id = $2",
                &[&gid, m],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
            as i64;
    }
    ok(Value::Object(
        vec![
            ("id".to_string(), Value::String(gid)),
            ("removed".to_string(), Value::Number(removed.into())),
        ]
        .into_iter()
        .collect(),
    ))
}

#[allow(non_snake_case)]
pub async fn group_delete_member_mock_put_to_post(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(flag): Path<String>,
    Json(body): Json<Value>,
) -> HandlerResult {
    group_delete_member(pool, session, Path(flag), Json(body)).await
}

#[allow(non_snake_case)]
pub async fn group_list_like(pool: Extension<Pool>, Json(body): Json<Value>) -> HandlerResult {
    let key = opt(&body, &["key", "name"]).unwrap_or_default();
    generic_like_search(&pool, GROUP_TABLE, key, false, GROUP_EXTRA, false).await
}

#[allow(non_snake_case)]
pub async fn group_list_like_pinyin(
    pool: Extension<Pool>,
    Json(body): Json<Value>,
) -> HandlerResult {
    let key = opt(&body, &["key"]).unwrap_or_default();
    generic_like_search(&pool, GROUP_TABLE, key, true, GROUP_EXTRA, false).await
}

#[allow(non_snake_case)]
pub async fn group_list_pinyininitial(
    pool: Extension<Pool>,
    Json(body): Json<Value>,
) -> HandlerResult {
    let initials = initials_from_body(&body);
    generic_pinyininitial_filter(&pool, GROUP_TABLE, &initials, GROUP_EXTRA, false).await
}

// 鈹€鈹€ role 鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€

#[allow(non_snake_case)]
pub async fn role_create(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(body): Json<Value>,
) -> HandlerResult {
    require_admin(&pool, &session).await?;
    let client = client_of(&pool).await?;
    let name = normalize_key(opt(&body, &["name"]).unwrap_or_default());
    if name.is_empty() {
        return Err(AppError::BadRequest("name is required".to_string()));
    }
    if normalized_name_dup(&client, ROLE_TABLE, "creator", "", &name).await? {
        return err("role already exists");
    }
    let description = opt(&body, &["description"]).unwrap_or_default().to_string();
    let creator = session.person_unique.clone();
    let id = uuid::Uuid::new_v4().to_string();
    client
        .execute(
            "INSERT INTO x_org_role (id, name, description, creator) VALUES ($1, $2, $3, $4)",
            &[&id, &name, &description, &creator],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    ok(Value::Object(
        vec![
            ("id".to_string(), Value::String(id)),
            ("name".to_string(), Value::String(name)),
        ]
        .into_iter()
        .collect(),
    ))
}

#[allow(non_snake_case)]
pub async fn role_edit(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(flag): Path<String>,
    Json(body): Json<Value>,
) -> HandlerResult {
    require_admin(&pool, &session).await?;
    let client = client_of(&pool).await?;
    let Some(rid) = resolve_generic_id(&client, ROLE_TABLE, &flag).await? else {
        return err("role not found");
    };
    let name = normalize_key(opt(&body, &["name"]).unwrap_or_default());
    let description = opt(&body, &["description"]).unwrap_or_default().to_string();
    let updated = client
        .execute(
            "UPDATE x_org_role SET
                name = CASE WHEN $2 = '' THEN name ELSE $2 END,
                description = CASE WHEN $3 = '' THEN description ELSE $3 END
             WHERE id = $1 AND deleted_at IS NULL",
            &[&rid, &name, &description],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if updated == 0 {
        return err("role not updated");
    }
    ok(Value::Object(
        vec![
            ("id".to_string(), Value::String(rid)),
            ("value".to_string(), Value::Bool(true)),
        ]
        .into_iter()
        .collect(),
    ))
}

#[allow(non_snake_case)]
pub async fn role_mock_put_to_post(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(flag): Path<String>,
    Json(body): Json<Value>,
) -> HandlerResult {
    role_edit(pool, session, Path(flag), Json(body)).await
}

#[allow(non_snake_case)]
pub async fn role_delete(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(flag): Path<String>,
) -> HandlerResult {
    require_admin(&pool, &session).await?;
    // 软删角色 + 清授权两写必须原子：中途失败留「已删角色仍在授权表生效」的权限残留。
    let mut client = client_of(&pool).await?;
    let tx = client.transaction().await?;
    let find_sql =
        format!("SELECT id FROM {ROLE_TABLE} WHERE (id = $1 OR name = $1) AND deleted_at IS NULL");
    let Some(rid) = tx
        .query_opt(&find_sql, &[&flag])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .map(|r| r.get::<_, String>(0))
    else {
        tx.commit().await?;
        return err("role not found");
    };
    let del_sql =
        format!("UPDATE {ROLE_TABLE} SET deleted_at = NOW() WHERE id = $1 AND deleted_at IS NULL");
    tx.execute(&del_sql, &[&rid])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    tx.execute("DELETE FROM auth_person_role WHERE role_id = $1", &[&rid])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    tx.commit().await?;
    ok(Value::Object(
        vec![("id".to_string(), Value::String(rid))]
            .into_iter()
            .collect(),
    ))
}

#[allow(non_snake_case)]
pub async fn role_list_like(pool: Extension<Pool>, Json(body): Json<Value>) -> HandlerResult {
    let key = opt(&body, &["key", "name"]).unwrap_or_default();
    generic_like_search(&pool, ROLE_TABLE, key, false, ROLE_EXTRA, false).await
}

#[allow(non_snake_case)]
pub async fn role_list_like_pinyin(
    pool: Extension<Pool>,
    Json(body): Json<Value>,
) -> HandlerResult {
    let key = opt(&body, &["key"]).unwrap_or_default();
    generic_like_search(&pool, ROLE_TABLE, key, true, ROLE_EXTRA, false).await
}

#[allow(non_snake_case)]
pub async fn role_list_pinyininitial(
    pool: Extension<Pool>,
    Json(body): Json<Value>,
) -> HandlerResult {
    let initials = initials_from_body(&body);
    generic_pinyininitial_filter(&pool, ROLE_TABLE, &initials, ROLE_EXTRA, false).await
}

// 鈹€鈹€ unitduty 鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€

#[allow(non_snake_case)]
pub async fn duty_create(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(body): Json<Value>,
) -> HandlerResult {
    require_admin(&pool, &session).await?;
    let client = client_of(&pool).await?;
    let name = normalize_key(opt(&body, &["name"]).unwrap_or_default());
    if name.is_empty() {
        return Err(AppError::BadRequest("name is required".to_string()));
    }
    let unit_flag = opt(&body, &["unitId", "unit"])
        .unwrap_or_default()
        .to_string();
    let unit_id = if unit_flag.is_empty() {
        String::new()
    } else {
        resolve_generic_id(&client, UNIT_TABLE, &unit_flag)
            .await?
            .ok_or_else(|| AppError::BadRequest("unit not found".to_string()))?
    };
    if normalized_name_dup(&client, DUTY_TABLE, "unit_id", &unit_id, &name).await? {
        return err("unitduty already exists");
    }
    let identities = json_str_list(&body, &["identityList"]);
    check_batch_len(identities.len())?;
    let identity_first = identities.first().cloned().unwrap_or_default();
    let creator = session.person_unique.clone();
    let id = uuid::Uuid::new_v4().to_string();
    client
        .execute(
            "INSERT INTO x_org_duty (id, name, unit_id, identity_id, creator) VALUES ($1, $2, NULLIF($3,''), NULLIF($4,''), $5)",
            &[&id, &name, &unit_id, &identity_first, &creator],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    ok(Value::Object(
        vec![
            ("id".to_string(), Value::String(id)),
            ("name".to_string(), Value::String(name)),
        ]
        .into_iter()
        .collect(),
    ))
}

#[allow(non_snake_case)]
pub async fn duty_edit(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(flag): Path<String>,
    Json(body): Json<Value>,
) -> HandlerResult {
    require_admin(&pool, &session).await?;
    let client = client_of(&pool).await?;
    let Some(did) = resolve_generic_id(&client, DUTY_TABLE, &flag).await? else {
        return err("unitduty not found");
    };
    let identities = json_str_list(&body, &["identityList"]);
    check_batch_len(identities.len())?;
    let identity_first = identities.first().cloned().unwrap_or_default();
    let name = normalize_key(opt(&body, &["name"]).unwrap_or_default());
    let updated = client
        .execute(
            "UPDATE x_org_duty SET
                name = CASE WHEN $2 = '' THEN name ELSE $2 END,
                identity_id = CASE WHEN $3 = '' THEN identity_id ELSE NULLIF($3, '') END
             WHERE id = $1 AND deleted_at IS NULL",
            &[&did, &name, &identity_first],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if updated == 0 {
        return err("unitduty not updated");
    }
    ok(Value::Object(
        vec![
            ("id".to_string(), Value::String(did)),
            ("value".to_string(), Value::Bool(true)),
        ]
        .into_iter()
        .collect(),
    ))
}

#[allow(non_snake_case)]
pub async fn duty_mock_put_to_post(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(flag): Path<String>,
    Json(body): Json<Value>,
) -> HandlerResult {
    duty_edit(pool, session, Path(flag), Json(body)).await
}

#[allow(non_snake_case)]
pub async fn duty_delete(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(flag): Path<String>,
) -> HandlerResult {
    require_admin(&pool, &session).await?;
    let client = client_of(&pool).await?;
    match soft_delete_generic(&client, DUTY_TABLE, &flag).await? {
        Some(id) => ok(Value::Object(
            vec![("id".to_string(), Value::String(id))]
                .into_iter()
                .collect(),
        )),
        None => err("unitduty not found"),
    }
}

#[allow(non_snake_case)]
pub async fn duty_update_member(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(body): Json<Value>,
) -> HandlerResult {
    require_admin(&pool, &session).await?;
    let client = client_of(&pool).await?;
    let duty_name = normalize_key(opt(&body, &["unitDuty", "name"]).unwrap_or_default());
    if duty_name.is_empty() {
        return Err(AppError::BadRequest("unitDuty is required".to_string()));
    }
    let unit_flag = opt(&body, &["unit"]).unwrap_or_default().to_string();
    let unit_id = if unit_flag.is_empty() {
        String::new()
    } else {
        resolve_generic_id(&client, UNIT_TABLE, &unit_flag)
            .await?
            .ok_or_else(|| AppError::BadRequest("unit not found".to_string()))?
    };
    let did = client
        .query_opt(
            "SELECT id FROM x_org_duty WHERE name = $1 AND deleted_at IS NULL AND ($2 = '' OR unit_id = $2)",
            &[&duty_name, &unit_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .map(|r| r.get::<_, String>(0));
    let Some(did) = did else {
        return err("unitduty not found");
    };
    let identities = json_str_list(&body, &["identityList"]);
    check_batch_len(identities.len())?;
    let identity_first = identities.first().cloned().unwrap_or_default();
    let updated = client
        .execute(
            "UPDATE x_org_duty SET identity_id = NULLIF($2, '') WHERE id = $1",
            &[&did, &identity_first],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if updated == 0 {
        return err("unitduty not updated");
    }
    ok(Value::Object(
        vec![
            ("id".to_string(), Value::String(did)),
            ("value".to_string(), Value::Bool(true)),
        ]
        .into_iter()
        .collect(),
    ))
}

#[allow(non_snake_case)]
pub async fn duty_list_like(pool: Extension<Pool>, Json(body): Json<Value>) -> HandlerResult {
    let key = opt(&body, &["key", "name"]).unwrap_or_default();
    generic_like_search(&pool, DUTY_TABLE, key, false, DUTY_EXTRA, false).await
}

// ═══ 表单设计器数据源示例默认值所指的两条通用读端点（KNOWN_BACKEND_GAPS 最后两条，实装清零）═══

/// GET /users/list — 人员清单（未删行）。
#[allow(non_snake_case)]
pub async fn users_list(pool: Extension<Pool>) -> HandlerResult {
    let client = client_of(&pool).await?;
    let rows = client
        .query(
            "SELECT id, name, mobile, email, unit_id FROM x_org_person WHERE deleted_at IS NULL ORDER BY name",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            serde_json::to_value(OrgPersonBriefRow::from_row(row))
                .expect("OrgPersonBriefRow 必须可序列化")
        })
        .collect();
    list_ok(data)
}

/// GET /org/team/members — 当前用户的团队归属成员（严格按 leader_id/team_name 过滤）。
/// 无会话回 401；未配置归属返回空数组（绝不回退全量名册冒充团队）。
/// 出勤异常无可靠真实数据源时返回空数组，由前端明确空态，不造数字。
///
/// 字段语义（本轮确认）：leader_id 是团队归属键，存负责人的会话身份
/// （Session.person_unique）而非 x_org_person.id——auth_person 与 x_org_person
/// 之间没有外键，会话身份无法解析成组织人员 id；119 迁移注释里
/// 「leader_id 指向主管的 x_org_person.id」只在两者恰好同 id 的部署数据里成立。
/// team_name 是团队显示名；本查询保留与 person_unique 比较的兼容分支，
/// 写路由（POST/DELETE /org/team/members、PUT /org/team/leader）总是写
/// leader_id，不依赖该分支。
#[allow(non_snake_case)]
pub async fn team_members(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> HandlerResult {
    let session = require_session_opt(session)?;
    let client = client_of(&pool).await?;
    let rows = client
        .query(
            "SELECT id, name, mobile, email, unit_id, leader_id, team_name \
             FROM x_org_person \
             WHERE deleted_at IS NULL AND (leader_id = $1 OR (team_name IS NOT NULL AND team_name <> '' AND team_name = $2)) \
             ORDER BY name",
            &[&session.person_unique, &session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get::<_, String>("id"))),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, String>("name")),
                ),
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
                    "leaderId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("leader_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "teamName".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("team_name")
                            .unwrap_or_default(),
                    ),
                ),
            ]))
        })
        .collect();
    let mut result = serde_json::Map::new();
    result.insert("members".to_string(), Value::Array(data));
    result.insert("attendanceExceptions".to_string(), Value::Array(Vec::new()));
    Ok(Json(ActionResult::success(Value::Object(result))))
}

// ── 团队写路由（成员增删 / 负责人转移）─────────────────────────────────────
//
// 字段语义（本轮确认；读端 team_members 是唯一既有契约）：
// - leader_id 是团队归属键，存团队负责人的会话身份（Session.person_unique）。
//   auth_person 与 x_org_person 之间没有外键，会话身份无法解析成 x_org_person.id；
//   119 迁移注释里的「leader_id 指向主管的 x_org_person.id」只在两者恰好同 id 的
//   部署数据里成立，不能作为写入契约。读端正是拿 person_unique 与两列比较。
// - team_name 是团队显示名。读端保留 team_name = person_unique 的兼容分支以兼容
//   历史行；写端总是写 leader_id，不依赖该分支。
// - 负责人标识（leaderId / newLeaderId）的输入口径：会话身份（auth_person.unique_id
//   或 auth_person.id）直接使用；组织人员（x_org_person.id 或 name）经 mobile/email
//   显式映射到 auth_person.unique_id（u2_person::resolve_team_leader）。映射不到或
//   歧义时返回 400，绝不把 x_org_person.id 静默写进 leader_id。

/// 一次团队写的目标范围：默认本人团队；管理员可用 leaderId 指定其他团队。
struct TeamScope {
    leader: String,
    /// true = 管理员显式指定了其他团队（已过 admin 门）。
    explicit: bool,
}

async fn team_scope(
    pool: &Pool,
    session: &shared::session::Session,
    body: &Value,
) -> Result<TeamScope, AppError> {
    let requested = opt(body, &["leaderId"])
        .unwrap_or_default()
        .trim()
        .to_string();
    if requested.is_empty() || requested == session.person_unique {
        return Ok(TeamScope {
            leader: session.person_unique.clone(),
            explicit: false,
        });
    }
    require_admin(pool, session).await?;
    Ok(TeamScope {
        leader: requested,
        explicit: true,
    })
}

/// 团队写路由的成员参数：必须是数组、元素为非空字符串，去重后 1..=MAX_BATCH_IDS。
fn team_member_flags(body: &Value) -> Result<Vec<String>, AppError> {
    let items = body
        .get("personList")
        .and_then(Value::as_array)
        .ok_or_else(|| AppError::BadRequest("personList is required".to_string()))?;
    let mut flags: Vec<String> = Vec::new();
    for item in items {
        let Some(raw) = item.as_str() else {
            return Err(AppError::BadRequest(
                "personList entries must be strings".to_string(),
            ));
        };
        let flag = normalize_key(raw);
        if flag.is_empty() {
            return Err(AppError::BadRequest(
                "personList entries must not be blank".to_string(),
            ));
        }
        if !flags.contains(&flag) {
            flags.push(flag);
        }
    }
    if flags.is_empty() {
        return Err(AppError::BadRequest("personList is required".to_string()));
    }
    check_batch_len(flags.len())?;
    Ok(flags)
}

/// 可选的团队显示名：缺省/null = 不改；字符串去多余空白后 1..=255 字符。
fn team_name_field(body: &Value) -> Result<Option<String>, AppError> {
    match body.get("teamName") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(raw)) => {
            let name = normalize_key(raw);
            if name.is_empty() {
                return Err(AppError::BadRequest(
                    "teamName must not be blank".to_string(),
                ));
            }
            if name.chars().count() > 255 {
                return Err(AppError::BadRequest(
                    "teamName exceeds 255 characters".to_string(),
                ));
            }
            Ok(Some(name))
        }
        Some(_) => Err(AppError::BadRequest(
            "teamName must be a string".to_string(),
        )),
    }
}

/// POST /org/team/members — 把人员加入团队（写 leader_id；teamName 仅作显示名）。
/// 会话必填；非 admin 只能写自己的团队，且不覆盖已在其他团队的人员。
#[allow(non_snake_case)]
pub async fn team_add_member(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Json(body): Json<Value>,
) -> HandlerResult {
    let session = require_session_opt(session)?;
    let members = team_member_flags(&body)?;
    let team_name = team_name_field(&body)?;
    let scope = team_scope(&pool, &session, &body).await?;
    let client = client_of(&pool).await?;
    let mut pids: Vec<String> = Vec::with_capacity(members.len());
    for flag in &members {
        match super::u2_person::resolve_person_id(&client, flag).await? {
            Some(pid) => pids.push(pid),
            None => return err(&format!("person not found: {flag}")),
        }
    }
    let team_name = team_name.unwrap_or_default();
    let mut added: i64 = 0;
    for pid in &pids {
        // 非显式管理员范围（本人团队）不抢其他团队的人：只写无归属或已属本团队的行。
        // 已是目标状态的行不重复计数（added 表示真实变更数）。
        let sql = if scope.explicit {
            "UPDATE x_org_person SET leader_id = $2, team_name = COALESCE(NULLIF($3, ''), team_name) WHERE id = $1 AND deleted_at IS NULL AND (leader_id IS DISTINCT FROM $2 OR team_name IS DISTINCT FROM NULLIF($3, ''))"
        } else {
            "UPDATE x_org_person SET leader_id = $2, team_name = COALESCE(NULLIF($3, ''), team_name) WHERE id = $1 AND deleted_at IS NULL AND (leader_id IS NULL OR leader_id = $2) AND (leader_id IS DISTINCT FROM $2 OR team_name IS DISTINCT FROM NULLIF($3, ''))"
        };
        added += client
            .execute(sql, &[pid, &scope.leader, &team_name])
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
            as i64;
    }
    let skipped = pids.len() as i64 - added;
    ok(Value::Object(
        vec![
            ("leaderId".to_string(), Value::String(scope.leader)),
            ("added".to_string(), Value::Number(added.into())),
            ("skipped".to_string(), Value::Number(skipped.into())),
        ]
        .into_iter()
        .collect(),
    ))
}

/// DELETE /org/team/members — 把人员移出团队（清空 leader_id/team_name）。
/// 会话必填；非 admin 只能移出自己团队的人；未知人员按幂等跳过。
#[allow(non_snake_case)]
pub async fn team_remove_member(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Json(body): Json<Value>,
) -> HandlerResult {
    let session = require_session_opt(session)?;
    let members = team_member_flags(&body)?;
    let scope = team_scope(&pool, &session, &body).await?;
    let client = client_of(&pool).await?;
    let mut removed: i64 = 0;
    for flag in &members {
        let Some(pid) = super::u2_person::resolve_person_id(&client, flag).await? else {
            continue;
        };
        removed += client
            .execute(
                "UPDATE x_org_person SET leader_id = NULL, team_name = NULL WHERE id = $1 AND deleted_at IS NULL AND leader_id = $2",
                &[&pid, &scope.leader],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
            as i64;
    }
    ok(Value::Object(
        vec![
            ("leaderId".to_string(), Value::String(scope.leader)),
            ("removed".to_string(), Value::Number(removed.into())),
        ]
        .into_iter()
        .collect(),
    ))
}

/// PUT /org/team/leader — 转移团队负责人：把 leaderId 团队的全部成员改挂到
/// newLeaderId 名下（可同时更新显示名）。
/// 会话必填；非 admin 必须已是该团队负责人，且新负责人必须已是团队成员；
/// 管理员可用 leaderId 指定任意团队。
#[allow(non_snake_case)]
pub async fn team_set_leader(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Json(body): Json<Value>,
) -> HandlerResult {
    let session = require_session_opt(session)?;
    let scope = team_scope(&pool, &session, &body).await?;
    let new_flag = opt(&body, &["newLeaderId"])
        .unwrap_or_default()
        .trim()
        .to_string();
    if new_flag.is_empty() {
        return Err(AppError::BadRequest("newLeaderId is required".to_string()));
    }
    let team_name = team_name_field(&body)?;
    let mut client = client_of(&pool).await?;
    // leader_id 的写入口径与读端一致：只写会话身份。newLeaderId 也接受团队页展示的
    // x_org_person.id/name，但必须先显式映射成 auth_person.unique_id；映射不到则 400。
    let Some((new_leader, new_leader_org)) =
        super::u2_person::resolve_team_leader(&client, &new_flag).await?
    else {
        return err(&format!("person not found: {new_flag}"));
    };
    if new_leader == scope.leader {
        return Err(AppError::BadRequest(
            "newLeaderId must differ from leaderId".to_string(),
        ));
    }
    let tx = client
        .transaction()
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if !scope.explicit {
        let leads = tx
            .query_opt(
                "SELECT 1 FROM x_org_person WHERE deleted_at IS NULL AND leader_id = $1 LIMIT 1",
                &[&scope.leader],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
        if leads.is_none() {
            tx.rollback().await?;
            return Err(AppError::Forbidden);
        }
        // 成员归属按 x_org_person.id 校验：leader_id 列存会话身份，id 列才是组织人员 id。
        let in_team = match new_leader_org.as_deref() {
            Some(org_id) => tx
                .query_opt(
                    "SELECT 1 FROM x_org_person WHERE id = $1 AND deleted_at IS NULL AND leader_id = $2",
                    &[&org_id, &scope.leader],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?,
            None => None,
        };
        if in_team.is_none() {
            tx.rollback().await?;
            return Err(AppError::BadRequest(if new_leader_org.is_some() {
                "newLeaderId must be a member of the team".to_string()
            } else {
                "newLeaderId cannot be resolved to an organization person; pass x_org_person.id or name"
                    .to_string()
            }));
        }
    }
    let team_name = team_name.unwrap_or_default();
    let moved = tx
        .execute(
            "UPDATE x_org_person SET leader_id = $2, team_name = COALESCE(NULLIF($3, ''), team_name) WHERE deleted_at IS NULL AND leader_id = $1",
            &[&scope.leader, &new_leader, &team_name],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if moved == 0 {
        tx.rollback().await?;
        return err("team not found");
    }
    tx.commit().await?;
    ok(Value::Object(
        vec![
            ("previousLeaderId".to_string(), Value::String(scope.leader)),
            ("leaderId".to_string(), Value::String(new_leader)),
            ("moved".to_string(), Value::Number(moved.into())),
        ]
        .into_iter()
        .collect(),
    ))
}

/// GET /departments/tree — 部门树（未删行，按 parent_id 组装 children，
/// 自底向上挂接避免浅拷贝丢深层节点；父不在集合内/缺失视作根）。
#[allow(non_snake_case)]
pub async fn departments_tree(pool: Extension<Pool>) -> HandlerResult {
    let client = client_of(&pool).await?;
    let rows = client
        .query(
            "SELECT id, name, parent_id, level, sort FROM x_org_unit WHERE deleted_at IS NULL ORDER BY level, sort, name",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let mut nodes: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get::<_, String>("id"))),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, String>("name")),
                ),
                (
                    "parentId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("parent_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "level".to_string(),
                    // level 可空 INTEGER：非 Option 解码遇 NULL 会 panic，NULL 按根层 0。
                    Value::Number(serde_json::Number::from(
                        row.get::<_, Option<i32>>("level").unwrap_or(0),
                    )),
                ),
                ("children".to_string(), Value::Array(Vec::new())),
            ]))
        })
        .collect();
    use std::collections::HashMap;
    let index: HashMap<String, usize> = nodes
        .iter()
        .enumerate()
        .map(|(i, n)| (n["id"].as_str().unwrap_or_default().to_string(), i))
        .collect();
    // 自底向上：level 深的先挂进父，孙子先并入子支，再整支上挂
    let mut order: Vec<usize> = (0..nodes.len()).collect();
    order.sort_by_key(|&i| std::cmp::Reverse(nodes[i]["level"].as_i64().unwrap_or(0)));
    for &c in &order {
        let parent = nodes[c]["parentId"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        let self_id = nodes[c]["id"].as_str().unwrap_or_default().to_string();
        if parent.is_empty() || parent == self_id {
            continue;
        }
        if let Some(&p) = index.get(parent.as_str())
            && p != c
        {
            let child = nodes[c].clone();
            if let Some(arr) = nodes[p].get_mut("children").and_then(Value::as_array_mut) {
                arr.push(child);
            }
        }
    }
    let tree: Vec<Value> = nodes
        .iter()
        .enumerate()
        .filter(|(i, n)| {
            let parent = n["parentId"].as_str().unwrap_or_default();
            parent.is_empty() || index.get(parent).copied() != Some(*i)
        })
        .map(|(_, n)| n.clone())
        .collect();
    let count = tree.len() as i64;
    Ok(Json(shared::response::ActionResult::legacy_success(
        Value::Array(tree),
        count,
        0,
    )))
}

#[cfg(test)]
mod t210_null_level_tests {
    use super::*;

    // t210：`x_org_unit.level` 是可空 INTEGER（022:17 `level INTEGER DEFAULT 0`，
    // DEFAULT 只覆盖省略列的 INSERT），`departments_tree` 用非 Option 解码：
    // 一行显式 NULL 就 panic。校验降级为 0 且不影响挂接。
    const SCRATCH_DB: &str = "oa_t210_org_unit_level";

    fn pool_to(dbname: &str) -> Pool {
        let url = std::env::var("DATABASE_URL")
            .unwrap_or_else(|_| "postgres://oa4rust:scratch@localhost:55571/oa4rust_test".into());
        let mut cfg: deadpool_postgres::tokio_postgres::Config =
            url.parse().expect("DATABASE_URL 解析失败");
        cfg.dbname(dbname);
        let mgr = deadpool_postgres::Manager::new(cfg, deadpool_postgres::tokio_postgres::NoTls);
        deadpool_postgres::Pool::builder(mgr)
            .max_size(4)
            .build()
            .unwrap()
    }

    async fn fresh_scratch() -> Pool {
        let admin = pool_to("postgres");
        let c = admin.get().await.expect("admin 连接");
        c.execute(
            &format!("DROP DATABASE IF EXISTS {SCRATCH_DB} WITH (FORCE)"),
            &[],
        )
        .await
        .expect("drop scratch");
        c.execute(&format!("CREATE DATABASE {SCRATCH_DB}"), &[])
            .await
            .expect("create scratch");
        drop(c);
        let pool = pool_to(SCRATCH_DB);
        shared::migrate::run_migrations(&pool)
            .await
            .expect("scratch 库迁移");
        let c = pool.get().await.expect("scratch 连接");
        c.execute(
            "INSERT INTO x_org_unit (id, name, parent_id, level, sort) \
             VALUES ('t210-unit', 'probe', NULL, NULL, 0)",
            &[],
        )
        .await
        .expect("seed level IS NULL");
        pool
    }

    async fn drop_scratch() {
        if let Ok(c) = pool_to("postgres").get().await {
            let _ = c
                .execute(
                    &format!("DROP DATABASE IF EXISTS {SCRATCH_DB} WITH (FORCE)"),
                    &[],
                )
                .await;
        }
    }

    #[tokio::test]
    async fn null_level_does_not_panic_departments_tree() {
        let pool = fresh_scratch().await;
        // 旧实现 panic at u2_org.rs:1629。
        let res = departments_tree(Extension(pool))
            .await
            .expect("departments_tree 不得 panic");
        let data = res.0.data.expect("缺 data");
        let arr = data.as_array().expect("data 应为数组");
        assert_eq!(arr.len(), 1, "应命中唯一一行");
        assert_eq!(
            arr[0].get("level"),
            Some(&Value::Number(serde_json::Number::from(0i32))),
            "NULL level 必须按 0 兜底"
        );
        drop_scratch().await;
    }

    #[test]
    fn t546_unit_create_sort_bounds_i32() {
        let src = include_str!("u2_org.rs")
            .split("#[cfg(test)]\nmod t210_null_level_tests")
            .next()
            .unwrap_or("");
        let start = src.find("pub async fn unit_create(").expect("unit_create");
        let body = &src[start..(start + 1600).min(src.len())];
        assert!(
            body.contains("i32_in_range")
                || body.contains("i32::try_from")
                || body.contains("json_i32_field"),
            "unit_create 的 sort 必须在收窄为 i32 前校验范围"
        );
    }
}
