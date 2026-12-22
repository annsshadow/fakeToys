// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use axum::extract::Extension;
use deadpool_postgres::{Client, Pool};
use serde_json::Value;
use shared::{
    error::AppError,
    response::{ActionResult, row_to_json},
};

pub const MAX_BATCH_IDS: usize = 100;
pub const MAX_PAGE_SIZE: i64 = 100;

pub fn normalize_key(raw: &str) -> String {
    raw.split_whitespace().collect::<Vec<&str>>().join(" ")
}

pub fn check_batch_len(len: usize) -> Result<(), AppError> {
    if len > MAX_BATCH_IDS {
        return Err(AppError::BadRequest(format!(
            "batch size {len} exceeds limit {MAX_BATCH_IDS}"
        )));
    }
    Ok(())
}

pub fn validate_password_policy(password: &str) -> bool {
    let len = password.chars().count();
    (6..=64).contains(&len)
        && !password.chars().any(char::is_whitespace)
        && password.chars().any(char::is_alphabetic)
        && password.chars().any(|c| c.is_ascii_digit())
}

pub fn is_parseable_date(date: &str) -> bool {
    let trimmed = date.trim();
    let bare = trimmed.strip_suffix('Z').unwrap_or(trimmed);
    if bare.is_empty() {
        return false;
    }
    for fmt in ["%Y-%m-%dT%H:%M:%S%.f", "%Y-%m-%d %H:%M:%S"] {
        if chrono::NaiveDateTime::parse_from_str(bare, fmt).is_ok() {
            return true;
        }
    }
    chrono::NaiveDate::parse_from_str(trimmed, "%Y-%m-%d").is_ok()
}

#[allow(non_snake_case)]
pub async fn require_admin(
    pool: &Pool,
    session: &shared::session::Session,
) -> Result<(), AppError> {
    if shared::middleware::is_admin(pool, &session.person_unique).await {
        Ok(())
    } else {
        Err(AppError::Forbidden)
    }
}

/// admin 门的 Option 版：无会话回 401（而非 axum 裸 `Extension<Session>` 在缺失时抛的
/// 500），非 admin 回 403。用于 GET 写面门禁——无会话臂可离线断言 401，且「没门」与
/// 「门插在读库之后」不会都读成 500（对齐 attendance 批 21 的 `require_admin_opt` 先例）。
#[allow(non_snake_case)]
pub async fn require_admin_opt(
    pool: &Pool,
    session: Option<&shared::session::Session>,
) -> Result<(), AppError> {
    match session {
        None => Err(AppError::Unauthorized),
        Some(s) => require_admin(pool, s).await,
    }
}

pub fn require_session_opt(
    session: Option<Extension<shared::session::Session>>,
) -> Result<shared::session::Session, AppError> {
    session.map(|Extension(s)| s).ok_or(AppError::Unauthorized)
}

/// 读归属谓词：`creator` 为本人 OR 调用者管理员。**写进 SQL WHERE**，不做先查后判；
/// `creator` 为 NULL 时不命中（fail-closed）。
pub fn creator_owner_predicate(actor_ph: &str) -> String {
    format!(
        "id = $1 AND (creator = {actor_ph} OR EXISTS(\
         SELECT 1 FROM auth_person p \
           JOIN auth_person_role pr ON pr.person_id = p.id \
           JOIN auth_role r ON r.id = pr.role_id \
          WHERE {} \
            AND r.name = 'admin' AND r.deleted_at IS NULL AND r.disable = false))",
        shared::identity::caller_id_is("p", actor_ph)
    )
}

/// 归属读命中 0 行时返回「该 id 是否存在」，由调用方决定 403 还是维持原「not found」信封。
/// 此查询只用于选错误码，授权判定已在主查询的 WHERE 内。
pub async fn owned_read_row_exists(
    client: &Client,
    table: &str,
    id: &str,
) -> Result<bool, AppError> {
    let sql = format!("SELECT EXISTS(SELECT 1 FROM {table} WHERE id = $1) AS row_exists");
    Ok(client
        .query_one(&sql, &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .get::<_, bool>("row_exists"))
}

#[allow(non_snake_case)]
pub async fn client_of(pool: &Pool) -> Result<Client, AppError> {
    shared::db::acquire(pool).await
}

pub fn opt<'a>(body: &'a Value, keys: &[&str]) -> Option<&'a str> {
    for key in keys {
        if let Some(v) = body.get(*key).and_then(|v| v.as_str()) {
            return Some(v);
        }
    }
    None
}

pub fn json_str_list(body: &Value, keys: &[&str]) -> Vec<String> {
    for key in keys {
        if let Some(arr) = body.get(*key).and_then(|v| v.as_array()) {
            return arr
                .iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect();
        }
    }
    Vec::new()
}

pub fn initials_from_body(body: &Value) -> Vec<String> {
    json_str_list(body, &["pinyinInitial", "pinyinInitialList"])
        .iter()
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty())
        .collect()
}

pub type HandlerResult = Result<Json<ActionResult<Value>>, AppError>;

use axum::Json;

pub fn ok(data: Value) -> HandlerResult {
    Ok(Json(ActionResult::success(data)))
}

pub fn err(msg: &str) -> HandlerResult {
    Ok(Json(ActionResult::error(msg)))
}

pub fn list_ok(rows: Vec<Value>) -> HandlerResult {
    let count = rows.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(rows),
        count,
        0,
    )))
}

/// 裸数组契约（行为对齐）：data 为数组、count 入信封、size 恒 0。
pub fn list_ok_legacy(rows: Vec<Value>) -> HandlerResult {
    let count = rows.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(rows),
        count,
        0,
    )))
}

#[allow(non_snake_case)]
pub async fn resolve_generic_id(
    client: &Client,
    table: &str,
    flag: &str,
) -> Result<Option<String>, AppError> {
    let sql = format!("SELECT id FROM {table} WHERE (id = $1 OR name = $1) AND deleted_at IS NULL");
    let row = client
        .query_opt(&sql, &[&flag])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(row.map(|r| r.get::<_, String>(0)))
}

#[allow(non_snake_case)]
pub async fn soft_delete_generic(
    client: &Client,
    table: &str,
    flag: &str,
) -> Result<Option<String>, AppError> {
    let Some(id) = resolve_generic_id(client, table, flag).await? else {
        return Ok(None);
    };
    let sql = format!("UPDATE {table} SET deleted_at = NOW() WHERE id = $1 AND deleted_at IS NULL");
    client
        .execute(&sql, &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Some(id))
}

/// 按 id 精确解析：用于**没有 `name` 列**的层级表（如 `x_org_person_attribute` /
/// `x_org_unit_attribute`）。`resolve_generic_id` 的 `OR name = $1` 在这两张表上
/// 会直接 E42703（列不存在）。
pub async fn resolve_id_exact(
    client: &Client,
    table: &str,
    flag: &str,
) -> Result<Option<String>, AppError> {
    let sql = format!("SELECT id FROM {table} WHERE id = $1 AND deleted_at IS NULL");
    let row = client
        .query_opt(&sql, &[&flag])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(row.map(|r| r.get::<_, String>(0)))
}

/// `resolve_id_exact` + 软删（同表同口径）。
pub async fn soft_delete_exact(
    client: &Client,
    table: &str,
    flag: &str,
) -> Result<Option<String>, AppError> {
    let Some(id) = resolve_id_exact(client, table, flag).await? else {
        return Ok(None);
    };
    let sql = format!("UPDATE {table} SET deleted_at = NOW() WHERE id = $1 AND deleted_at IS NULL");
    client
        .execute(&sql, &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Some(id))
}

#[allow(non_snake_case)]
pub async fn normalized_name_dup(
    client: &Client,
    table: &str,
    scope_col: &str,
    scope_val: &str,
    name: &str,
) -> Result<bool, AppError> {
    let sql = format!(
        "SELECT id FROM {table} WHERE LOWER(TRIM(name)) = LOWER($1) AND {scope_col} = NULLIF($2, '') AND deleted_at IS NULL"
    );
    let row = client
        .query_opt(&sql, &[&name, &scope_val])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(row.is_some())
}

pub fn camel_case(col: &str) -> String {
    let mut out = String::with_capacity(col.len());
    let mut upper_next = false;
    for ch in col.chars() {
        if ch == '_' {
            upper_next = true;
        } else if upper_next {
            out.extend(ch.to_uppercase());
            upper_next = false;
        } else {
            out.push(ch);
        }
    }
    out
}

type PgRow = deadpool_postgres::tokio_postgres::Row;

pub fn entity_row_json(row: &PgRow, snake_cols: &[&str]) -> Value {
    let mut base = row_to_json(row);
    if let Value::Object(map) = &mut base {
        for col in snake_cols {
            if let Some(v) = map.remove(*col) {
                map.insert(camel_case(col), v);
            }
        }
    }
    base
}

fn select_cols(extra_cols: &[&str]) -> String {
    ["id, name, creator, create_time::text"]
        .iter()
        .chain(extra_cols.iter())
        .copied()
        .collect::<Vec<_>>()
        .join(", ")
}

#[allow(non_snake_case)]
pub async fn generic_list_all(pool: &Pool, table: &str, extra_cols: &[&str]) -> HandlerResult {
    let client = client_of(pool).await?;
    let cols = select_cols(extra_cols);
    let sql =
        format!("SELECT {cols} FROM {table} WHERE deleted_at IS NULL ORDER BY create_time DESC");
    let rows = client
        .query(&sql, &[])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    list_ok_legacy(
        rows.iter()
            .map(|r| entity_row_json(r, extra_cols))
            .collect(),
    )
}

#[allow(non_snake_case)]
pub async fn generic_like_search(
    pool: &Pool,
    table: &str,
    key: &str,
    pinyin_mode: bool,
    extra_cols: &[&str],
    legacy_bare: bool,
) -> HandlerResult {
    let client = client_of(pool).await?;
    let cols = select_cols(extra_cols);
    let key_norm = normalize_key(key);
    if key_norm.is_empty() {
        let sql = format!(
            "SELECT {cols} FROM {table} WHERE deleted_at IS NULL ORDER BY create_time DESC"
        );
        let rows = client
            .query(&sql, &[])
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
        return if legacy_bare {
            list_ok_legacy(
                rows.iter()
                    .map(|r| entity_row_json(r, extra_cols))
                    .collect(),
            )
        } else {
            list_ok(
                rows.iter()
                    .map(|r| entity_row_json(r, extra_cols))
                    .collect(),
            )
        };
    }
    let (pattern, cond) = if pinyin_mode {
        // LIKE 模式绑定值必须先转义 % _ \，防用户关键词注入通配符（shared::db::escape_like）
        (
            format!("{}%", shared::db::escape_like(&key_norm.to_lowercase())),
            "(LOWER(name) LIKE $1 OR COALESCE(LOWER(pinyin_initial), '') LIKE $1)".to_string(),
        )
    } else {
        (
            format!("%{}%", shared::db::escape_like(&key_norm)),
            "name ILIKE $1".to_string(),
        )
    };
    let sql = format!(
        "SELECT {cols} FROM {table} WHERE deleted_at IS NULL AND {cond} ORDER BY create_time DESC"
    );
    let rows = client
        .query(&sql, &[&pattern])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if legacy_bare {
        list_ok_legacy(
            rows.iter()
                .map(|r| entity_row_json(r, extra_cols))
                .collect(),
        )
    } else {
        list_ok(
            rows.iter()
                .map(|r| entity_row_json(r, extra_cols))
                .collect(),
        )
    }
}

#[allow(non_snake_case)]
pub async fn generic_pinyininitial_filter(
    pool: &Pool,
    table: &str,
    initials: &[String],
    extra_cols: &[&str],
    legacy_bare: bool,
) -> HandlerResult {
    check_batch_len(initials.len())?;
    let client = client_of(pool).await?;
    let cols = select_cols(extra_cols);
    if initials.is_empty() {
        let sql = format!(
            "SELECT {cols} FROM {table} WHERE deleted_at IS NULL ORDER BY create_time DESC"
        );
        let rows = client
            .query(&sql, &[])
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
        return if legacy_bare {
            list_ok_legacy(
                rows.iter()
                    .map(|r| entity_row_json(r, extra_cols))
                    .collect(),
            )
        } else {
            list_ok(
                rows.iter()
                    .map(|r| entity_row_json(r, extra_cols))
                    .collect(),
            )
        };
    }
    let owned: Vec<String> = initials.to_vec();
    let sql = format!(
        "SELECT {cols} FROM {table} WHERE deleted_at IS NULL AND LEFT(LOWER(COALESCE(pinyin_initial, name)), 1) = ANY($1)"
    );
    let rows = client
        .query(&sql, &[&owned])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if legacy_bare {
        list_ok_legacy(
            rows.iter()
                .map(|r| entity_row_json(r, extra_cols))
                .collect(),
        )
    } else {
        list_ok(
            rows.iter()
                .map(|r| entity_row_json(r, extra_cols))
                .collect(),
        )
    }
}

pub const UNIT_TABLE: &str = "x_org_unit";
pub const UNIT_EXTRA: &[&str] = &["parent_id", "level", "sort"];
pub const IDENTITY_TABLE: &str = "x_org_identity";
pub const IDENTITY_EXTRA: &[&str] = &["unit_id", "person_id"];
pub const GROUP_TABLE: &str = "x_org_group";
pub const GROUP_EXTRA: &[&str] = &["unit_id", "type", "description"];
pub const ROLE_TABLE: &str = "x_org_role";
pub const ROLE_EXTRA: &[&str] = &["description"];
pub const DUTY_TABLE: &str = "x_org_duty";
pub const DUTY_EXTRA: &[&str] = &["unit_id", "identity_id"];
pub const PERM_TABLE: &str = "x_org_permission_setting";
pub const CARD_TABLE: &str = "x_org_personcard";
