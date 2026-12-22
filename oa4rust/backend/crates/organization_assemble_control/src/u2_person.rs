// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::u2_helpers::*;
use axum::{
    Json,
    extract::{Extension, Path},
};
use deadpool_postgres::Pool;
use serde_json::Value;
use shared::error::AppError;

type PgRow = deadpool_postgres::tokio_postgres::Row;

const PERSON_TABLE: &str = "x_org_person";
const PERSON_COLS: &str = "id, name, mobile, email, unit_id, icon, status, status_des, creator, create_time::text, person";
/// DISTINCT + JOIN 场景专用：裸列名在多表（x_org_group_member/sub_groups/auth_person_role
/// 均含 id）下歧义（42702 → 500，O10 PG 日志实证），必须带 `p.` 前缀。
const PERSON_COLS_P: &str = "p.id, p.name, p.mobile, p.email, p.unit_id, p.icon, p.status, p.status_des, p.creator, p.create_time::text, p.person";

/// 人员读归属谓词（写进 SQL WHERE，NULL fail-closed）：
/// 行的 `creator` 为本人，或调用者具备 admin 角色。
/// `creator_col` 允许调用方传 `p.creator` 以适配多表 JOIN；`actor_ph` 传占位符（如 `$2`）。
pub(crate) fn owner_scope(creator_col: &str, actor_ph: &str) -> String {
    format!(
        "({creator_col} = {actor_ph} OR EXISTS(\
           SELECT 1 FROM auth_person ap \
             JOIN auth_person_role apr ON apr.person_id = ap.id \
             JOIN auth_role ar ON ar.id = apr.role_id \
            WHERE ap.id = {} \
              AND ar.name = 'admin' AND ar.deleted_at IS NULL AND ar.disable = false))",
        shared::identity::resolve_expr(actor_ph)
    )
}

#[allow(non_snake_case)]
pub async fn resolve_person_id(
    client: &deadpool_postgres::Client,
    flag: &str,
) -> Result<Option<String>, AppError> {
    resolve_generic_id(client, PERSON_TABLE, flag).await
}

/// 团队负责人标识 → 会话身份（auth_person.unique_id）。
///
/// 口径与读端 GET /org/team/members 一致：leader_id 只存会话身份
/// （Session.person_unique，即 auth_person.unique_id），从不存 x_org_person.id。
/// 接受的标识：
/// - 会话身份：auth_person.unique_id 或 auth_person.id → 直接得到 unique_id；
/// - 组织人员：x_org_person.id 或 name → 关联列 x_org_person.person 优先于 mobile/email 映射。
///
/// 返回 (unique_id, 组织人员行 id)。组织人员行 id 仅在能从 x_org_person 定位时给出，
/// 供成员归属校验使用；映射不到或命中多条时返回 400，绝不静默写入读端匹配不上的值。
pub(crate) async fn resolve_team_leader(
    client: &deadpool_postgres::Client,
    flag: &str,
) -> Result<Option<(String, Option<String>)>, AppError> {
    let flag = flag.trim();
    if flag.is_empty() {
        return Ok(None);
    }
    // 1) 会话身份口径优先：unique_id 或 auth_person.id。t178：两列独立唯一键，
    //    先解析再比较；跨列碰撞判歧义并 400，绝不静默取任意一行。
    let lookup = client
        .query_one(shared::identity::IDENTITY_LOOKUP_SQL, &[&flag])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let by_unique_id: Option<String> = lookup
        .try_get("by_unique_id")
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let by_id: Option<String> = lookup
        .try_get("by_id")
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let auth = match shared::identity::classify(by_unique_id, by_id) {
        shared::identity::IdentityResolution::Ambiguous => {
            return Err(AppError::BadRequest(format!(
                "newLeaderId {flag} is ambiguous: it matches one person's unique_id and another person's id"
            )));
        }
        shared::identity::IdentityResolution::Resolved(person_id) => client
            .query_opt(
                "SELECT unique_id FROM auth_person WHERE id = $1 AND deleted_at IS NULL",
                &[&person_id],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?,
        shared::identity::IdentityResolution::NotFound => None,
    };
    if let Some(row) = auth {
        let unique_id: String = row.get(0);
        let org = client
            .query_opt(
                "SELECT id FROM x_org_person WHERE id = $1 AND deleted_at IS NULL",
                &[&flag],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
        return Ok(Some((unique_id, org.map(|r| r.get::<_, String>(0)))));
    }
    // 2) 组织人员口径：x_org_person.id 或 name → 显式映射成会话身份。
    let org_rows = client
        .query(
            "SELECT id, mobile, email, person FROM x_org_person \
             WHERE (id = $1 OR name = $1) AND deleted_at IS NULL \
             ORDER BY (id = $1) DESC, id LIMIT 2",
            &[&flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let org = match org_rows.len() {
        0 => return Ok(None),
        1 => &org_rows[0],
        _ => {
            return Err(AppError::BadRequest(format!(
                "newLeaderId {flag} is ambiguous: several organization persons match, pass an exact id"
            )));
        }
    };
    let org_id: String = org.get("id");
    // 关联列优先：person 存的就是 auth_person.unique_id，命中即用，不必再依赖
    // mobile/email 的巧合重叠（真库 26 行 person 全 NULL 时自然落到下面的回落链）。
    let linked: String = org.get::<_, Option<String>>("person").unwrap_or_default();
    if !linked.is_empty() {
        let hit = client
            .query_opt(
                "SELECT unique_id FROM auth_person WHERE unique_id = $1 AND deleted_at IS NULL",
                &[&linked],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
        if let Some(row) = hit {
            return Ok(Some((row.get(0), Some(org_id))));
        }
    }
    let mobile: String = org.get::<_, Option<String>>("mobile").unwrap_or_default();
    let email: String = org.get::<_, Option<String>>("email").unwrap_or_default();
    if mobile.is_empty() && email.is_empty() {
        return Err(AppError::BadRequest(format!(
            "newLeaderId {flag} is an organization person without mobile/email; cannot map it to a session identity, pass auth_person.unique_id"
        )));
    }
    let auth_rows = client
        .query(
            "SELECT unique_id FROM auth_person WHERE deleted_at IS NULL \
             AND ((mobile = $1 AND $1 <> '') OR (email = $2 AND $2 <> '')) LIMIT 2",
            &[&mobile, &email],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match auth_rows.len() {
        1 => Ok(Some((auth_rows[0].get(0), Some(org_id)))),
        0 => Err(AppError::BadRequest(format!(
            "newLeaderId {flag} cannot be mapped to auth_person.unique_id by mobile/email; pass auth_person.unique_id"
        ))),
        _ => Err(AppError::BadRequest(format!(
            "newLeaderId {flag} maps to several auth_person rows; pass auth_person.unique_id"
        ))),
    }
}

fn person_row_json(row: &PgRow) -> Value {
    let mut map = serde_json::Map::new();
    for (key, col) in [
        ("id", "id"),
        ("name", "name"),
        ("mobile", "mobile"),
        ("email", "email"),
        ("unitId", "unit_id"),
        ("icon", "icon"),
        ("status", "status"),
        ("statusDes", "status_des"),
        ("creator", "creator"),
        ("createTime", "create_time"),
        ("person", "person"),
    ] {
        let v: Option<String> = row.try_get(col).ok().flatten();
        if let Some(v) = v {
            map.insert(key.to_string(), Value::String(v));
        }
    }
    Value::Object(map)
}

#[allow(non_snake_case)]
pub async fn person_get(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(flag): Path<String>,
) -> HandlerResult {
    let actor = require_session_opt(session)?.person_unique;
    let client = client_of(&pool).await?;
    let Some(pid) = resolve_person_id(&client, &flag).await? else {
        return err("person not found");
    };
    // 「本人 OR 管理员」：id 命中本人（读自己档案）或 creator 命中本人，写进 WHERE。
    let sql = format!(
        "SELECT {PERSON_COLS} FROM {PERSON_TABLE} WHERE id = $1 AND (id = $2 OR {})",
        owner_scope("creator", "$2")
    );
    match client
        .query_opt(&sql, &[&pid, &actor])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
    {
        Some(row) => ok(person_row_json(&row)),
        None => {
            if owned_read_row_exists(&client, PERSON_TABLE, &pid).await? {
                Err(AppError::Forbidden)
            } else {
                err("person not found")
            }
        }
    }
}

/// person 关联列取值校验：非空账号必须命中 auth_person.unique_id（软删行不算）。
async fn require_login_account(
    client: &deadpool_postgres::Client,
    account: &str,
) -> Result<(), AppError> {
    let hit = client
        .query_opt(
            "SELECT 1 FROM auth_person WHERE unique_id = $1 AND deleted_at IS NULL",
            &[&account],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if hit.is_none() {
        return Err(AppError::BadRequest(format!(
            "person {account} is not an existing login account"
        )));
    }
    Ok(())
}

#[allow(non_snake_case)]
pub async fn person_create(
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
    let dup = client
        .query_opt(
            "SELECT id FROM x_org_person WHERE LOWER(TRIM(name)) = LOWER($1) AND deleted_at IS NULL",
            &[&name],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if dup.is_some() {
        return err("person already exists");
    }
    let mobile = opt(&body, &["mobile"]).unwrap_or_default().to_string();
    let email = opt(&body, &["email"]).unwrap_or_default().to_string();
    let unit_id = opt(&body, &["unitId"]).unwrap_or_default().to_string();
    let creator = session.person_unique.clone();
    // 可选 person 键：显式关联登录账号（auth_person.unique_id）。
    // 不传或空串 → person 列写 NULL（与历史行为一致）；非空 → 必须先校验账号存在。
    let person = match opt(&body, &["person"]) {
        Some(raw) if !raw.trim().is_empty() => {
            let account = raw.trim().to_string();
            require_login_account(&client, &account).await?;
            account
        }
        _ => String::new(),
    };
    let id = uuid::Uuid::new_v4().to_string();
    client
        .execute(
            "INSERT INTO x_org_person (id, name, mobile, email, unit_id, creator, person) VALUES ($1, $2, NULLIF($3,''), NULLIF($4,''), NULLIF($5,''), $6, NULLIF($7,''))",
            &[&id, &name, &mobile, &email, &unit_id, &creator, &person],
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
pub async fn person_edit(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(flag): Path<String>,
    Json(body): Json<Value>,
) -> HandlerResult {
    require_admin(&pool, &session).await?;
    let client = client_of(&pool).await?;
    let Some(pid) = resolve_person_id(&client, &flag).await? else {
        return err("person not found");
    };
    let name = normalize_key(opt(&body, &["name"]).unwrap_or_default());
    let mobile = opt(&body, &["mobile"]).unwrap_or_default().to_string();
    let email = opt(&body, &["email"]).unwrap_or_default().to_string();
    let unit_id = opt(&body, &["unitId"]).unwrap_or_default().to_string();
    let pinyin = opt(&body, &["pinyinInitial"])
        .unwrap_or_default()
        .to_string();
    // person 键三态语义（显式区分「未提供」与「显式置空」，不能塞进上面的
    // CASE WHEN $n = '' THEN 原值 链——那套语义表达不了「显式解除关联」）：
    //   键不存在        → 保持原值（前端编辑表单不传 person，绝不清空既有挂接）
    //   键为 null / 空串 → 解除关联，person 列写 NULL
    //   键为非空串       → 校验 auth_person.unique_id 存在后写入该账号
    let person_state: Option<Option<String>> = match body.get("person") {
        None => None,
        Some(Value::Null) => Some(None),
        Some(Value::String(raw)) => {
            let account = raw.trim().to_string();
            if account.is_empty() {
                Some(None)
            } else {
                require_login_account(&client, &account).await?;
                Some(Some(account))
            }
        }
        Some(_) => {
            return Err(AppError::BadRequest(
                "person must be a login account string or null".to_string(),
            ));
        }
    };
    // 单条 UPDATE 内拼 SET：person 键缺省时不出现该列，语义与其余字段一致。
    let person_set = match &person_state {
        None => "",
        Some(None) => ", person = NULL",
        Some(Some(_)) => ", person = $7",
    };
    let sql = format!(
        "UPDATE x_org_person SET
                name = CASE WHEN $2 = '' THEN name ELSE $2 END,
                mobile = CASE WHEN $3 = '' THEN mobile ELSE NULLIF($3, '') END,
                email = CASE WHEN $4 = '' THEN email ELSE NULLIF($4, '') END,
                unit_id = CASE WHEN $5 = '' THEN unit_id ELSE NULLIF($5, '') END,
                pinyin_initial = CASE WHEN $6 = '' THEN pinyin_initial ELSE $6 END{person_set}
             WHERE id = $1 AND deleted_at IS NULL"
    );
    let mut params: Vec<&(dyn deadpool_postgres::tokio_postgres::types::ToSql + Sync)> =
        vec![&pid, &name, &mobile, &email, &unit_id, &pinyin];
    if let Some(Some(account)) = &person_state {
        params.push(account);
    }
    let updated = client
        .execute(&sql, &params)
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if updated == 0 {
        return err("person not updated");
    }
    ok(Value::Object(
        vec![
            ("id".to_string(), Value::String(pid)),
            ("value".to_string(), Value::Bool(true)),
        ]
        .into_iter()
        .collect(),
    ))
}

#[allow(non_snake_case)]
pub async fn person_mock_put_to_post(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(flag): Path<String>,
    Json(body): Json<Value>,
) -> HandlerResult {
    person_edit(pool, session, Path(flag), Json(body)).await
}

async fn soft_delete_person(
    client: &deadpool_postgres::Client,
    flag: &str,
) -> Result<Option<String>, AppError> {
    let Some(pid) = resolve_person_id(client, flag).await? else {
        return Ok(None);
    };
    client
        .execute(
            "UPDATE x_org_person SET deleted_at = NOW() WHERE id = $1 AND deleted_at IS NULL",
            &[&pid],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Some(pid))
}

#[allow(non_snake_case)]
pub async fn person_delete(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(flag): Path<String>,
) -> HandlerResult {
    require_admin(&pool, &session).await?;
    let client = client_of(&pool).await?;
    match soft_delete_person(&client, &flag).await? {
        Some(pid) => ok(Value::Object(
            vec![("id".to_string(), Value::String(pid))]
                .into_iter()
                .collect(),
        )),
        None => err("person not found"),
    }
}

#[allow(non_snake_case)]
pub async fn person_mock_delete_to_get(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(flag): Path<String>,
) -> HandlerResult {
    person_delete(pool, session, Path(flag)).await
}

#[allow(non_snake_case)]
pub async fn person_reserve_delete(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(flag): Path<String>,
) -> HandlerResult {
    require_admin(&pool, &session).await?;
    let mut client = client_of(&pool).await?;
    let Some(pid) = resolve_person_id(&client, &flag).await? else {
        return err("person not found");
    };
    // 级联删除（身份/组成员/属性 3 表 + 软删人员）必须原子：中途失败不得留下
    // 人员仍"存在"却已丢失全部身份/成员/属性的孤儿损坏态。
    let tx = client.transaction().await?;
    for sql in [
        "DELETE FROM x_org_identity WHERE person_id = $1",
        "DELETE FROM x_org_group_member WHERE person_id = $1",
        "DELETE FROM x_org_person_attribute WHERE person_id = $1",
    ] {
        tx.execute(sql, &[&pid])
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    }
    tx.execute(
        "UPDATE x_org_person SET deleted_at = NOW() WHERE id = $1 AND deleted_at IS NULL",
        &[&pid],
    )
    .await
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    tx.commit().await?;
    ok(Value::Object(
        vec![("id".to_string(), Value::String(pid))]
            .into_iter()
            .collect(),
    ))
}

#[allow(non_snake_case)]
pub async fn person_reserve_mock_delete_to_get(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(flag): Path<String>,
) -> HandlerResult {
    person_reserve_delete(pool, session, Path(flag)).await
}

async fn cursor_page(
    pool: &Pool,
    actor: &str,
    flag: &str,
    count: i64,
    next: bool,
) -> HandlerResult {
    let client = client_of(pool).await?;
    // LIMIT 参数 PG 定 int8：String 绑定 WrongType 客户端 500（O10 实证）——保留 i64。
    let limit = count.clamp(1, MAX_BATCH_IDS as i64);
    let rows = if flag == "0" || flag == "(0)" {
        let ks = crate::created_at_keyset(PERSON_TABLE);
        let sql = format!(
            "SELECT {PERSON_COLS} FROM {PERSON_TABLE} WHERE deleted_at IS NULL AND {} ORDER BY {} LIMIT $1",
            owner_scope("creator", "$2"),
            ks.order_by(false)
        );
        client
            .query(&sql, &[&limit, &actor])
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
    } else {
        let ks = crate::created_at_keyset(PERSON_TABLE);
        let sql = format!(
            "SELECT {PERSON_COLS} FROM {PERSON_TABLE} WHERE deleted_at IS NULL AND {} AND {} ORDER BY {} LIMIT $2",
            owner_scope("creator", "$3"),
            ks.predicate(next),
            ks.order_by(!next),
        );
        let mut window = client
            .query(&sql, &[&flag.to_string(), &limit, &actor])
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
        if !next {
            // prev：查询按反向键取窗口，这里还原显示顺序。
            window.reverse();
        }
        window
    };
    list_ok(rows.iter().map(person_row_json).collect())
}

#[allow(non_snake_case)]
pub async fn person_list_next(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path((flag, count)): Path<(String, i64)>,
) -> HandlerResult {
    let actor = require_session_opt(session)?.person_unique;
    cursor_page(&pool, &actor, &flag, count, true).await
}

#[allow(non_snake_case)]
pub async fn person_list_prev(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path((flag, count)): Path<(String, i64)>,
) -> HandlerResult {
    let actor = require_session_opt(session)?.person_unique;
    cursor_page(&pool, &actor, &flag, count, false).await
}

async fn persons_in_group(
    pool: &Pool,
    actor: &str,
    group_flag: &str,
    nested: bool,
) -> HandlerResult {
    let client = client_of(pool).await?;
    let edge = if nested {
        "UNION SELECT m.person_id FROM x_org_group_member m JOIN sub_groups sg ON m.group_id = sg.id WHERE m.type = 'group'"
    } else {
        ""
    };
    let sql = format!(
        "WITH RECURSIVE sub_groups(id) AS (
            SELECT id FROM x_org_group WHERE (id = $1 OR name = $1) AND deleted_at IS NULL
            {edge}
        )
        SELECT DISTINCT {PERSON_COLS_P} FROM x_org_person p
          JOIN x_org_group_member gm ON gm.person_id = p.id
          JOIN sub_groups sg ON gm.group_id = sg.id
         WHERE p.deleted_at IS NULL AND {}",
        owner_scope("p.creator", "$2")
    );
    let rows = client
        .query(&sql, &[&group_flag.to_string(), &actor])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    list_ok(rows.iter().map(person_row_json).collect())
}

#[allow(non_snake_case)]
pub async fn person_list_group_sub_direct(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(group_flag): Path<String>,
) -> HandlerResult {
    let actor = require_session_opt(session)?.person_unique;
    persons_in_group(&pool, &actor, &group_flag, false).await
}

#[allow(non_snake_case)]
pub async fn person_list_group_sub_nested(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(group_flag): Path<String>,
) -> HandlerResult {
    let actor = require_session_opt(session)?.person_unique;
    persons_in_group(&pool, &actor, &group_flag, true).await
}

#[allow(non_snake_case)]
pub async fn person_list_with_role(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(role_flag): Path<String>,
) -> HandlerResult {
    let actor = require_session_opt(session)?.person_unique;
    let client = client_of(&pool).await?;
    let sql = format!(
        "SELECT DISTINCT {PERSON_COLS_P} FROM x_org_person p
          JOIN auth_person_role pr ON pr.person_id = p.id
          JOIN auth_role r ON r.id = pr.role_id
         WHERE (r.id = $1 OR r.name = $1) AND p.deleted_at IS NULL AND {}",
        owner_scope("p.creator", "$2")
    );
    let rows = client
        .query(&sql, &[&role_flag, &actor])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    list_ok(rows.iter().map(person_row_json).collect())
}

#[allow(non_snake_case)]
pub async fn person_list_pinyininitial(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Json(body): Json<Value>,
) -> HandlerResult {
    check_batch_len(initials_from_body(&body).len())?;
    let initials = initials_from_body(&body);
    let actor = require_session_opt(session)?.person_unique;
    let client = client_of(&pool).await?;
    if initials.is_empty() {
        let sql = format!(
            "SELECT {PERSON_COLS} FROM {PERSON_TABLE} WHERE deleted_at IS NULL AND {}",
            owner_scope("creator", "$1")
        );
        let rows = client
            .query(&sql, &[&actor])
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
        return list_ok_legacy(rows.iter().map(person_row_json).collect());
    }
    let sql = format!(
        "SELECT {PERSON_COLS} FROM {PERSON_TABLE}
          WHERE deleted_at IS NULL AND (LEFT(LOWER(pinyin_initial), 1) = ANY($1) OR LEFT(LOWER(name), 1) = ANY($1)) AND {}",
        owner_scope("creator", "$2")
    );
    let rows = client
        .query(&sql, &[&initials, &actor])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    list_ok_legacy(rows.iter().map(person_row_json).collect())
}

#[allow(non_snake_case)]
pub async fn person_list_like(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Json(body): Json<Value>,
) -> HandlerResult {
    let actor = require_session_opt(session)?.person_unique;
    let client = client_of(&pool).await?;
    let key = normalize_key(opt(&body, &["key", "name"]).unwrap_or_default());
    if key.is_empty() {
        let sql = format!(
            "SELECT {PERSON_COLS} FROM {PERSON_TABLE} WHERE deleted_at IS NULL AND {} LIMIT 100",
            owner_scope("creator", "$1")
        );
        let rows = client
            .query(&sql, &[&actor])
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
        return list_ok_legacy(rows.iter().map(person_row_json).collect());
    }
    let pattern = format!("%{}%", shared::db::escape_like(&key));
    let sql = format!(
        "SELECT {PERSON_COLS} FROM {PERSON_TABLE} WHERE deleted_at IS NULL AND name ILIKE $1 AND {} LIMIT 100",
        owner_scope("creator", "$2")
    );
    let rows = client
        .query(&sql, &[&pattern, &actor])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    list_ok_legacy(rows.iter().map(person_row_json).collect())
}

#[allow(non_snake_case)]
pub async fn person_list_like_pinyin(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Json(body): Json<Value>,
) -> HandlerResult {
    let actor = require_session_opt(session)?.person_unique;
    let client = client_of(&pool).await?;
    let key = normalize_key(opt(&body, &["key"]).unwrap_or_default());
    if key.is_empty() {
        let sql = format!(
            "SELECT {PERSON_COLS} FROM {PERSON_TABLE} WHERE deleted_at IS NULL AND {}",
            owner_scope("creator", "$1")
        );
        let rows = client
            .query(&sql, &[&actor])
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
        return list_ok_legacy(rows.iter().map(person_row_json).collect());
    }
    let pattern = format!("{}%", shared::db::escape_like(&key.to_lowercase()));
    let sql = format!(
        "SELECT {PERSON_COLS} FROM {PERSON_TABLE}
          WHERE deleted_at IS NULL AND (LOWER(pinyin_initial) LIKE $1 OR LOWER(name) LIKE $1) AND {}",
        owner_scope("creator", "$2")
    );
    let rows = client
        .query(&sql, &[&pattern, &actor])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    list_ok_legacy(rows.iter().map(person_row_json).collect())
}

#[allow(non_snake_case)]
pub async fn person_set_password(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(flag): Path<String>,
    Json(body): Json<Value>,
) -> HandlerResult {
    require_admin(&pool, &session).await?;
    let client = client_of(&pool).await?;
    let value = opt(&body, &["value", "password"])
        .unwrap_or_default()
        .to_string();
    if value.is_empty() {
        return Err(AppError::BadRequest(
            "password must not be empty".to_string(),
        ));
    }
    let Some(pid) = resolve_person_id(&client, &flag).await? else {
        return err("person not found");
    };
    client
        .execute(
            "UPDATE x_org_person SET password = $2 WHERE id = $1",
            &[&pid, &value],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    ok(Value::Bool(true))
}

#[allow(non_snake_case)]
pub async fn person_set_password_mock_put_to_post(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(flag): Path<String>,
    Json(body): Json<Value>,
) -> HandlerResult {
    person_set_password(pool, session, Path(flag), Json(body)).await
}

#[allow(non_snake_case)]
pub async fn person_reset_password(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(flag): Path<String>,
) -> HandlerResult {
    require_admin(&pool, &session).await?;
    let client = client_of(&pool).await?;
    let Some(pid) = resolve_person_id(&client, &flag).await? else {
        return err("person not found");
    };
    client
        .execute(
            "UPDATE x_org_person SET password = '' WHERE id = $1",
            &[&pid],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    ok(Value::Object(
        vec![("value".to_string(), Value::Bool(true))]
            .into_iter()
            .collect(),
    ))
}

// 十类功能1 安全重设计：口令改由 POST body 传递（原 GET /{password} 口令入 URL）
#[allow(non_snake_case)]
pub async fn person_check_password(axum::Json(body): axum::Json<Value>) -> HandlerResult {
    let password = body
        .get("password")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    ok(Value::Object(
        vec![(
            "value".to_string(),
            Value::Bool(validate_password_policy(&password)),
        )]
        .into_iter()
        .collect(),
    ))
}

#[allow(non_snake_case)]
pub async fn person_get_icon(pool: Extension<Pool>, Path(flag): Path<String>) -> HandlerResult {
    let client = client_of(&pool).await?;
    let Some(pid) = resolve_person_id(&client, &flag).await? else {
        return err("person not found");
    };
    match client
        .query_opt(
            "SELECT icon FROM x_org_person WHERE id = $1 AND deleted_at IS NULL",
            &[&pid],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
    {
        Some(row) => {
            let icon: Option<String> = row.try_get(0).ok().flatten();
            ok(icon.map(Value::String).unwrap_or(Value::Null))
        }
        None => err("person not found"),
    }
}

#[allow(non_snake_case)]
pub async fn person_set_icon(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(flag): Path<String>,
    Json(body): Json<Value>,
) -> HandlerResult {
    require_admin(&pool, &session).await?;
    let client = client_of(&pool).await?;
    let icon = opt(&body, &["icon"]).unwrap_or_default().to_string();
    let Some(pid) = resolve_person_id(&client, &flag).await? else {
        return err("person not found");
    };
    let updated = client
        .execute(
            "UPDATE x_org_person SET icon = $2 WHERE id = $1 AND deleted_at IS NULL",
            &[&pid, &icon],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if updated == 0 {
        return err("person not updated");
    }
    ok(Value::Bool(true))
}

#[allow(non_snake_case)]
pub async fn person_set_icon_mock_put_to_post(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(flag): Path<String>,
    Json(body): Json<Value>,
) -> HandlerResult {
    person_set_icon(pool, session, Path(flag), Json(body)).await
}

#[allow(non_snake_case)]
pub async fn person_lock(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(flag): Path<String>,
    Json(body): Json<Value>,
) -> HandlerResult {
    require_admin(&pool, &session).await?;
    let client = client_of(&pool).await?;
    let desc = opt(&body, &["desc", "description"])
        .unwrap_or_default()
        .to_string();
    let lock_expired_time = opt(&body, &["lockExpiredTime"])
        .unwrap_or_default()
        .to_string();
    let Some(pid) = resolve_person_id(&client, &flag).await? else {
        return err("person not found");
    };
    client
        .execute(
            "UPDATE x_org_person SET status = 'lock', status_des = $2, lock_expired_time = NULLIF($3, '')::timestamp WHERE id = $1",
            &[&pid, &desc, &lock_expired_time],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    ok(Value::Bool(true))
}

#[allow(non_snake_case)]
pub async fn person_unlock(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(flag): Path<String>,
) -> HandlerResult {
    require_admin(&pool, &session).await?;
    let client = client_of(&pool).await?;
    let Some(pid) = resolve_person_id(&client, &flag).await? else {
        return err("person not found");
    };
    client
        .execute(
            "UPDATE x_org_person SET status = 'active', status_des = '', lock_expired_time = NULL WHERE id = $1",
            &[&pid],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    ok(Value::Bool(true))
}

#[allow(non_snake_case)]
pub async fn person_ban(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(flag): Path<String>,
) -> HandlerResult {
    require_admin(&pool, &session).await?;
    let client = client_of(&pool).await?;
    let Some(pid) = resolve_person_id(&client, &flag).await? else {
        return err("person not found");
    };
    client
        .execute(
            "UPDATE x_org_person SET status = 'ban', status_des = 'banned' WHERE id = $1",
            &[&pid],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    ok(Value::Bool(true))
}

#[allow(non_snake_case)]
pub async fn person_unban(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(flag): Path<String>,
) -> HandlerResult {
    require_admin(&pool, &session).await?;
    let client = client_of(&pool).await?;
    let Some(pid) = resolve_person_id(&client, &flag).await? else {
        return err("person not found");
    };
    client
        .execute(
            "UPDATE x_org_person SET status = 'active', status_des = '' WHERE id = $1",
            &[&pid],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    ok(Value::Bool(true))
}

#[allow(non_snake_case)]
pub async fn person_set_password_expired_time(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path((flag, date)): Path<(String, String)>,
) -> HandlerResult {
    if !is_parseable_date(&date) {
        return Err(AppError::BadRequest(format!("invalid date: {date}")));
    }
    require_admin(&pool, &session).await?;
    let client = client_of(&pool).await?;
    let Some(pid) = resolve_person_id(&client, &flag).await? else {
        return err("person not found");
    };
    let date_value = date.trim().trim_end_matches('Z').to_string();
    client
        .execute(
            "UPDATE x_org_person SET password_expired_time = $2::timestamp WHERE id = $1",
            &[&pid, &date_value],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    ok(Value::Bool(true))
}

#[allow(non_snake_case)]
pub async fn person_list_filter_paging(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path((page, size)): Path<(i64, i64)>,
    Json(body): Json<Value>,
) -> HandlerResult {
    let actor = require_session_opt(session)?.person_unique;
    let client = client_of(&pool).await?;
    let page = page.max(1);
    let size = size.clamp(1, MAX_PAGE_SIZE);
    // LIMIT/OFFSET 参数 PG 定为 int8：绑 String 会 WrongType 客户端 500（O10 实证）——保留 i64。
    let offset = (page - 1).saturating_mul(size);

    let name = shared::db::escape_like(&normalize_key(opt(&body, &["name"]).unwrap_or_default()));
    let mobile =
        shared::db::escape_like(&normalize_key(opt(&body, &["mobile"]).unwrap_or_default()));
    let email = shared::db::escape_like(&normalize_key(opt(&body, &["email"]).unwrap_or_default()));
    let status = normalize_key(opt(&body, &["status"]).unwrap_or_default());
    let unit_flag = normalize_key(opt(&body, &["unitFlag", "unitId"]).unwrap_or_default());

    // 归属收窄同样进 WHERE；`count` 也按同一谓词统计，否则总数会泄漏他人行存在性。
    let cond_head = "deleted_at IS NULL
                AND ($1 = '' OR name ILIKE '%'||$1||'%')
                AND ($2 = '' OR mobile ILIKE '%'||$2||'%')
                AND ($3 = '' OR email ILIKE '%'||$3||'%')
                AND ($4 = '' OR status = $4)
                AND ($5 = '' OR unit_id = $5)";
    // count 的 actor 占位是 $6；data 还有 LIMIT/OFFSET 占 $6/$7，actor 顺延到 $8。
    let total_cond = format!("{cond_head} AND {}", owner_scope("creator", "$6"));
    let data_cond = format!("{cond_head} AND {}", owner_scope("creator", "$8"));
    let total_sql = format!("SELECT COUNT(*)::bigint AS cnt FROM x_org_person WHERE {total_cond}");
    let total_row = client
        .query_one(
            &total_sql,
            &[&name, &mobile, &email, &status, &unit_flag, &actor],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let total: i64 = total_row.get("cnt");

    let data_sql = format!(
        "SELECT {PERSON_COLS} FROM x_org_person WHERE {data_cond} ORDER BY create_time DESC LIMIT $6 OFFSET $7"
    );
    let rows = client
        .query(
            &data_sql,
            &[
                &name, &mobile, &email, &status, &unit_flag, &size, &offset, &actor,
            ],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows.iter().map(person_row_json).collect();
    ok(Value::Object(
        vec![
            ("count".to_string(), Value::Number(total.into())),
            ("page".to_string(), Value::Number(page.into())),
            ("size".to_string(), Value::Number(size.into())),
            ("data".to_string(), Value::Array(data)),
        ]
        .into_iter()
        .collect(),
    ))
}

#[allow(non_snake_case)]
pub async fn person_list_delete_paging(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path((page, size)): Path<(i64, i64)>,
) -> HandlerResult {
    // 已软删人员仍是 PII 读面（姓名/手机号/邮箱），且历史行无可用归属，
    // 按「仅管理员可读」兜底：先门禁再读库，无会话 401、非 admin 403。
    require_admin_opt(&pool, session.as_ref().map(|Extension(s)| s)).await?;
    let client = client_of(&pool).await?;
    let page = page.max(1);
    let size = size.clamp(1, MAX_PAGE_SIZE);
    // 同 filter 族：LIMIT/OFFSET 保留 i64（String 绑定 WrongType 500，O10 实证）。
    let offset = (page - 1).saturating_mul(size);
    let sql = format!(
        "SELECT {PERSON_COLS} FROM {PERSON_TABLE} WHERE deleted_at IS NOT NULL ORDER BY create_time DESC LIMIT $1 OFFSET $2"
    );
    let rows = client
        .query(&sql, &[&size, &offset])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    list_ok(rows.iter().map(person_row_json).collect())
}

// ── threemember/list（桌面 ThreeMemberApp「三方成员管理」引用，列组织成员 x_org_person）──
#[allow(non_snake_case)]
pub async fn threemember_list(pool: Extension<Pool>) -> HandlerResult {
    let client = client_of(&pool).await?;
    let sql = format!(
        "SELECT {PERSON_COLS} FROM {PERSON_TABLE} WHERE deleted_at IS NULL ORDER BY create_time DESC"
    );
    let rows = client
        .query(&sql, &[])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    list_ok_legacy(rows.iter().map(person_row_json).collect())
}

// ── threemember 家族 CRUD（x_org_person 022+069，通用参数化写；BIGINT/TIMESTAMP/状态列不映射）──
fn threemember_spec() -> shared::crud::CrudSpec {
    shared::crud::CrudSpec {
        table: "x_org_person",
        columns: &[
            ("name", "name"),
            ("mobile", "mobile"),
            ("email", "email"),
            ("unitId", "unit_id"),
            ("icon", "icon"),
            ("status", "status"),
            ("statusDes", "status_des"),
        ],
        soft_delete: true,
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn threemember_create(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    body: Json<Value>,
) -> HandlerResult {
    // A3-N9：三员（系统管理员/安全保密管理员/安全审计员）为组织安全数据，
    // 写入收 admin 门（无会话 401 / 非 admin 403）。
    require_admin_opt(&pool, session.as_deref()).await?;
    let id = shared::crud_create(&pool, &threemember_spec(), &body.0).await?;
    ok(Value::Object(
        vec![
            ("id".to_string(), Value::String(id)),
            ("created".to_string(), Value::Bool(true)),
        ]
        .into_iter()
        .collect(),
    ))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn threemember_save(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
    body: Json<Value>,
) -> HandlerResult {
    // A3-N9：三员为组织安全数据，写入收 admin 门。
    require_admin_opt(&pool, session.as_deref()).await?;
    let saved = shared::crud_save(&pool, &threemember_spec(), &id, &body.0).await?;
    ok(Value::Object(
        vec![
            ("id".to_string(), Value::String(id)),
            ("saved".to_string(), Value::Bool(saved)),
        ]
        .into_iter()
        .collect(),
    ))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn threemember_delete(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
) -> HandlerResult {
    // A3-N9：三员为组织安全数据，写入收 admin 门。
    require_admin_opt(&pool, session.as_deref()).await?;
    let deleted = shared::crud_delete(&pool, &threemember_spec(), &id).await?;
    ok(Value::Object(
        vec![
            ("id".to_string(), Value::String(id)),
            ("deleted".to_string(), Value::Bool(deleted)),
        ]
        .into_iter()
        .collect(),
    ))
}
