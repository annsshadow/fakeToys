// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! plan002 U2: organization_assemble_express endpoint completion.
//!
//! Aligns with the organization_assemble_express contract (132 endpoints) for the
//! high-value person/unit/identity/group/role/unitduty batch query endpoints.
//! Conventions follow crates/express/src/batch_query.rs precedent:
//! - no auth gate (intranet direct-call contract, do not add auth)
//! - batch ID list capped at 100 per request (BadRequest beyond)
//! - PII fields (mobile/email) excluded by default; explicit includePii=true
//! - all handlers run real parameterized SQL against existing x_org_* tables

use axum::{
    Json as AxumJson,
    extract::{Extension, Json, Path},
};
use deadpool_postgres::Pool;
use deadpool_postgres::tokio_postgres::types::Type;
use serde_json::Value;
use shared::{error::AppError, response::ActionResult};

pub const ID_COUNT_LIMIT: usize = 100;

/// Extract a string-array field from the request body
/// (loose equivalent of the Wi xxxList Gson contract).
pub fn string_list(body: &Value, key: &str) -> Vec<String> {
    body.get(key)
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

/// Batch cap check: max 100 IDs per request (existing convention).
pub fn capped(ids: &[String]) -> Result<(), AppError> {
    if ids.len() > ID_COUNT_LIMIT {
        return Err(AppError::BadRequest(format!(
            "batch id list exceeds limit of {} items",
            ID_COUNT_LIMIT
        )));
    }
    Ok(())
}

/// Explicit PII parameter: exclude mobile/email unless includePii=true.
pub fn include_pii(body: &Value) -> bool {
    body.get("includePii")
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
}

pub(crate) fn ok_json(data: Value) -> Result<AxumJson<ActionResult<Value>>, AppError> {
    Ok(AxumJson(ActionResult::success(data)))
}

#[allow(dead_code)]
pub(crate) fn count_data(count: usize, data: Vec<Value>) -> Value {
    Value::Object(serde_json::Map::from_iter([
        ("count".to_string(), Value::Number((count as i64).into())),
        ("data".to_string(), Value::Array(data)),
    ]))
}

/// 裸数组契约（行为对齐）：data 为数组、count 入信封、size 恒 0。
pub(crate) fn ok_legacy_list(
    count: usize,
    data: Vec<Value>,
) -> Result<AxumJson<ActionResult<Value>>, AppError> {
    Ok(AxumJson(ActionResult::legacy_success(
        Value::Array(data),
        count as i64,
        0,
    )))
}

pub(crate) fn named_list(key: &str, items: &[String]) -> Value {
    Value::Object(serde_json::Map::from_iter([(
        key.to_string(),
        Value::Array(items.iter().map(|s| Value::String(s.clone())).collect()),
    )]))
}

/// WrapBoolean Wo 序列化形态：{"value": true|false}。
pub(crate) fn wrap_bool(v: bool) -> Value {
    Value::Object(serde_json::Map::from_iter([(
        "value".to_string(),
        Value::Bool(v),
    )]))
}

/// 单值字符串字段（缺失/非字符串返回 None）。
pub(crate) fn string_field(body: &Value, key: &str) -> Option<String> {
    body.get(key)
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .map(str::to_string)
}

/// 布尔字段，默认 default（BooleanUtils.isNotFalse / isNotTrue 语义的 loose 版）。
pub(crate) fn bool_field(body: &Value, key: &str, default: bool) -> bool {
    body.get(key).and_then(|v| v.as_bool()).unwrap_or(default)
}

/// 整型数组字段（levelList 等），同样受批量上限约束。
pub(crate) fn int_list(body: &Value, key: &str) -> Result<Vec<i32>, AppError> {
    let raw: Vec<i32> = body
        .get(key)
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .map(|x| {
                    let n = x.as_i64().ok_or_else(|| {
                        AppError::BadRequest(format!("{key} must contain integers"))
                    })?;
                    shared::input_validation::i32_in_range(n, "int_list item")
                        .map_err(|e| AppError::BadRequest(e.to_string()))
                })
                .collect::<Result<Vec<i32>, AppError>>()
        })
        .transpose()?
        .unwrap_or_default();
    capped(&raw.iter().map(|i| i.to_string()).collect::<Vec<_>>())?;
    Ok(raw)
}

/// 归一化查重：trim、去空、保序去重（o2 ListTools.trim 的等价实现）。
/// 所有批量入口在 capped() 之后调用，保证重复 flag 不会产生重复行。
pub(crate) fn normalize_flags(flags: Vec<String>) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    flags
        .into_iter()
        .map(|f| f.trim().to_string())
        .filter(|f| !f.is_empty())
        .filter(|f| seen.insert(f.clone()))
        .collect()
}

pub(crate) async fn named_list_response(
    pool: &Pool,
    key: &'static str,
    sql: &str,
    flags: &[String],
) -> Result<AxumJson<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(pool).await?;
    let rows = client
        .query(sql, &[&flags])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let list: Vec<String> = rows.iter().map(|r| r.get(0)).collect();
    Ok(AxumJson(ActionResult::legacy_success(
        named_list(key, &list),
        list.len() as i64,
        0,
    )))
}

/// Flag resolution: match id OR name (simplified o2 pick over available columns).
pub(crate) const PICK_ANY: &str = "(id = ANY($1) OR name = ANY($1))";

type Cols = &'static [&'static str];

fn cols_sql(cols: Cols) -> String {
    cols.iter()
        .map(|c| c.to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

/// row_to_map 对一列的取值策略。
///
/// `tokio_postgres::Row::get` 是**强类型**的：拿 `Option<String>` 去读 TIMESTAMP /
/// 整型列会在运行期 panic，而不是返回 Err。历史实现把「非 bool 列」一律当
/// `Option<String>`，于是 `/person/list/login/recent/object` 的
/// `MAX(lr.login_time) AS last_login`（TIMESTAMP）一旦有登录记录就会 500。
/// 这里先按 Postgres 类型分类；未识别的类型跳过（该列不出现在 JSON 里），绝不 panic。
#[derive(Debug, PartialEq, Eq)]
enum CellKind {
    Bool,
    Int2,
    Int4,
    Int8,
    Text,
    Unsupported,
}

fn cell_kind(ty: &Type) -> CellKind {
    match *ty {
        Type::BOOL => CellKind::Bool,
        Type::INT2 => CellKind::Int2,
        Type::INT4 => CellKind::Int4,
        Type::INT8 => CellKind::Int8,
        Type::TEXT | Type::VARCHAR | Type::BPCHAR | Type::NAME | Type::UNKNOWN => CellKind::Text,
        _ => CellKind::Unsupported,
    }
}

/// JSON 键名：历史契约里只有 member_count 输出为驼峰 memberCount，其余列名原样。
fn json_key(name: &str) -> &str {
    if name == "member_count" {
        "memberCount"
    } else {
        name
    }
}

pub(crate) fn row_to_map(row: &deadpool_postgres::tokio_postgres::Row) -> Value {
    let mut map = serde_json::Map::new();
    for col in row.columns() {
        let name = col.name();
        let val: Option<Value> = match cell_kind(col.type_()) {
            CellKind::Bool => row.get::<_, Option<bool>>(name).map(Value::Bool),
            CellKind::Int2 => row
                .get::<_, Option<i16>>(name)
                .map(|v| Value::Number((v as i64).into())),
            CellKind::Int4 => row
                .get::<_, Option<i32>>(name)
                .map(|v| Value::Number((v as i64).into())),
            CellKind::Int8 => row
                .get::<_, Option<i64>>(name)
                .map(|v| Value::Number(v.into())),
            CellKind::Text => row.get::<_, Option<String>>(name).map(Value::String),
            CellKind::Unsupported => None,
        };
        if let Some(v) = val {
            map.insert(json_key(name).to_string(), v);
        }
    }
    Value::Object(map)
}

// ── Person ────────────────────────────────────────────────────────────────────

pub(crate) fn person_cols(pii: bool) -> Cols {
    if pii {
        &["id", "name", "unit_id", "mobile", "email"]
    } else {
        &["id", "name", "unit_id"]
    }
}

pub(crate) async fn resolve_person_ids(
    client: &deadpool_postgres::Client,
    flags: &[String],
) -> Result<Vec<String>, AppError> {
    let rows = client
        .query(
            &format!(
                "SELECT id FROM x_org_person WHERE deleted_at IS NULL AND {}",
                PICK_ANY
            ),
            &[&flags],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(rows.iter().map(|r| r.get("id")).collect())
}

/// GET /person/auth/info/{flag}
/// Person plus identity/group/role lists (ActionGetAuthInfo).
pub async fn person_auth_info_flag(
    pool: Extension<Pool>,
    Path(flag): Path<String>,
) -> Result<AxumJson<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let persons = resolve_person_ids(&client, std::slice::from_ref(&flag)).await?;
    let Some(pid) = persons.first() else {
        return ok_json(Value::Object(serde_json::Map::new()));
    };

    let identity_rows = client
        .query(
            "SELECT id FROM x_org_identity WHERE deleted_at IS NULL AND person_id = $1 ORDER BY id",
            &[&pid],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let group_rows = client
        .query(
            "SELECT g.id FROM x_org_group g JOIN x_org_group_member m ON m.group_id = g.id \
             WHERE g.deleted_at IS NULL AND m.person_id = $1 ORDER BY g.id",
            &[&pid],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let role_rows = client
        .query(
            "SELECT DISTINCT r.id FROM x_org_role r \
             JOIN x_org_group_role gr ON gr.role_id = r.id \
             JOIN x_org_group_member m ON m.group_id = gr.group_id \
             WHERE r.deleted_at IS NULL AND m.person_id = $1 ORDER BY r.id",
            &[&pid],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let person_rows = client
        .query(
            "SELECT id, name, unit_id FROM x_org_person WHERE deleted_at IS NULL AND id = $1",
            &[&pid],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if person_rows.is_empty() {
        return ok_json(Value::Object(serde_json::Map::new()));
    }

    let identity_list: Vec<String> = identity_rows.iter().map(|r| r.get("id")).collect();
    let group_list: Vec<String> = group_rows.iter().map(|r| r.get("id")).collect();
    let role_list: Vec<String> = role_rows.iter().map(|r| r.get("id")).collect();

    let mut data = row_to_map(&person_rows[0]);
    if let Value::Object(ref mut map) = data {
        map.insert("identityList".to_string(), {
            Value::Array(identity_list.into_iter().map(Value::String).collect())
        });
        map.insert("groupList".to_string(), {
            Value::Array(group_list.into_iter().map(Value::String).collect())
        });
        map.insert("roleList".to_string(), {
            Value::Array(role_list.into_iter().map(Value::String).collect())
        });
    }
    ok_json(data)
}

/// GET /person/nick/name/{flag}: nick name (no dedicated column; returns name).
pub async fn person_nick_name_flag(
    pool: Extension<Pool>,
    Path(flag): Path<String>,
) -> Result<AxumJson<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, name FROM x_org_person WHERE deleted_at IS NULL AND (id = $1 OR name = $1)",
            &[&flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match rows.first() {
        // W12 收敛：对齐 ActionGetNickName 契约——查无 person 时回退 value=flag
        // （Wo extends WrapString，恒有 value 键）
        None => {
            let mut map = serde_json::Map::new();
            map.insert("value".to_string(), Value::String(flag));
            ok_json(Value::Object(map))
        }
        Some(row) => {
            // W12 收敛：对齐 ActionNickName 信封——value 键恒在（昵称缺省取 name）
            let name = row.get::<_, Option<String>>("name").unwrap_or_default();
            let mut map = serde_json::Map::new();
            map.insert("value".to_string(), Value::String(name));
            ok_json(Value::Object(map))
        }
    }
}

/// GET /person/mobile/{flag}: explicit single PII lookup (ActionGetMobile).
/// t238：手机号属 PII，仅本人或管理员可读。
/// t286：不存在与不可读统一 404，避免用 403/200 差异枚举人员。
pub async fn person_mobile_flag(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(flag): Path<String>,
) -> Result<AxumJson<ActionResult<Value>>, AppError> {
    let sess = crate::require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, mobile FROM x_org_person WHERE deleted_at IS NULL AND (id = $1 OR name = $1)",
            &[&flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match rows.first() {
        None => Err(AppError::NotFound),
        Some(row) => {
            let person_id: String = row.get("id");
            // 会话里是 unique_id，行上是 id：必须按身份表解析，不能直接比较。
            let is_self = client
                .query_opt(
                    "SELECT 1 FROM auth_person WHERE id = $1 AND unique_id = $2",
                    &[&person_id, &sess.person_unique],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
                .is_some();
            if !is_self && !shared::middleware::rbac::is_admin(&pool, &sess.person_unique).await {
                return Err(AppError::NotFound);
            }
            ok_json(row_to_map(row))
        }
    }
}

async fn person_batch(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    body: Value,
) -> Result<AxumJson<ActionResult<Value>>, AppError> {
    let flags = string_list(&body, "personList");
    capped(&flags)?;
    // includePii 是 PII 面开关：无会话一律 401。/person/list 本身仍匿名可达，
    // 但匿名只能拿到 id/name/unit_id（person_cols(false)）。
    let pii = include_pii(&body);
    if pii && session.is_none() {
        return Err(AppError::Unauthorized);
    }
    if flags.is_empty() {
        return ok_legacy_list(0, vec![]);
    }
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            &format!(
                "SELECT {} FROM x_org_person WHERE deleted_at IS NULL AND {} ORDER BY id",
                cols_sql(person_cols(pii)),
                PICK_ANY
            ),
            &[&flags],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows.iter().map(row_to_map).collect();
    ok_legacy_list(data.len(), data)
}

/// POST /person/list: batch person flag lookup (ActionList).
pub async fn person_list(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Json(body): Json<Value>,
) -> Result<AxumJson<ActionResult<Value>>, AppError> {
    person_batch(pool, session, body).await
}

/// POST /person/list/object: batch person objects (ActionListObject);
/// mobile/email excluded by default, enabled explicitly via includePii=true.
pub async fn person_list_object(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Json(body): Json<Value>,
) -> Result<AxumJson<ActionResult<Value>>, AppError> {
    person_batch(pool, session, body).await
}

/// GET /person/list/all: all person ids (PII-free).
pub async fn person_list_all(
    pool: Extension<Pool>,
) -> Result<AxumJson<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id FROM x_org_person WHERE deleted_at IS NULL ORDER BY id",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let list: Vec<Value> = rows
        .iter()
        .map(|r| Value::String(r.get::<_, String>("id")))
        .collect();
    ok_legacy_list(list.len(), list)
}

/// GET /person/list/all/object: all person objects (PII-free).
pub async fn person_list_all_object(
    pool: Extension<Pool>,
) -> Result<AxumJson<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, name, unit_id FROM x_org_person WHERE deleted_at IS NULL ORDER BY id",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows.iter().map(row_to_map).collect();
    ok_legacy_list(data.len(), data)
}

/// POST /person/has/role: does a person hold any of the given roles
/// (via the group-member/group-role join chain).
pub async fn person_has_role(
    pool: Extension<Pool>,
    Json(body): Json<Value>,
) -> Result<AxumJson<ActionResult<Value>>, AppError> {
    let persons = string_list(&body, "personList");
    let roles = string_list(&body, "roleList");
    capped(&persons)?;
    capped(&roles)?;
    if persons.is_empty() || roles.is_empty() {
        return ok_legacy_list(0, vec![]);
    }
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT DISTINCT p.id FROM x_org_person p \
             JOIN x_org_group_member m ON m.person_id = p.id AND m.deleted_at IS NULL \
             JOIN x_org_group_role gr ON gr.group_id = m.group_id AND gr.deleted_at IS NULL \
             JOIN x_org_role r ON r.id = gr.role_id AND r.deleted_at IS NULL \
             WHERE p.deleted_at IS NULL AND (p.id = ANY($1) OR p.name = ANY($1)) \
               AND (r.id = ANY($2) OR r.name = ANY($2)) ORDER BY p.id",
            &[&persons, &roles],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let list: Vec<Value> = rows
        .iter()
        .map(|r| Value::String(r.get::<_, Option<String>>("id").unwrap_or_default()))
        .collect();
    ok_legacy_list(list.len(), list)
}

async fn identities_of_persons(pool: &Pool, flags: &[String]) -> Result<Vec<String>, AppError> {
    if flags.is_empty() {
        return Ok(vec![]);
    }
    let client = shared::db::acquire(pool).await?;
    let rows = client
        .query(
            "SELECT DISTINCT i.id FROM x_org_identity i \
             JOIN x_org_person p ON p.id = i.person_id AND p.deleted_at IS NULL \
             WHERE i.deleted_at IS NULL AND (p.id = ANY($1) OR p.name = ANY($1)) ORDER BY i.id",
            &[&flags],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(rows.iter().map(|r| r.get("id")).collect())
}

/// POST /person/list/identity: identities of persons -> {identityList}.
pub async fn person_list_identity(
    pool: Extension<Pool>,
    Json(body): Json<Value>,
) -> Result<AxumJson<ActionResult<Value>>, AppError> {
    let flags = string_list(&body, "personList");
    capped(&flags)?;
    let list = identities_of_persons(&pool, &flags).await?;
    Ok(AxumJson(ActionResult::legacy_success(
        named_list("identityList", &list),
        list.len() as i64,
        0,
    )))
}

/// POST /person/list/group: groups containing persons -> {groupList}.
pub async fn person_list_group(
    pool: Extension<Pool>,
    Json(body): Json<Value>,
) -> Result<AxumJson<ActionResult<Value>>, AppError> {
    const SQL: &str = "SELECT DISTINCT g.id FROM x_org_group g \
         JOIN x_org_group_member m ON m.group_id = g.id \
         JOIN x_org_person p ON p.id = m.person_id AND p.deleted_at IS NULL \
         WHERE g.deleted_at IS NULL AND (p.id = ANY($1) OR p.name = ANY($1)) ORDER BY g.id";
    let flags = string_list(&body, "personList");
    capped(&flags)?;
    named_list_response(&pool, "groupList", SQL, &flags).await
}

/// POST /person/list/role: roles held by persons -> {roleList}.
pub async fn person_list_role(
    pool: Extension<Pool>,
    Json(body): Json<Value>,
) -> Result<AxumJson<ActionResult<Value>>, AppError> {
    const SQL: &str = "SELECT DISTINCT r.id FROM x_org_role r \
         JOIN x_org_group_role gr ON gr.role_id = r.id \
         JOIN x_org_group_member m ON m.group_id = gr.group_id \
         JOIN x_org_person p ON p.id = m.person_id AND p.deleted_at IS NULL \
         WHERE r.deleted_at IS NULL AND (p.id = ANY($1) OR p.name = ANY($1)) ORDER BY r.id";
    let flags = string_list(&body, "personList");
    capped(&flags)?;
    named_list_response(&pool, "roleList", SQL, &flags).await
}

/// POST /person/list/filter/{page}/size/{size}: filtered paging (PII-free).
pub async fn person_list_filter_page_size(
    pool: Extension<Pool>,
    Path((page, size)): Path<(i64, i64)>,
    Json(body): Json<Value>,
) -> Result<AxumJson<ActionResult<Value>>, AppError> {
    let page = page.max(1);
    let (size, offset) = shared::response::page_window(page, size)?;
    let name_like = body
        .get("name")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .map(shared::db::escape_like);
    let unit_id = body
        .get("unitId")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    let client = shared::db::acquire(&pool).await?;
    let where_clause = "WHERE deleted_at IS NULL AND ($1::text IS NULL OR name ILIKE '%' || $1 || '%') \
         AND ($2::text IS NULL OR unit_id = $2)";
    let total_rows = client
        .query_one(
            &format!("SELECT COUNT(*) AS cnt FROM x_org_person {}", where_clause),
            &[&name_like, &unit_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let total: i64 = total_rows.get("cnt");

    let rows = client
        .query(
            &format!(
                "SELECT id, name, unit_id FROM x_org_person {} ORDER BY id LIMIT $3 OFFSET $4",
                where_clause
            ),
            &[&name_like, &unit_id, &size, &offset],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows.iter().map(row_to_map).collect();
    Ok(AxumJson(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("count".to_string(), Value::Number(total.into())),
            ("page".to_string(), Value::Number(page.into())),
            ("size".to_string(), Value::Number(size.into())),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

// ── Identity ──────────────────────────────────────────────────────────────────

async fn identity_batch(
    pool: Extension<Pool>,
    body: Value,
) -> Result<AxumJson<ActionResult<Value>>, AppError> {
    let flags = string_list(&body, "identityList");
    capped(&flags)?;
    if flags.is_empty() {
        return ok_legacy_list(0, vec![]);
    }
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            &format!(
                "SELECT id, name, unit_id, person_id FROM x_org_identity \
                 WHERE deleted_at IS NULL AND {} ORDER BY id",
                PICK_ANY
            ),
            &[&flags],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows.iter().map(row_to_map).collect();
    ok_legacy_list(data.len(), data)
}

/// POST /identity/list: batch identity lookup (IdentityAction#list).
pub async fn identity_list(
    pool: Extension<Pool>,
    Json(body): Json<Value>,
) -> Result<AxumJson<ActionResult<Value>>, AppError> {
    identity_batch(pool, body).await
}

/// POST /identity/list/object: batch identity objects.
pub async fn identity_list_object(
    pool: Extension<Pool>,
    Json(body): Json<Value>,
) -> Result<AxumJson<ActionResult<Value>>, AppError> {
    identity_batch(pool, body).await
}

/// POST /identity/list/person: identities of persons -> {identityList}.
pub async fn identity_list_person(
    pool: Extension<Pool>,
    Json(body): Json<Value>,
) -> Result<AxumJson<ActionResult<Value>>, AppError> {
    let flags = string_list(&body, "personList");
    capped(&flags)?;
    let list = identities_of_persons(&pool, &flags).await?;
    Ok(AxumJson(ActionResult::legacy_success(
        named_list("identityList", &list),
        list.len() as i64,
        0,
    )))
}

async fn identity_list_with_units(
    pool: Extension<Pool>,
    body: Value,
    nested: bool,
) -> Result<AxumJson<ActionResult<Value>>, AppError> {
    const NESTED_SQL: &str = "WITH RECURSIVE sub AS (\
         SELECT id FROM x_org_unit WHERE deleted_at IS NULL AND (id = ANY($1) OR name = ANY($1)) \
         UNION \
         SELECT u.id FROM x_org_unit u JOIN sub s ON u.parent_id = s.id WHERE u.deleted_at IS NULL) \
         SELECT DISTINCT i.id FROM x_org_identity i JOIN sub ON sub.id = i.unit_id \
         WHERE i.deleted_at IS NULL ORDER BY i.id";
    const DIRECT_SQL: &str = "SELECT DISTINCT i.id FROM x_org_identity i \
         JOIN x_org_unit u ON u.id = i.unit_id AND u.deleted_at IS NULL \
         WHERE i.deleted_at IS NULL AND (u.id = ANY($1) OR u.name = ANY($1)) ORDER BY i.id";
    let flags = string_list(&body, "unitList");
    capped(&flags)?;
    let sql = if nested { NESTED_SQL } else { DIRECT_SQL };
    named_list_response(&pool, "identityList", sql, &flags).await
}

/// POST /identity/list/unit/sub/direct: identities directly under units.
pub async fn identity_list_unit_sub_direct(
    pool: Extension<Pool>,
    Json(body): Json<Value>,
) -> Result<AxumJson<ActionResult<Value>>, AppError> {
    identity_list_with_units(pool, body, false).await
}

/// POST /identity/list/unit/sub/nested: identities under nested units (recursive CTE).
pub async fn identity_list_unit_sub_nested(
    pool: Extension<Pool>,
    Json(body): Json<Value>,
) -> Result<AxumJson<ActionResult<Value>>, AppError> {
    identity_list_with_units(pool, body, true).await
}

#[cfg(test)]
mod row_to_map_tests {
    use super::{CellKind, cell_kind, int_list, json_key};
    use deadpool_postgres::tokio_postgres::types::Type;

    /// 证伪点：旧实现把任何非 bool 列都当 Option<String> 读，TIMESTAMP 列会 panic。
    /// 分类必须明确「不支持」并由 row_to_map 跳过，而不是当成文本。
    #[test]
    fn timestamp_column_is_not_read_as_string() {
        assert_eq!(cell_kind(&Type::TIMESTAMP), CellKind::Unsupported);
        assert_eq!(cell_kind(&Type::TIMESTAMPTZ), CellKind::Unsupported);
    }

    #[test]
    fn numeric_and_text_columns_have_typed_cells() {
        assert_eq!(cell_kind(&Type::BOOL), CellKind::Bool);
        assert_eq!(cell_kind(&Type::INT2), CellKind::Int2);
        assert_eq!(cell_kind(&Type::INT4), CellKind::Int4);
        assert_eq!(cell_kind(&Type::INT8), CellKind::Int8);
        assert_eq!(cell_kind(&Type::TEXT), CellKind::Text);
        assert_eq!(cell_kind(&Type::VARCHAR), CellKind::Text);
        assert_eq!(cell_kind(&Type::BPCHAR), CellKind::Text);
        assert_eq!(cell_kind(&Type::NAME), CellKind::Text);
        assert_eq!(cell_kind(&Type::UNKNOWN), CellKind::Text);
    }

    /// member_count → memberCount 是唯一的历史重命名；其余列名必须原样。
    #[test]
    fn only_member_count_is_renamed() {
        assert_eq!(json_key("member_count"), "memberCount");
        assert_eq!(json_key("id"), "id");
        assert_eq!(json_key("unit_id"), "unit_id");
        assert_eq!(json_key("level"), "level");
    }

    /// 真实 Row 回归（需要 DATABASE_URL，CI 的 unit-tests job 带 postgres）：
    /// 旧实现「非 bool 一律 Option<String>」在下列任一非文本列上都会运行期
    /// panic（Row::get 是强类型的）。现在支持的类型按真实值输出、NULL 与
    /// 不支持的列（float8 / numeric / timestamp / date）都不进 JSON，且不 panic。
    #[tokio::test]
    async fn real_row_reads_typed_columns_and_skips_unsupported() {
        if !shared::testing::is_db_available().await {
            eprintln!("row_to_map real-row test skipped: no database available");
            return;
        }
        let pool = shared::testing::test_pool();
        let client = pool.get().await.unwrap();
        let row = client
            .query_one(
                "SELECT 1::int2 AS small, 2::int4 AS medium, 3::int8 AS big, \
                        true AS flag, false AS off, 'txt'::text AS label, \
                        'v'::varchar AS vlabel, NULL::text AS missing, \
                        7::int8 AS member_count, 4.5::float8 AS ratio, \
                        now() AS ts, now()::date AS day, 5::numeric AS amount",
                &[],
            )
            .await
            .unwrap();
        let map = super::row_to_map(&row);
        let obj = map.as_object().expect("row_to_map must return an object");
        assert_eq!(obj.get("small"), Some(&serde_json::json!(1)));
        assert_eq!(obj.get("medium"), Some(&serde_json::json!(2)));
        assert_eq!(obj.get("big"), Some(&serde_json::json!(3)));
        assert_eq!(obj.get("flag"), Some(&serde_json::json!(true)));
        assert_eq!(obj.get("off"), Some(&serde_json::json!(false)));
        assert_eq!(obj.get("label"), Some(&serde_json::json!("txt")));
        assert_eq!(obj.get("vlabel"), Some(&serde_json::json!("v")));
        // member_count 是唯一的历史重命名，其它列名原样。
        assert_eq!(obj.get("memberCount"), Some(&serde_json::json!(7)));
        assert!(!obj.contains_key("member_count"));
        // NULL 文本列、不支持的类型列都跳过，而不是写成 null 或 panic。
        for skipped in ["missing", "ratio", "ts", "day", "amount"] {
            assert!(
                !obj.contains_key(skipped),
                "column {skipped} must be skipped, got {map}"
            );
        }
        assert_eq!(obj.len(), 8, "unexpected keys in {map}");
    }

    #[test]
    fn t545_int_list_rejects_non_integer_and_out_of_range() {
        let non_int = serde_json::json!({ "levelList": [1, "x"] });
        assert!(
            int_list(&non_int, "levelList").is_err(),
            "非整数元素不得静默丢弃"
        );
        let overflow = serde_json::json!({ "levelList": [2_147_483_648i64] });
        assert!(
            int_list(&overflow, "levelList").is_err(),
            "超 i32 范围不得环绕"
        );
    }
}
