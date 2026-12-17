// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! plan002 U2 收尾 (part 3): person 剩余 27 个端点。
//!
//! 对齐 PersonAction 其余方法：
//! login/after、login/recent、pair/identity、detail、各 object 变体、
//! person sub/sup direct/nested、unit sub/nested(+like)、personattribute 关联查询。
//! 约定沿用 endpoints.rs 模块注释；GET /person/{flag} 由 control crate
//! 占用（同 method+path 冲突），本模块不注册。
//!
//! 契约说明：
//! - lastLoginTime 语义由 x_org_login_record(login_time) 提供，date 参数以
//!   $N::timestamp 显式转换后参与比较，非法格式返回 400；
//! - 所有批量入口 capped(≤100) + normalize_flags 归一化查重。

use axum::{
    Json as AxumJson,
    extract::{Extension, Json, Path},
};
use deadpool_postgres::Pool;
use serde_json::Value;
use shared::{error::AppError, response::ActionResult};

use crate::endpoints::{
    PICK_ANY, bool_field, capped, named_list, normalize_flags, ok_json, ok_legacy_list, row_to_map,
    string_field, string_list,
};

// ── 登录相关（x_org_login_record 提供 lastLoginTime 语义） ───────────────────

const LOGIN_AFTER_IDS_SQL: &str = "SELECT DISTINCT p.id FROM x_org_person p \
     JOIN x_org_login_record lr ON lr.person_id = p.id \
     WHERE p.deleted_at IS NULL AND lr.login_time > $1::timestamp ORDER BY p.id";
const LOGIN_AFTER_OBJ_SQL: &str = "SELECT DISTINCT p.id, p.name, p.unit_id FROM x_org_person p \
     JOIN x_org_login_record lr ON lr.person_id = p.id \
     WHERE p.deleted_at IS NULL AND lr.login_time > $1::timestamp ORDER BY p.id";

async fn login_after(
    pool: Extension<Pool>,
    body: Value,
    objects: bool,
) -> Result<AxumJson<ActionResult<Value>>, AppError> {
    let Some(date) = string_field(&body, "date") else {
        // 既定契约：date 为 null 时返回空 Wo.personList
        return Ok(AxumJson(ActionResult::legacy_success(
            named_list("personList", &[]),
            0,
            0,
        )));
    };
    let client = shared::db::acquire(&pool).await?;
    let sql = if objects {
        LOGIN_AFTER_OBJ_SQL
    } else {
        LOGIN_AFTER_IDS_SQL
    };
    let rows = match client.query(sql, &[&date]).await {
        Ok(rows) => rows,
        // 非法日期文本在 PG 侧触发 invalid_text_representation
        Err(e)
            if e.code()
                == Some(
                    &deadpool_postgres::tokio_postgres::error::SqlState::INVALID_DATETIME_FORMAT,
                ) =>
        {
            return Err(AppError::BadRequest(format!("invalid date: {date}")));
        }
        Err(_) => return Err(AppError::Internal),
    };
    if objects {
        let data: Vec<Value> = rows.iter().map(row_to_map).collect();
        ok_legacy_list(data.len(), data)
    } else {
        let list: Vec<String> = rows.iter().map(|r| r.get(0)).collect();
        Ok(AxumJson(ActionResult::legacy_success(
            named_list("personList", &list),
            list.len() as i64,
            0,
        )))
    }
}

/// POST /person/list/login/after (ActionListLoginAfter)。
pub async fn person_list_login_after(
    pool: Extension<Pool>,
    Json(body): Json<Value>,
) -> Result<AxumJson<ActionResult<Value>>, AppError> {
    login_after(pool, body, false).await
}

/// POST /person/list/login/after/object。
pub async fn person_list_login_after_object(
    pool: Extension<Pool>,
    Json(body): Json<Value>,
) -> Result<AxumJson<ActionResult<Value>>, AppError> {
    login_after(pool, body, true).await
}

const LOGIN_RECENT_IDS_SQL: &str = "SELECT p.id, MAX(lr.login_time) AS last_login \
     FROM x_org_person p JOIN x_org_login_record lr ON lr.person_id = p.id \
     WHERE p.deleted_at IS NULL GROUP BY p.id ORDER BY last_login DESC";
const LOGIN_RECENT_OBJ_SQL: &str = "SELECT p.id, p.name, p.unit_id, MAX(lr.login_time) AS last_login \
     FROM x_org_person p JOIN x_org_login_record lr ON lr.person_id = p.id \
     WHERE p.deleted_at IS NULL GROUP BY p.id, p.name, p.unit_id ORDER BY last_login DESC";

async fn login_recent(
    pool: Extension<Pool>,
    body: Value,
    objects: bool,
) -> Result<AxumJson<ActionResult<Value>>, AppError> {
    let count = body.get("count").and_then(|v| v.as_i64()).unwrap_or(0);
    let limit: Option<i64> = if count > 0 {
        Some(count.min(10_000))
    } else {
        None
    };
    let client = shared::db::acquire(&pool).await?;
    let base = if objects {
        LOGIN_RECENT_OBJ_SQL
    } else {
        LOGIN_RECENT_IDS_SQL
    };
    // last_login 是 TIMESTAMP：row_to_map 按类型跳过不支持的列（不会当 String 读而 panic）。
    let sql = match limit {
        Some(_) => format!("{base} LIMIT $1"),
        None => base.to_string(),
    };
    let rows = if limit.is_some() {
        client
            .query(&sql, &[&limit])
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
    } else {
        client
            .query(&sql, &[])
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
    };
    if objects {
        let data: Vec<Value> = rows.iter().map(row_to_map).collect();
        ok_legacy_list(data.len(), data)
    } else {
        let list: Vec<String> = rows.iter().map(|r| r.get(0)).collect();
        Ok(AxumJson(ActionResult::legacy_success(
            named_list("personList", &list),
            list.len() as i64,
            0,
        )))
    }
}

/// POST /person/list/login/recent (ActionListLoginRecent)。
pub async fn person_list_login_recent(
    pool: Extension<Pool>,
    Json(body): Json<Value>,
) -> Result<AxumJson<ActionResult<Value>>, AppError> {
    login_recent(pool, body, false).await
}

/// POST /person/list/login/recent/object。
pub async fn person_list_login_recent_object(
    pool: Extension<Pool>,
    Json(body): Json<Value>,
) -> Result<AxumJson<ActionResult<Value>>, AppError> {
    login_recent(pool, body, true).await
}

// ── pair / detail ─────────────────────────────────────────────────────────────

/// POST /person/list/pair/identity (ActionListPairIdentity)：
/// 输入顺序保持的 identity→person 配对，未命中 person 为 null。
pub async fn person_list_pair_identity(
    pool: Extension<Pool>,
    Json(body): Json<Value>,
) -> Result<AxumJson<ActionResult<Value>>, AppError> {
    let flags = normalize_flags(string_list(&body, "identityList"));
    capped(&flags)?;
    if flags.is_empty() {
        return Ok(AxumJson(ActionResult::legacy_success(
            Value::Object(serde_json::Map::from_iter([(
                "identityPersonPairList".to_string(),
                Value::Array(vec![]),
            )])),
            0,
            0,
        )));
    }
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            &format!(
                "SELECT id, name, person_id FROM x_org_identity \
                 WHERE deleted_at IS NULL AND {}",
                PICK_ANY
            ),
            &[&flags],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let pairs: Vec<Value> = flags
        .iter()
        .map(|flag| {
            let hit = rows
                .iter()
                .find(|r| r.get::<_, String>("id") == *flag || r.get::<_, String>("name") == *flag);
            let person = hit.and_then(|r| r.get::<_, Option<String>>("person_id"));
            let mut m = serde_json::Map::new();
            m.insert("identity".to_string(), Value::String(flag.clone()));
            m.insert(
                "person".to_string(),
                person.map(Value::String).unwrap_or(Value::Null),
            );
            Value::Object(m)
        })
        .collect();
    let count = pairs.len() as i64;
    Ok(AxumJson(ActionResult::legacy_success(
        Value::Object(serde_json::Map::from_iter([(
            "identityPersonPairList".to_string(),
            Value::Array(pairs),
        )])),
        count,
        0,
    )))
}

/// POST /person/detail/{flag} (ActionDetail)：人员 + 身份/组织(含递归上级)/
/// 职务/群组(含递归上级)/角色/个人属性。fetch* 开关默认 true，显式 false 时清空对应列表。
pub async fn person_detail_flag(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(flag): Path<String>,
    body: Option<Json<Value>>,
) -> Result<AxumJson<ActionResult<Value>>, AppError> {
    // t114：本端点投影 mobile/email，必须凭会话；匿名一律 401（列/JOIN/投影不变）。
    crate::require_session(session)?;
    let fetch = |k: &str| {
        body.as_ref()
            .map(|Json(b)| bool_field(b, k, true))
            .unwrap_or(true)
    };
    let f_unit = fetch("fetchUnit");
    let f_duty = fetch("fetchUnitDuty");
    let f_group = fetch("fetchGroup");
    let f_role = fetch("fetchRole");
    let f_attr = fetch("fetchPersonAttribute");
    let f_id = fetch("fetchIdentity");

    let client = shared::db::acquire(&pool).await?;
    // 原先 resolve_person_ids(flag) 取 id + 末尾再按 id SELECT 一次 x_org_person =
    // 对同一张表两查。合并为单条按 (id OR name) 命中取整行，pid 取自该行；"首个匹配"
    // 语义保留（加 ORDER BY id 使其确定）。身份/职务/群组/角色链有真实数据依赖
    // （duty←identity、role←group），不并发；仅消除这处同表冗余二查。
    let person_rows = client
        .query(
            "SELECT p.id, p.name, p.unit_id, p.mobile, p.email, \
                    COALESCE(p.person, '') AS \"person\", \
                    COALESCE(u.name, '') AS \"unitName\" FROM x_org_person p \
             LEFT JOIN x_org_unit u ON u.id = p.unit_id AND u.deleted_at IS NULL \
             WHERE p.deleted_at IS NULL AND (p.id = $1 OR p.name = $1) ORDER BY p.id LIMIT 1",
            &[&flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(pid) = person_rows.first().map(|r| r.get::<_, String>("id")) else {
        return ok_json(Value::Object(serde_json::Map::new()));
    };

    let empty: Vec<String> = vec![];
    let need_identity_chain = f_id || f_unit || f_duty || f_group || f_role;
    let identity_ids: Vec<String> = if need_identity_chain {
        client
            .query(
                "SELECT id FROM x_org_identity WHERE deleted_at IS NULL AND person_id = $1 ORDER BY id",
                &[&pid],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
            .iter()
            .map(|r| r.get(0))
            .collect()
    } else {
        empty.clone()
    };

    let unit_ids: Vec<String> = if f_unit && !identity_ids.is_empty() {
        client
            .query(
                "WITH RECURSIVE sup AS (\
                     SELECT id, parent_id FROM x_org_unit \
                     WHERE deleted_at IS NULL AND id IN (\
                         SELECT DISTINCT unit_id FROM x_org_identity \
                         WHERE deleted_at IS NULL AND person_id = $1 AND unit_id IS NOT NULL)\
                     UNION \
                     SELECT u.id, u.parent_id FROM x_org_unit u JOIN sup s ON s.parent_id = u.id \
                     WHERE u.deleted_at IS NULL) \
                 SELECT id FROM sup ORDER BY id",
                &[&pid],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
            .iter()
            .map(|r| r.get(0))
            .collect()
    } else {
        empty.clone()
    };

    let duty_ids: Vec<String> = if f_duty && !identity_ids.is_empty() {
        client
            .query(
                "SELECT id FROM x_org_duty WHERE deleted_at IS NULL AND identity_id = ANY($1) ORDER BY id",
                &[&identity_ids],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
            .iter()
            .map(|r| r.get(0))
            .collect()
    } else {
        empty.clone()
    };

    let group_ids: Vec<String> = if f_group {
        client
            .query(
                "WITH RECURSIVE hit AS (\
                     SELECT g.id, g.parent_id FROM x_org_group g \
                     JOIN x_org_group_member m ON m.group_id = g.id \
                     WHERE g.deleted_at IS NULL AND m.person_id = $1 \
                     UNION \
                     SELECT pg.id, pg.parent_id FROM x_org_group pg \
                     JOIN hit h ON h.parent_id = pg.id WHERE pg.deleted_at IS NULL) \
                 SELECT id FROM hit ORDER BY id",
                &[&pid],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
            .iter()
            .map(|r| r.get(0))
            .collect()
    } else {
        empty.clone()
    };

    let role_ids: Vec<String> = if f_role && !group_ids.is_empty() {
        client
            .query(
                "SELECT DISTINCT r.id FROM x_org_role r \
                 JOIN x_org_group_role gr ON gr.role_id = r.id \
                 WHERE r.deleted_at IS NULL AND gr.group_id = ANY($1) ORDER BY r.id",
                &[&group_ids],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
            .iter()
            .map(|r| r.get(0))
            .collect()
    } else {
        empty.clone()
    };

    let attr_ids: Vec<String> = if f_attr {
        client
            .query(
                "SELECT id FROM x_org_person_attribute WHERE deleted_at IS NULL AND person_id = $1 ORDER BY id",
                &[&pid],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
            .iter()
            .map(|r| r.get(0))
            .collect()
    } else {
        empty.clone()
    };

    let mut data = row_to_map(&person_rows[0]);
    let arr = |mut v: Vec<String>| {
        v.sort();
        v.dedup();
        Value::Array(v.into_iter().map(Value::String).collect())
    };
    if let Value::Object(ref mut m) = data {
        m.insert("distinguishedName".to_string(), Value::String(pid));
        // 前端 PersonDetailView 的手机号读的是 detail.cell ?? detail.phone，而库内
        // 列名为 mobile（person_cols(pii) 亦然）。此处从 mobile 派生 cell 别名，
        // 值恒为真实列值；mobile 为 NULL 时 row_to_map 已省略该键，cell 一并省略。
        if let Some(mobile) = m.get("mobile").cloned() {
            m.insert("cell".to_string(), mobile);
        }
        m.insert(
            "identityList".to_string(),
            if f_id {
                arr(identity_ids)
            } else {
                Value::Array(vec![])
            },
        );
        m.insert(
            "unitList".to_string(),
            if f_unit {
                arr(unit_ids)
            } else {
                Value::Array(vec![])
            },
        );
        m.insert(
            "unitDutyList".to_string(),
            if f_duty {
                arr(duty_ids)
            } else {
                Value::Array(vec![])
            },
        );
        m.insert(
            "groupList".to_string(),
            if f_group {
                arr(group_ids)
            } else {
                Value::Array(vec![])
            },
        );
        m.insert(
            "roleList".to_string(),
            if f_role {
                arr(role_ids)
            } else {
                Value::Array(vec![])
            },
        );
        m.insert(
            "personAttributeList".to_string(),
            if f_attr {
                arr(attr_ids)
            } else {
                Value::Array(vec![])
            },
        );
    }
    ok_json(data)
}

// ── group / identity / role 的 object 变体 ────────────────────────────────────

/// POST /person/list/group/object (ActionListWithGroupObject)。
pub async fn person_list_group_object(
    pool: Extension<Pool>,
    Json(body): Json<Value>,
) -> Result<AxumJson<ActionResult<Value>>, AppError> {
    const SQL: &str = "SELECT DISTINCT p.id, p.name, p.unit_id FROM x_org_person p \
         JOIN x_org_group_member m ON m.person_id = p.id \
         JOIN x_org_group g ON g.id = m.group_id AND g.deleted_at IS NULL \
         WHERE p.deleted_at IS NULL AND (g.id = ANY($1) OR g.name = ANY($1)) ORDER BY p.id";
    person_flag_objects(pool, body, "groupList", SQL).await
}

/// POST /person/list/identity/object (ActionListWithIdentityObject)。
pub async fn person_list_identity_object(
    pool: Extension<Pool>,
    Json(body): Json<Value>,
) -> Result<AxumJson<ActionResult<Value>>, AppError> {
    const SQL: &str = "SELECT DISTINCT p.id, p.name, p.unit_id FROM x_org_person p \
         JOIN x_org_identity i ON i.person_id = p.id AND i.deleted_at IS NULL \
         WHERE p.deleted_at IS NULL AND (i.id = ANY($1) OR i.name = ANY($1)) ORDER BY p.id";
    person_flag_objects(pool, body, "identityList", SQL).await
}

/// POST /person/list/role/object (ActionListWithRoleObject)。
pub async fn person_list_role_object(
    pool: Extension<Pool>,
    Json(body): Json<Value>,
) -> Result<AxumJson<ActionResult<Value>>, AppError> {
    const SQL: &str = "SELECT DISTINCT p.id, p.name, p.unit_id FROM x_org_person p \
         JOIN x_org_group_member m ON m.person_id = p.id \
         JOIN x_org_group_role gr ON gr.group_id = m.group_id \
         JOIN x_org_role r ON r.id = gr.role_id AND r.deleted_at IS NULL \
         WHERE p.deleted_at IS NULL AND (r.id = ANY($1) OR r.name = ANY($1)) ORDER BY p.id";
    person_flag_objects(pool, body, "roleList", SQL).await
}

async fn person_flag_objects(
    pool: Extension<Pool>,
    body: Value,
    key: &str,
    sql: &str,
) -> Result<AxumJson<ActionResult<Value>>, AppError> {
    let flags = normalize_flags(string_list(&body, key));
    capped(&flags)?;
    if flags.is_empty() {
        return ok_legacy_list(0, vec![]);
    }
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(sql, &[&flags])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows.iter().map(row_to_map).collect();
    ok_legacy_list(data.len(), data)
}

// ── personattribute 关联查询 ──────────────────────────────────────────────────

const ATTR_PERSON_BASE: &str = "FROM x_org_person p \
     JOIN x_org_person_attribute a ON a.person_id = p.id AND a.deleted_at IS NULL \
     WHERE p.deleted_at IS NULL AND a.attribute_key = $1 \
       AND ($2::text IS NULL OR a.attribute_value = $2)";

/// POST /person/list/personattribute (ActionListWithPersonAttribute，
/// Wi{name, attribute})：拥有指定属性名(与可选属性值)的人员。
pub async fn person_list_personattribute(
    pool: Extension<Pool>,
    Json(body): Json<Value>,
) -> Result<AxumJson<ActionResult<Value>>, AppError> {
    attr_persons(pool, body, false).await
}

/// POST /person/list/personattribute/object。
pub async fn person_list_personattribute_object(
    pool: Extension<Pool>,
    Json(body): Json<Value>,
) -> Result<AxumJson<ActionResult<Value>>, AppError> {
    attr_persons(pool, body, true).await
}

async fn attr_persons(
    pool: Extension<Pool>,
    body: Value,
    objects: bool,
) -> Result<AxumJson<ActionResult<Value>>, AppError> {
    let Some(name) = string_field(&body, "name") else {
        // 既定契约：name 为空直接返回空结果
        return Ok(AxumJson(ActionResult::legacy_success(
            named_list("personList", &[]),
            0,
            0,
        )));
    };
    let attribute = string_field(&body, "attribute");
    let select = if objects {
        "SELECT DISTINCT p.id, p.name, p.unit_id"
    } else {
        "SELECT DISTINCT p.id"
    };
    let sql = format!("{select} {ATTR_PERSON_BASE} ORDER BY p.id");
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(&sql, &[&name, &attribute])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if objects {
        let data: Vec<Value> = rows.iter().map(row_to_map).collect();
        ok_legacy_list(data.len(), data)
    } else {
        let list: Vec<String> = rows.iter().map(|r| r.get(0)).collect();
        Ok(AxumJson(ActionResult::legacy_success(
            named_list("personList", &list),
            list.len() as i64,
            0,
        )))
    }
}

// ── 个人的下级/上级（经由身份所在组织的树形关系） ─────────────────────────────

/// 种子：给定人员的身份所在组织。
const SEED_UNITS_OF_PERSONS: &str = "SELECT DISTINCT i.unit_id FROM x_org_identity i \
     JOIN x_org_person p ON p.id = i.person_id AND p.deleted_at IS NULL \
     WHERE i.deleted_at IS NULL AND i.unit_id IS NOT NULL AND (p.id = ANY($1) OR p.name = ANY($1))";

const PERSON_SUB_DIRECT_TPL: &str = "SELECT DISTINCT p.id, p.name, p.unit_id FROM x_org_person p \
     JOIN x_org_unit u ON u.id = p.unit_id AND u.deleted_at IS NULL \
     WHERE p.deleted_at IS NULL AND u.parent_id IN ({SEED}) ORDER BY p.id";

const PERSON_SUB_NESTED_TPL: &str = "WITH RECURSIVE seeds AS ({SEED}), \
     sub AS (SELECT u.id FROM x_org_unit u JOIN seeds s ON u.parent_id = s.id WHERE u.deleted_at IS NULL \
             UNION \
             SELECT u2.id FROM x_org_unit u2 JOIN sub ON u2.parent_id = sub.id WHERE u2.deleted_at IS NULL) \
     SELECT DISTINCT p.id, p.name, p.unit_id FROM x_org_person p \
     JOIN sub ON sub.id = p.unit_id WHERE p.deleted_at IS NULL ORDER BY p.id";

const PERSON_SUP_DIRECT_TPL: &str = "WITH seeds AS ({SEED}), \
     pars AS (SELECT par.parent_id AS pid FROM x_org_unit par \
              JOIN seeds s ON s.unit_id = par.id AND par.parent_id IS NOT NULL \
              WHERE par.deleted_at IS NULL) \
     SELECT DISTINCT p.id, p.name, p.unit_id FROM x_org_person p \
     JOIN x_org_unit u ON u.id = p.unit_id AND u.deleted_at IS NULL \
     WHERE p.deleted_at IS NULL AND u.id IN (SELECT pid FROM pars) ORDER BY p.id";

const PERSON_SUP_NESTED_TPL: &str = "WITH RECURSIVE seeds AS ({SEED}), \
     sup AS (SELECT u.id, u.parent_id FROM x_org_unit u JOIN seeds s ON u.parent_id = s.unit_id \
             WHERE u.deleted_at IS NULL \
             UNION \
             SELECT pu.id, pu.parent_id FROM x_org_unit pu JOIN sup ON sup.parent_id = pu.id \
             WHERE pu.deleted_at IS NULL) \
     SELECT DISTINCT p.id, p.name, p.unit_id FROM x_org_person p \
     JOIN sup ON sup.id = p.unit_id WHERE p.deleted_at IS NULL ORDER BY p.id";

macro_rules! person_tree_endpoint {
    ($fn_name:ident, $tpl:expr, $objects:expr) => {
        pub async fn $fn_name(
            pool: Extension<Pool>,
            Json(body): Json<Value>,
        ) -> Result<AxumJson<ActionResult<Value>>, AppError> {
            person_tree_scope(pool, body, $tpl, $objects).await
        }
    };
}

async fn person_tree_scope(
    pool: Extension<Pool>,
    body: Value,
    template: &str,
    objects: bool,
) -> Result<AxumJson<ActionResult<Value>>, AppError> {
    let flags = normalize_flags(string_list(&body, "personList"));
    capped(&flags)?;
    if flags.is_empty() {
        return ok_legacy_list(0, vec![]);
    }
    let sql = template.replace("{SEED}", SEED_UNITS_OF_PERSONS);
    let select_sql = if objects {
        sql
    } else {
        sql.replacen(
            "SELECT DISTINCT p.id, p.name, p.unit_id",
            "SELECT DISTINCT p.id",
            1,
        )
    };
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(&select_sql, &[&flags])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if objects {
        let data: Vec<Value> = rows.iter().map(row_to_map).collect();
        ok_legacy_list(data.len(), data)
    } else {
        let list: Vec<String> = rows.iter().map(|r| r.get(0)).collect();
        Ok(AxumJson(ActionResult::legacy_success(
            named_list("personList", &list),
            list.len() as i64,
            0,
        )))
    }
}

person_tree_endpoint!(person_list_person_sub_direct, PERSON_SUB_DIRECT_TPL, false);
person_tree_endpoint!(
    person_list_person_sub_direct_object,
    PERSON_SUB_DIRECT_TPL,
    true
);
person_tree_endpoint!(person_list_person_sub_nested, PERSON_SUB_NESTED_TPL, false);
person_tree_endpoint!(
    person_list_person_sub_nested_object,
    PERSON_SUB_NESTED_TPL,
    true
);
person_tree_endpoint!(person_list_person_sup_direct, PERSON_SUP_DIRECT_TPL, false);
person_tree_endpoint!(
    person_list_person_sup_direct_object,
    PERSON_SUP_DIRECT_TPL,
    true
);
person_tree_endpoint!(person_list_person_sup_nested, PERSON_SUP_NESTED_TPL, false);
person_tree_endpoint!(
    person_list_person_sup_nested_object,
    PERSON_SUP_NESTED_TPL,
    true
);

// ── 组织成员（direct / nested / like × id/object） ────────────────────────────

const UNIT_SEEDS_SQL: &str =
    "SELECT id FROM x_org_unit WHERE deleted_at IS NULL AND (id = ANY($1) OR name = ANY($1))";

const UNIT_SUB_DIRECT_PERSONS_TPL: &str = "SELECT DISTINCT p.id, p.name, p.unit_id \
     FROM x_org_person p JOIN x_org_unit u ON u.id = p.unit_id AND u.deleted_at IS NULL \
     WHERE p.deleted_at IS NULL AND u.parent_id IN ({SEED}){FILTER} ORDER BY p.id";

const UNIT_SUB_NESTED_PERSONS_TPL: &str = "WITH RECURSIVE sub AS ({RECURSIVE_SEEDS}) \
     SELECT DISTINCT p.id, p.name, p.unit_id \
     FROM x_org_person p JOIN x_org_unit u ON u.id = p.unit_id AND u.deleted_at IS NULL \
     WHERE p.deleted_at IS NULL AND u.id IN (SELECT id FROM sub){FILTER} ORDER BY p.id";

const UNIT_RECURSIVE_SEEDS_SQL: &str = "\
     SELECT id FROM x_org_unit WHERE deleted_at IS NULL AND (id = ANY($1) OR name = ANY($1)) \
     UNION \
     SELECT u.id FROM x_org_unit u JOIN sub s ON u.parent_id = s.id WHERE u.deleted_at IS NULL";

macro_rules! person_unit_endpoint {
    ($fn_name:ident, $tpl:expr, $like:expr, $objects:expr) => {
        pub async fn $fn_name(
            pool: Extension<Pool>,
            Json(body): Json<Value>,
        ) -> Result<AxumJson<ActionResult<Value>>, AppError> {
            person_of_units(pool, body, $tpl, $like, $objects).await
        }
    };
}

async fn person_of_units(
    pool: Extension<Pool>,
    body: Value,
    template: &str,
    like: bool,
    objects: bool,
) -> Result<AxumJson<ActionResult<Value>>, AppError> {
    let flags = normalize_flags(string_list(&body, "unitList"));
    capped(&flags)?;
    if flags.is_empty() {
        return ok_legacy_list(0, vec![]);
    }
    let key = if like {
        string_field(&body, "key").map(|s| shared::db::escape_like(&s))
    } else {
        None
    };
    let filter = if like {
        " AND ($2::text IS NULL OR p.name ILIKE '%' || $2 || '%')"
    } else {
        ""
    };
    let sql = template
        .replace("{RECURSIVE_SEEDS}", UNIT_RECURSIVE_SEEDS_SQL)
        .replace("{SEED}", UNIT_SEEDS_SQL)
        .replace("{FILTER}", filter);
    let final_sql = if objects {
        sql
    } else {
        sql.replacen(
            "SELECT DISTINCT p.id, p.name, p.unit_id",
            "SELECT DISTINCT p.id",
            1,
        )
    };
    let client = shared::db::acquire(&pool).await?;
    let rows = if like {
        client
            .query(&final_sql, &[&flags, &key])
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
    } else {
        client
            .query(&final_sql, &[&flags])
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
    };
    if objects {
        let data: Vec<Value> = rows.iter().map(row_to_map).collect();
        ok_legacy_list(data.len(), data)
    } else {
        let list: Vec<String> = rows.iter().map(|r| r.get(0)).collect();
        Ok(AxumJson(ActionResult::legacy_success(
            named_list("personList", &list),
            list.len() as i64,
            0,
        )))
    }
}

person_unit_endpoint!(
    person_list_unit_sub_direct,
    UNIT_SUB_DIRECT_PERSONS_TPL,
    false,
    false
);
person_unit_endpoint!(
    person_list_unit_sub_direct_object,
    UNIT_SUB_DIRECT_PERSONS_TPL,
    false,
    true
);
person_unit_endpoint!(
    person_list_unit_sub_nested,
    UNIT_SUB_NESTED_PERSONS_TPL,
    false,
    false
);
person_unit_endpoint!(
    person_list_unit_sub_nested_object,
    UNIT_SUB_NESTED_PERSONS_TPL,
    false,
    true
);
person_unit_endpoint!(
    person_list_unit_sub_direct_like,
    UNIT_SUB_DIRECT_PERSONS_TPL,
    true,
    false
);
person_unit_endpoint!(
    person_list_unit_sub_direct_like_object,
    UNIT_SUB_DIRECT_PERSONS_TPL,
    true,
    true
);
person_unit_endpoint!(
    person_list_unit_sub_nested_like,
    UNIT_SUB_NESTED_PERSONS_TPL,
    true,
    false
);
person_unit_endpoint!(
    person_list_unit_sub_nested_like_object,
    UNIT_SUB_NESTED_PERSONS_TPL,
    true,
    true
);

// t171：人员详情须把 x_org_person.person（组织人员与登录账号的关联列）透出为
// 恒存在的键。未关联时为空串而不是键缺失，前端据此显示「未关联账号」，
// 不能拿 x_org_person.id（UUID）冒充账号。x_org_person.person 是真列
// （migrations/033_add_missing_assemble_columns.sql:61）。
#[cfg(test)]
mod t171_tests {
    use axum::Extension;
    use axum::body::Body;
    use axum::http::{Method, Request, StatusCode};
    use serde_json::Value;
    use shared::testing::{is_db_available, test_pool, test_session};
    use tower::util::ServiceExt;

    async fn detail(
        pool: &deadpool_postgres::Pool,
        flag: &str,
        with_session: bool,
    ) -> (StatusCode, Value) {
        let mut app = crate::router(pool.clone());
        if with_session {
            // express router 不挂认证中间件；t114 起 handler 自己要求会话。
            app = app.layer(Extension(test_session("t171-session")));
        }
        let resp = app
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri(format!("/person/detail/{flag}"))
                    .header("content-type", "application/json")
                    .body(Body::from("{}"))
                    .unwrap(),
            )
            .await
            .unwrap();
        let status = resp.status();
        let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
            .await
            .unwrap();
        (
            status,
            serde_json::from_slice::<Value>(&bytes).unwrap_or(Value::Null),
        )
    }

    #[tokio::test]
    async fn t171_person_detail_exposes_person_account_column() {
        if !is_db_available().await {
            return;
        }
        let pool = test_pool();
        let client = pool.get().await.unwrap();
        client
            .execute("DELETE FROM x_org_person WHERE id LIKE 't171-%'", &[])
            .await
            .unwrap();
        // 已关联账号的人：所有既有投影列都有值（unit_id 故意指向不存在的部门，
        // unitName 仍以空串存在，不影响键齐全断言）。
        client
            .execute(
                "INSERT INTO x_org_person (id, name, mobile, email, unit_id, person) \
                 VALUES ($1, $2, $3, $4, $5, $6)",
                &[
                    &"t171-linked",
                    &"t171-linked-name",
                    &"t171-mobile",
                    &"t171@example.com",
                    &"t171-unit",
                    &"t171-account",
                ],
            )
            .await
            .unwrap();
        // 未关联账号的人：person 为 NULL。
        client
            .execute(
                "INSERT INTO x_org_person (id, name) VALUES ($1, $2)",
                &[&"t171-unlinked", &"t171-unlinked-name"],
            )
            .await
            .unwrap();

        // 匿名一律 401。
        let (anon_status, _) = detail(&pool, "t171-linked", false).await;
        assert_eq!(anon_status, StatusCode::UNAUTHORIZED);

        let (status, linked) = detail(&pool, "t171-linked", true).await;
        assert_eq!(status, StatusCode::OK);
        let linked = &linked["data"];
        assert_eq!(linked["person"], Value::String("t171-account".into()));
        for key in [
            "id",
            "name",
            "unit_id",
            "mobile",
            "email",
            "unitName",
            "distinguishedName",
            "identityList",
            "unitList",
            "unitDutyList",
            "groupList",
            "roleList",
            "personAttributeList",
        ] {
            assert!(
                linked.get(key).is_some(),
                "missing existing key {key}: {linked}"
            );
        }

        let (status, unlinked) = detail(&pool, "t171-unlinked", true).await;
        assert_eq!(status, StatusCode::OK);
        let unlinked = &unlinked["data"];
        assert!(
            unlinked.get("person").is_some(),
            "person key must exist even when the column is NULL: {unlinked}"
        );
        assert_eq!(unlinked["person"], Value::String(String::new()));

        client
            .execute("DELETE FROM x_org_person WHERE id LIKE 't171-%'", &[])
            .await
            .unwrap();
        assert_eq!(
            client
                .query_one(
                    "SELECT COUNT(*) FROM x_org_person WHERE id LIKE 't171-%'",
                    &[]
                )
                .await
                .unwrap()
                .get::<_, i64>(0),
            0
        );
    }
}
