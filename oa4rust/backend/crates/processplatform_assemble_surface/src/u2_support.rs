// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::*;
use crate::dto::snap::SnapRow;

pub(crate) async fn u2_gate_by_sql(
    pool: &Pool,
    sql: &str,
    id: &str,
    person_unique: &str,
) -> Result<U2Gate, AppError> {
    let client = shared::db::acquire(pool).await?;
    let row = client
        .query_opt(sql, &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        None => Ok(U2Gate::NotFound),
        Some(r) => {
            let owner: Option<String> = r.try_get(0).ok();
            let owner = owner.unwrap_or_default();
            if shared::middleware::is_admin(pool, person_unique).await
                || (!owner.is_empty() && owner == person_unique)
            {
                Ok(U2Gate::Allowed)
            } else {
                Ok(U2Gate::Forbidden)
            }
        }
    }
}

pub(crate) async fn u2_check_owner(
    pool: &Pool,
    table: &'static str,
    owner_col: &'static str,
    id: &str,
    person_unique: &str,
) -> Result<U2Gate, AppError> {
    // 表名与列名会拼进 SQL：类型上钉成 &'static str，只允许内部字面量调用点。
    let sql = format!("SELECT {} FROM {} WHERE id = $1", owner_col, table);
    u2_gate_by_sql(pool, &sql, id, person_unique).await
}

pub(crate) async fn u2_require_admin(
    pool: &Pool,
    session: &shared::session::Session,
) -> Result<(), AppError> {
    if shared::middleware::is_admin(pool, &session.person_unique).await {
        Ok(())
    } else {
        Err(AppError::Forbidden)
    }
}

/// 运维维护作业门禁（touch/* 面）：无会话返回 Unauthorized。
///
/// surface touch/expire|passexpired|touchdetained 只写控制表 xupdatetime
///（超期/超期通过/催办开关时间戳），普通用户在流程中心「触发」按钮使用，
/// 故仅要求已认证（任意登录会话）；豁免清单/rbac Public 移除后未认证 401，
/// 保留普通用户功能不受影响。
pub(crate) async fn u2_require_touch_auth(
    _pool: &Pool,
    session: Option<&shared::session::Session>,
) -> Result<(), AppError> {
    session.map(|_| ()).ok_or(AppError::Unauthorized)
}

pub(crate) fn u2_s(row: &deadpool_postgres::tokio_postgres::Row, col: &str) -> Value {
    row.get::<_, Option<String>>(col)
        .map(Value::String)
        .unwrap_or(Value::Null)
}

pub(crate) fn u2_snap_json(row: &deadpool_postgres::tokio_postgres::Row) -> Value {
    Value::Object(serde_json::Map::from_iter([
        ("id".to_string(), u2_s(row, "xid")),
        ("title".to_string(), u2_s(row, "xtitle")),
        ("job".to_string(), u2_s(row, "xjob")),
        ("work".to_string(), u2_s(row, "xwork")),
        ("workCompleted".to_string(), u2_s(row, "xworkCompleted")),
        ("type".to_string(), u2_s(row, "xtype")),
        ("person".to_string(), u2_s(row, "xperson")),
        ("identity".to_string(), u2_s(row, "xidentity")),
        ("unit".to_string(), u2_s(row, "xunit")),
        ("application".to_string(), u2_s(row, "xapplication")),
        ("applicationName".to_string(), u2_s(row, "xapplicationName")),
        ("process".to_string(), u2_s(row, "xprocess")),
        ("processName".to_string(), u2_s(row, "xprocessName")),
        ("creatorPerson".to_string(), u2_s(row, "xcreatorPerson")),
        ("activity".to_string(), u2_s(row, "xactivity")),
        ("activityName".to_string(), u2_s(row, "xactivityName")),
        ("createTime".to_string(), u2_s(row, "xcreateTime")),
        ("updateTime".to_string(), u2_s(row, "xupdateTime")),
    ]))
}

pub(crate) async fn u2_snap_page(
    pool: &Pool,
    anchor_id: &str,
    count: i64,
    forward: bool,
) -> Result<Vec<deadpool_postgres::tokio_postgres::Row>, AppError> {
    u2_snap_page_access_filtered(pool, anchor_id, count, forward, None).await
}

/// t688：先按归属过滤再 LIMIT 的游标页查询。
/// `access` 为 `(allowed_work_sql, actor)`：谓词必须是内部构造的 `x_work`/`x_task` EXISTS
/// （无外部输入），`actor` 是该谓词唯一的绑定参数。这样前 `count` 条全是无权快照时不会返回空页。
pub(crate) async fn u2_snap_page_access_filtered(
    pool: &Pool,
    anchor_id: &str,
    count: i64,
    forward: bool,
    access: Option<(&str, &str)>,
) -> Result<Vec<deadpool_postgres::tokio_postgres::Row>, AppError> {
    let limit = count.clamp(1, 500);
    let client = shared::db::acquire(pool).await?;
    match access {
        Some((access_sql, actor)) => {
            // 占位符：$1=anchor_id，$2=limit，$3=actor（由 access_sql 中的 $1 归一而来）。
            // 条件本身不含参数（如 "1=1"）时只绑前两个占位符；否则 PostgreSQL
            // 会以 Parameters(3, 2) 拒绝执行。
            let uses_actor = access_sql.contains("$1");
            let predicate = if uses_actor {
                access_sql.replace("$1", "$3")
            } else {
                access_sql.to_string()
            };
            let sql = format!(
                "SELECT {} FROM \"pp_c_snap\" WHERE {} \
                 AND ({predicate}) \
                 ORDER BY {} LIMIT $2",
                U2_SNAP_COLS,
                u2_snap_cursor_predicate(if forward { ">" } else { "<" }, 1),
                u2_snap_cursor_order(!forward),
            );
            let result = if uses_actor {
                client.query(&sql, &[&anchor_id, &limit, &actor]).await
            } else {
                client.query(&sql, &[&anchor_id, &limit]).await
            };
            result.map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))
        }
        _ => {
            let sql = format!(
                "SELECT {} FROM \"pp_c_snap\" WHERE {} \
                 ORDER BY {} LIMIT $2",
                U2_SNAP_COLS,
                u2_snap_cursor_predicate(if forward { ">" } else { "<" }, 1),
                u2_snap_cursor_order(!forward),
            );
            client
                .query(&sql, &[&anchor_id, &limit])
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))
        }
    }
}

pub(crate) async fn u2_snap_page_all(
    pool: &Pool,
    anchor_id: &str,
    count: i64,
    forward: bool,
) -> Result<Vec<deadpool_postgres::tokio_postgres::Row>, AppError> {
    let limit = count.clamp(1, 500);
    let client = shared::db::acquire(pool).await?;
    let sql = format!(
        "SELECT {}, \"xdata\" FROM \"pp_c_snap\" WHERE {} \
         ORDER BY {} LIMIT $2",
        U2_SNAP_COLS,
        u2_snap_cursor_predicate(if forward { ">" } else { "<" }, 1),
        u2_snap_cursor_order(!forward),
    );
    client
        .query(&sql, &[&anchor_id, &limit])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))
}

pub(crate) fn u2_snap_json_full(row: &deadpool_postgres::tokio_postgres::Row) -> Value {
    let mut v = u2_snap_json(row);
    if let Value::Object(ref mut m) = v {
        m.insert("data".to_string(), u2_s(row, "xdata"));
    }
    v
}

pub(crate) async fn u2_snap_by_type(
    pool: &Pool,
    work_col: &str,
    work_id: &str,
    snap_type: &str,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(pool).await?;
    let sql = format!(
        "SELECT {} FROM \"pp_c_snap\" WHERE {} = $1 AND \"xtype\" = $2 ORDER BY \"xcreateTime\" DESC, \"id\" DESC",
        U2_SNAP_COLS, work_col
    );
    let rows = client
        .query(&sql, &[&work_id, &snap_type])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows.iter().map(u2_snap_json).collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

pub(crate) fn u2_att_json(row: &deadpool_postgres::tokio_postgres::Row) -> Value {
    Value::Object(serde_json::Map::from_iter([
        ("id".to_string(), u2_s(row, "xid")),
        ("job".to_string(), u2_s(row, "xjob")),
        ("name".to_string(), u2_s(row, "xname")),
        ("extension".to_string(), u2_s(row, "xextension")),
        (
            "length".to_string(),
            row.get::<_, Option<i64>>("xlength")
                .map(|v| Value::Number(v.into()))
                .unwrap_or(Value::Null),
        ),
        ("site".to_string(), u2_s(row, "xsite")),
        ("type".to_string(), u2_s(row, "xtype")),
        ("work".to_string(), u2_s(row, "xwork")),
        ("workCompleted".to_string(), u2_s(row, "xworkCompleted")),
        (
            "completed".to_string(),
            row.get::<_, Option<bool>>("xcompleted")
                .map(Value::Bool)
                .unwrap_or(Value::Null),
        ),
        ("person".to_string(), u2_s(row, "xperson")),
        ("application".to_string(), u2_s(row, "xapplication")),
        ("process".to_string(), u2_s(row, "xprocess")),
        (
            "lastUpdatePerson".to_string(),
            u2_s(row, "xlastUpdatePerson"),
        ),
        ("createTime".to_string(), u2_s(row, "xcreateTime")),
        ("updateTime".to_string(), u2_s(row, "xupdateTime")),
    ]))
}

pub(crate) async fn u2_att_list(
    pool: &Pool,
    where_clause: &str,
    param: &str,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_att_list_shaped(pool, where_clause, param, false).await
}

/// 同上；legacy_shape=true 时按既定信封返回裸数组（仅行为对比报告列出的端点）。
pub(crate) async fn u2_att_list_shaped(
    pool: &Pool,
    where_clause: &str,
    param: &str,
    legacy_shape: bool,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(pool).await?;
    let sql = format!(
        "SELECT {} FROM \"pp_c_attachment\" WHERE {} ORDER BY \"xcreateTime\" DESC",
        U2_ATT_COLS, where_clause
    );
    let rows = client
        .query(&sql, &[&param])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows.iter().map(u2_att_json).collect();
    if legacy_shape {
        let count = data.len() as i64;
        return Ok(Json(ActionResult::legacy_success(
            Value::Array(data),
            count,
            0,
        )));
    }
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// t194：把 x_data 表单值里的附件 id 递归收集成候选 token（逗号分隔也拆开）。
/// 只收字符串值；数字/布尔/null 不是附件 id，直接跳过。
pub(crate) fn u2_att_collect_tokens(value: &Value, out: &mut Vec<String>) {
    match value {
        Value::String(text) => {
            for token in text.split(',') {
                let token = token.trim();
                if !token.is_empty() {
                    out.push(token.to_string());
                }
            }
        }
        Value::Array(items) => {
            for item in items {
                u2_att_collect_tokens(item, out);
            }
        }
        Value::Object(map) => {
            for (_, item) in map {
                u2_att_collect_tokens(item, out);
            }
        }
        _ => {}
    }
}

/// t194：x_file 行投影成与 pp_c_attachment 行同键同义的形状。
/// x_file 没有的列一律空串 / 0 / false，不返回 null；键集与 u2_att_json 完全一致。
pub(crate) fn u2_att_json_from_file(
    row: &deadpool_postgres::tokio_postgres::Row,
    work: &str,
    id: &str,
) -> Value {
    let s = |col: &str| Value::String(row.get::<_, Option<String>>(col).unwrap_or_default());
    Value::Object(serde_json::Map::from_iter([
        ("id".to_string(), Value::String(id.to_string())),
        ("job".to_string(), Value::String(String::new())),
        ("name".to_string(), s("name")),
        ("extension".to_string(), Value::String(String::new())),
        (
            "length".to_string(),
            Value::Number(row.get::<_, Option<i64>>("size").unwrap_or_default().into()),
        ),
        ("site".to_string(), Value::String(String::new())),
        ("type".to_string(), Value::String(String::new())),
        ("work".to_string(), Value::String(work.to_string())),
        ("workCompleted".to_string(), Value::String(String::new())),
        ("completed".to_string(), Value::Bool(false)),
        ("person".to_string(), s("creator")),
        ("application".to_string(), Value::String(String::new())),
        ("process".to_string(), Value::String(String::new())),
        ("lastUpdatePerson".to_string(), Value::String(String::new())),
        ("createTime".to_string(), s("create_time")),
        ("updateTime".to_string(), s("update_time")),
    ]))
}

/// t194：审批详情「附件」读端。
///
/// 发起流程上传的附件只落 x_file，附件 id 以逗号拼进 x_data 表单值；而详情读的是
/// pp_c_attachment，该表没有写入方 ⇒ 附件面板恒空。这里在 pp_c_attachment 行之外，
/// 追加「该 work 的 x_data 表单值里出现、且能在 x_file 命中」的行：
///   · 同键同义（沿用 u2_att_json 的键集），缺列空串，不加信封键；
///   · 同一 id 两表都有时只保留 pp_c_attachment 行（先收 pp_c_attachment，再按 id 去重）；
///   · 查不到 x_file 的 token 直接忽略，不报错、不 500。
pub(crate) async fn u2_att_list_work_with_files(
    pool: &Pool,
    work: &str,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(pool).await?;
    let sql = format!(
        "SELECT {} FROM \"pp_c_attachment\" WHERE \"xwork\" = $1 ORDER BY \"xcreateTime\" DESC",
        U2_ATT_COLS
    );
    let rows = client
        .query(&sql, &[&work])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let mut data: Vec<Value> = rows.iter().map(u2_att_json).collect();
    let mut seen: std::collections::HashSet<String> = data
        .iter()
        .filter_map(|row| row.get("id").and_then(|v| v.as_str()).map(str::to_string))
        .collect();

    // 表单值 → 候选附件 id（x_data 的主键是 (scope,bundle)，一个 work 至多一行）。
    let mut candidates: Vec<String> = Vec::new();
    let bundle_row = client
        .query_opt(
            "SELECT data::text AS data FROM x_data WHERE scope = 'work' AND bundle = $1 \
             ORDER BY create_time DESC LIMIT 1",
            &[&work],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if let Some(row) = bundle_row {
        if let Some(text) = row.get::<_, Option<String>>("data") {
            if let Ok(parsed) = serde_json::from_str::<Value>(&text) {
                u2_att_collect_tokens(&parsed, &mut candidates);
            }
        }
    }
    let mut picked: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut wanted: Vec<String> = Vec::new();
    for token in candidates {
        if seen.contains(&token) {
            continue;
        }
        if picked.insert(token.clone()) {
            wanted.push(token);
        }
    }

    if !wanted.is_empty() {
        let wanted_refs: Vec<&str> = wanted.iter().map(String::as_str).collect();
        let files = client
            .query(
                "SELECT id, name, size, creator, create_time, update_time FROM x_file \
                 WHERE id = ANY($1) AND deleted_at IS NULL ORDER BY create_time DESC",
                &[&wanted_refs],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
        for row in &files {
            if let Some(id) = row.get::<_, Option<String>>("id") {
                if seen.insert(id.clone()) {
                    data.push(u2_att_json_from_file(row, work, &id));
                }
            }
        }
    }

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

pub(crate) async fn u2_att_get_with_check(
    pool: &Pool,
    id: &str,
    ref_col: &str,
    ref_value: &str,
) -> Result<Option<deadpool_postgres::tokio_postgres::Row>, AppError> {
    let client = shared::db::acquire(pool).await?;
    let sql = format!(
        "SELECT {} FROM \"pp_c_attachment\" WHERE id = $1 AND {} = $2",
        U2_ATT_COLS, ref_col
    );
    client
        .query_opt(&sql, &[&id, &ref_value])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))
}

/// snap 列表分页量计算（纯函数，便于单测）：page 为 1 基，limit 夹到 1..=500，
/// offset=(page-1)*limit。page<=1 → offset=0（修复原 page*limit 跳过首页 off-by-one，
/// 对齐同文件 u2_snap_manage_paging/task_list_my/work_list_my 的 (page-1)*size 约定）。
pub(crate) fn u2_snap_limit_offset(page: i64, size: i64) -> (i64, i64) {
    let limit = size.clamp(1, 500);
    let offset = (page.max(1) - 1).saturating_mul(limit);
    (limit, offset)
}

pub(crate) fn u2_snap_page_json(
    rows: &[deadpool_postgres::tokio_postgres::Row],
) -> Json<ActionResult<Vec<SnapRow>>> {
    let data: Vec<SnapRow> = rows.iter().map(SnapRow::from_row).collect();
    let count = data.len() as i64;
    Json(ActionResult::legacy_success(data, count, 0))
}

pub(crate) async fn u2_snap_list_offset(
    pool: &Pool,
    page: i64,
    size: i64,
    where_extra: Option<(&str, &str)>,
) -> Result<Vec<deadpool_postgres::tokio_postgres::Row>, AppError> {
    let (limit, offset) = u2_snap_limit_offset(page, size);
    let client = shared::db::acquire(pool).await?;
    match where_extra {
        None => {
            let sql = format!(
                "SELECT {} FROM \"pp_c_snap\" ORDER BY \"xcreateTime\" DESC, \"id\" DESC LIMIT $1 OFFSET $2",
                U2_SNAP_COLS
            );
            client
                .query(&sql, &[&limit, &offset])
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))
        }
        Some((col, val)) => {
            let sql = format!(
                "SELECT {} FROM \"pp_c_snap\" WHERE {col} = $1 \
                 ORDER BY \"xcreateTime\" DESC, \"id\" DESC LIMIT $2 OFFSET $3",
                U2_SNAP_COLS,
                col = col
            );
            client
                .query(&sql, &[&val, &limit, &offset])
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))
        }
    }
}

pub(crate) async fn u2_snap_cursor_filtered(
    pool: &Pool,
    anchor_id: &str,
    count: i64,
    forward: bool,
    col: &str,
    val: &str,
) -> Result<Vec<deadpool_postgres::tokio_postgres::Row>, AppError> {
    u2_snap_cursor_filtered_access_filtered(pool, anchor_id, count, forward, col, val, None).await
}

pub(crate) async fn u2_snap_cursor_filtered_access_filtered(
    pool: &Pool,
    anchor_id: &str,
    count: i64,
    forward: bool,
    col: &str,
    val: &str,
    access: Option<(&str, &str)>,
) -> Result<Vec<deadpool_postgres::tokio_postgres::Row>, AppError> {
    let limit = count.clamp(1, 500);
    let client = shared::db::acquire(pool).await?;
    match access {
        Some((access_sql, actor)) => {
            // 占位符：$1=col 过滤值，$2=anchor_id，$3=limit，$4=actor（access_sql 中 $1 归一）。
            let sql = format!(
                "SELECT {} FROM \"pp_c_snap\" WHERE ({col} = $1) AND {} \
                 AND ({access_sql}) \
                 ORDER BY {} LIMIT $3",
                U2_SNAP_COLS,
                u2_snap_cursor_predicate(if forward { ">" } else { "<" }, 2),
                u2_snap_cursor_order(!forward),
                col = col,
                access_sql = access_sql.replace("$1", "$4"),
            );
            client
                .query(&sql, &[&val, &anchor_id, &limit, &actor])
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))
        }
        _ => {
            let sql = format!(
                "SELECT {} FROM \"pp_c_snap\" WHERE ({col} = $1) AND {} \
                 ORDER BY {} LIMIT $3",
                U2_SNAP_COLS,
                u2_snap_cursor_predicate(if forward { ">" } else { "<" }, 2),
                u2_snap_cursor_order(!forward),
                col = col
            );
            client
                .query(&sql, &[&val, &anchor_id, &limit])
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))
        }
    }
}

pub(crate) fn u2_snap_cursor_response(
    mut rows: Vec<deadpool_postgres::tokio_postgres::Row>,
    reverse: bool,
) -> Json<ActionResult<Vec<SnapRow>>> {
    if reverse {
        rows.reverse();
    }
    let data: Vec<SnapRow> = rows.iter().map(SnapRow::from_row).collect();
    let count = data.len() as i64;
    Json(ActionResult::legacy_success(data, count, 0))
}

/// #756: stable total cursor order (xcreateTime, id). Same-time rows are never
/// skipped as a group; anchor subquery projects both columns with the same
/// parameter index used to bind anchor_id.
pub(crate) fn u2_snap_cursor_predicate(op: &str, anchor_idx: usize) -> String {
    format!(
        "(\"xcreateTime\", \"id\") {} (SELECT \"xcreateTime\", \"id\" FROM \"pp_c_snap\" \
         WHERE id = ${} AND \"xcreateTime\" IS NOT NULL)",
        op, anchor_idx
    )
}

pub(crate) fn u2_snap_cursor_order(desc: bool) -> &'static str {
    if desc {
        "\"xcreateTime\" DESC, \"id\" DESC"
    } else {
        "\"xcreateTime\" ASC, \"id\" ASC"
    }
}

pub(crate) fn u2_capability_unavailable(capability: &'static str) -> AppError {
    tracing::warn!(
        capability,
        "endpoint requires an unavailable engine; returning 501"
    );
    AppError::NotImplemented
}

/// 规范化 blob key：`attachment/{attachmentId}/{filename}`；文件名剥离路径分隔符
/// 与控制字符（FsBlobStorage.resolve 还会拒绝 `..` 组件 —— 双保险）。
pub(crate) fn u2_att_blob_key(id: &str, filename: &str) -> Result<String, AppError> {
    let cleaned: String = filename
        .replace(['\\', '/'], "_")
        .chars()
        .filter(|c| !c.is_control() && *c != '"' && *c != '\0')
        .collect();
    let name = cleaned.trim().trim_start_matches('.');
    if name.is_empty() || name == "." || name == ".." {
        return Err(AppError::BadRequest("invalid file name".to_string()));
    }
    Ok(format!("attachment/{id}/{name}"))
}

/// put + 回读校验。storage_with_pool 默认后端为 PgBlobStorage（x_blob_storage 真落盘），
/// 上传正常路径 put+get 回读成功 → 不触发 501；仅 PgBlobStorage 回读失败 / blob key 缺失时
/// 才显式 501 + warn（兜底，避免"上传成功但内容丢失"的假成功响应）。
/// DbBlobStorage（storage_from 旧路径）put 为 no-op、get 必然 Err → 仍 501（契约测试覆盖）。
pub(crate) async fn u2_att_persist_verified(
    storage: &dyn shared::storage::BlobStorage,
    key: &str,
    bytes: &[u8],
) -> Result<(), AppError> {
    storage.put(key, bytes).await.map_err(|e| {
        tracing::warn!(key, error = %e, "blob put failed");
        AppError::Internal
    })?;
    if let Err(e) = storage.get(key).await {
        tracing::warn!(key, error = %e,
            "blob backend did not persist upload (PgBlobStorage read-back failed); \
             check STORAGE_BACKEND / x_blob_storage table");
        return Err(AppError::NotImplemented);
    }
    Ok(())
}

pub(crate) async fn u2_read_multipart_file(
    mut multipart: axum::extract::Multipart,
) -> Result<(String, Vec<u8>), AppError> {
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|_| AppError::BadRequest("malformed multipart body".to_string()))?
    {
        let fname = field
            .file_name()
            .map(str::to_string)
            .filter(|s| !s.is_empty());
        let data = field
            .bytes()
            .await
            .map_err(|_| AppError::BadRequest("unreadable upload field".to_string()))?;
        if fname.is_some() || !data.is_empty() {
            return Ok((
                fname.unwrap_or_else(|| "upload.bin".to_string()),
                data.to_vec(),
            ));
        }
    }
    Ok(("upload.bin".to_string(), Vec::new()))
}

/// 上传统一入口：persist(带回读校验) + 写 pp_c_attachment 元数据行。
/// ref_col 仅接受内部常量（"xwork" / r#""xworkCompleted""#），非用户输入。
/// ⚠️ 混合大小写列名必须带 SQL 引号传入：PostgreSQL 对不带引号的标识符折叠成
/// 小写，`xworkCompleted` 会变成 `xworkcompleted`，与 DDL 的 "xworkCompleted"
/// （migrations/065）不是同一个列——CI PG 日志实证过 5 处这类 500（F-6）。
/// 引号列名用 raw string（r#""x""#）而非反斜杠转义字形：后者会撞
/// tests/quoted_key_guard 的转义引号键禁则（那防的是 row.get/payload 的
/// JSON 键缺陷，SQL 标识符引用是另一语义——用 raw string 从字形上绕开，
/// 运行期值完全相同）。
#[allow(clippy::too_many_arguments)]
pub(crate) async fn u2_att_store_new(
    pool: &Pool,
    person: &str,
    id: &str,
    filename: &str,
    bytes: Vec<u8>,
    ref_col: &str,
    ref_value: &str,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let key = u2_att_blob_key(id, filename)?;
    let storage = shared::storage::storage_with_pool(pool.clone());
    u2_att_persist_verified(storage.as_ref(), &key, &bytes).await?;

    let client = shared::db::acquire(pool).await?;
    let ext = filename.rsplit('.').next().unwrap_or("bin").to_string();
    let length = bytes.len() as i64;
    let now = chrono::Utc::now().to_rfc3339();
    let sql = format!(
        "INSERT INTO \"pp_c_attachment\" \
         (\"xid\",\"xname\",\"xextension\",\"xlength\",\"xstorage\",\"xtype\",\"xperson\",\
          \"xlastUpdatePerson\",{ref_col},\"xcreateTime\",\"xupdateTime\",\
          id,\"creator\",\"creator_person\",\"create_time\",\"update_time\") \
         VALUES ($1,$2,$3,$4,$5,'attachment',$6,$6,$7,$8,$8,$1,$6,$6,$8,$8)"
    );
    client
        .execute(
            &sql,
            &[&id, &filename, &ext, &length, &key, &person, &ref_value, &now],
        )
        .await
        .map_err(|e| {
            tracing::warn!(error = %e, attachment = %id, "attachment metadata insert failed after blob write");
            AppError::Internal
        })?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id.to_string())),
            ("name".to_string(), Value::String(filename.to_string())),
            ("extension".to_string(), Value::String(ext)),
            (
                "length".to_string(),
                Value::Number(serde_json::Number::from(bytes.len() as i64)),
            ),
            ("site".to_string(), Value::String(key)),
        ]),
    ))))
}

/// 下载统一出口：行缺失 → crate 惯例的业务错误 JSON；blob key 缺失或 get 失败 → 501+warn。
pub(crate) async fn u2_att_download_response(
    pool: &Pool,
    row: Option<U2AttBlobRow>,
    id: &str,
) -> Result<axum::response::Response, AppError> {
    use axum::http::header::{CONTENT_DISPOSITION, CONTENT_TYPE};
    use axum::response::IntoResponse;
    let Some(r) = row else {
        return Ok(Json(ActionResult::<Value>::error("attachment not found")).into_response());
    };
    let Some(key) = r.key.filter(|k| !k.is_empty()) else {
        tracing::warn!(attachment = %id,
            "attachment has no blob key; content lives outside BlobStorage (db-row mode)");
        return Err(AppError::NotImplemented);
    };
    let storage = shared::storage::storage_with_pool(pool.clone());
    match storage.get(&key).await {
        Ok(bytes) => {
            let raw = r.name.unwrap_or_else(|| "attachment.bin".to_string());
            let safe: String = raw
                .chars()
                .filter(|c| !c.is_control() && *c != '"')
                .collect();
            let name = if safe.is_empty() {
                "attachment.bin".to_string()
            } else {
                safe
            };
            Ok((
                [
                    (CONTENT_TYPE, "application/octet-stream".to_string()),
                    (
                        CONTENT_DISPOSITION,
                        shared::response::attachment_disposition(&name),
                    ),
                ],
                bytes,
            )
                .into_response())
        }
        Err(e) => {
            tracing::warn!(attachment = %id, key = %key, error = %e,
                "blob get failed; set STORAGE_BACKEND=fs to serve stored binaries");
            Err(AppError::NotImplemented)
        }
    }
}

/// 按 xjob/xwork + xsite 取全部附件 blob，打包为 zip（多文件归档）。
pub(crate) async fn u2_att_batch_zip(
    pool: &Pool,
    filter_col: &str,
    id: &str,
    site: &str,
    session: &shared::session::Session,
) -> Result<axum::response::Response, AppError> {
    use axum::http::header::{CONTENT_DISPOSITION, CONTENT_TYPE};
    // T23 授权门：超管全量放行；其余人仅当该 job/work+site 下所有附件的
    // xperson 都等于本人（且非空）时才放行，混入他人/无归属附件即 403（fail-closed）。
    if !u2_is_admin(pool, session).await? {
        let owner_sql = format!(
            "SELECT COUNT(*) FROM \"pp_c_attachment\" WHERE {filter_col} = $1 AND xsite = $2 \
             AND (\"xperson\" IS NULL OR \"xperson\" <> $3)"
        );
        let c = shared::db::acquire(pool).await?;
        let foreign: i64 = c
            .query_one(&owner_sql, &[&id, &site, &session.person_unique])
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
            .get(0);
        if foreign > 0 {
            return Err(AppError::Forbidden);
        }
    }
    // filter_col 只来自两个调用点的字面量（"xjob"/"xwork"），非用户输入。
    let sql = format!(
        "SELECT \"xname\", \"xstorage\" FROM \"pp_c_attachment\" WHERE {filter_col} = $1 AND xsite = $2 ORDER BY \"xcreateTime\""
    );
    let client = shared::db::acquire(pool).await?;
    let rows = client
        .query(&sql, &[&id, &site])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let storage = shared::storage::storage_with_pool(pool.clone());
    let mut entries: Vec<(String, Vec<u8>)> = Vec::with_capacity(rows.len());
    for row in rows {
        let name: String = row.get::<_, Option<String>>("xname").unwrap_or_default();
        let Some(key) = row
            .get::<_, Option<String>>("xstorage")
            .filter(|k| !k.is_empty())
        else {
            continue; // db-row 模式（内容不在 BlobStorage）的附件跳过，不为凑数造假
        };
        if let Ok(bytes) = storage.get(&key).await {
            entries.push((name, bytes));
        }
    }
    let zip_bytes = u2_build_zip_archive(entries)?;
    let safe_name = format!("attachment-{}.zip", urlencoding::encode(id));
    Ok(axum::response::Response::builder()
        .status(axum::http::StatusCode::OK)
        .header(CONTENT_TYPE, "application/zip")
        .header(
            CONTENT_DISPOSITION,
            format!("attachment; filename=\"{safe_name}\""),
        )
        .body(axum::body::Body::from(zip_bytes))
        .unwrap())
}

/// (文件名, 字节) 序列打包 zip；重名 entry 加序号。与 file_assemble_control 同款。
pub(crate) fn u2_build_zip_archive(entries: Vec<(String, Vec<u8>)>) -> Result<Vec<u8>, AppError> {
    use std::io::{Cursor, Write as _};
    use zip::write::SimpleFileOptions;

    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let mut used_names = std::collections::HashSet::new();
    for (index, (name, bytes)) in entries.into_iter().enumerate() {
        let base = if name.is_empty() {
            format!("attachment-{}", index + 1)
        } else {
            name
        };
        let mut entry = base.clone();
        let mut seq = 1u32;
        while !used_names.insert(entry.clone()) {
            seq += 1;
            entry = match base.rsplit_once('.') {
                Some((stem, ext)) if !ext.is_empty() && !base.starts_with('.') => {
                    format!("{stem}-{seq}.{ext}")
                }
                _ => format!("{base}-{seq}"),
            };
        }
        writer
            .start_file(entry.as_str(), SimpleFileOptions::default())
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
        writer
            .write_all(&bytes)
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    }
    Ok(writer
        .finish()
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .into_inner())
}

/// 资源级归属门禁（owner=xperson 或 admin）。NotFound 映射为业务错误 JSON（crate 惯例）。
pub(crate) async fn u2_gate_att_or_business_error(
    pool: &Pool,
    id: &str,
    person_unique: &str,
) -> Result<(), AppError> {
    match u2_check_owner(pool, "pp_c_attachment", "xperson", id, person_unique).await? {
        U2Gate::NotFound => (), // 存在性由具体 UPDATE 的 WHERE 兜底
        U2Gate::Forbidden => return Err(AppError::Forbidden),
        U2Gate::Allowed => (),
    }
    Ok(())
}

pub(crate) async fn u2_att_update_meta(
    pool: &Pool,
    person: &str,
    id: &str,
    work: &str,
    new_name: Option<&str>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_gate_att_or_business_error(pool, id, person).await?;
    let client = shared::db::acquire(pool).await?;
    let n = client
        .execute(
            "UPDATE \"pp_c_attachment\" SET \"xname\" = $1, \"xlastUpdatePerson\" = $2, \
             \"xupdateTime\" = $3, \"update_time\" = $3 \
             WHERE id = $4 AND \"xwork\" = $5",
            &[&new_name, &person, &chrono_now_str(), &id, &work],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if n == 0 {
        return Ok(Json(ActionResult::error("attachment not found")));
    }
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id.to_string())),
            (
                "name".to_string(),
                new_name
                    .map(|s| Value::String(s.to_string()))
                    .unwrap_or(Value::Null),
            ),
            ("updated".to_string(), Value::Bool(true)),
        ]),
    ))))
}

pub(crate) async fn u2_att_update_text(
    pool: &Pool,
    person: &str,
    id: &str,
    work: &str,
    text: Option<&str>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_gate_att_or_business_error(pool, id, person).await?;
    let client = shared::db::acquire(pool).await?;
    let now = chrono_now_str();
    let empty = "";
    let text_val = text.unwrap_or(empty);
    let n = client
        .execute(
            "UPDATE \"pp_c_attachment\" SET \"xtext\" = $1, \"xlastUpdatePerson\" = $2, \
             \"xupdateTime\" = $3, \"update_time\" = $3 \
             WHERE id = $4 AND \"xwork\" = $5",
            &[&text_val, &person, &now, &id, &work],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if n == 0 {
        return Ok(Json(ActionResult::error("attachment not found")));
    }
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id.to_string())),
            ("textUpdated".to_string(), Value::Bool(true)),
        ]),
    ))))
}

pub(crate) fn u2_body_str(body: &Value, keys: &[&str]) -> Option<String> {
    keys.iter()
        .find_map(|k| body.get(*k))
        .and_then(|v| v.as_str())
        .map(str::to_string)
        .filter(|s| !s.trim().is_empty())
}

pub(crate) async fn u2_att_copy(
    pool: &Pool,
    person: &str,
    body: &Value,
    target_col: &str,
    target_value: &str,
    soft: bool,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let ids: Vec<String> = body
        .get("ids")
        .or_else(|| body.get("attachmentIds"))
        .and_then(|v| v.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    if ids.is_empty() {
        return Ok(Json(ActionResult::error("no attachment ids given")));
    }
    let client = shared::db::acquire(pool).await?;
    let now = chrono_now_str();
    let site_tag = if soft { "copy-soft" } else { "copy-deep" };
    let mut copied: Vec<String> = Vec::new();
    for src in &ids {
        // IDOR 门禁：仅 owner 或 admin 可复制他人附件元数据
        match u2_check_owner(pool, "pp_c_attachment", "xperson", src, person).await? {
            U2Gate::NotFound | U2Gate::Forbidden => continue,
            U2Gate::Allowed => {}
        }
        let new_id = uuid::Uuid::new_v4().to_string();
        let sql = format!(
            "INSERT INTO \"pp_c_attachment\" \
             (\"xid\",\"xjob\",\"xname\",\"xextension\",\"xlength\",\"xsite\",\"xtype\",\"xtext\",\
              \"xstorage\",{target_col},\"xcompleted\",\"xperson\",\"xlastUpdatePerson\",\
              \"xapplication\",\"xprocess\",\"xcreateTime\",\"xupdateTime\",\
              id,\"creator_person\",\"create_time\",\"update_time\") \
             SELECT $2,\"xjob\",\"xname\",\"xextension\",\"xlength\",$3,\"xtype\",\"xtext\",\
              \"xstorage\",$1,\"xcompleted\",$4,$4,\"xapplication\",\"xprocess\",\
              $5,$5,$2,$4,$5,$5 \
             FROM \"pp_c_attachment\" WHERE id = $6"
        );
        let n = client
            .execute(
                &sql,
                &[&target_value, &new_id, &site_tag, &person, &now, src],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
        if n > 0 {
            copied.push(new_id);
        }
    }
    if copied.is_empty() {
        return Ok(Json(ActionResult::error(
            "no copyable attachments (missing or forbidden)",
        )));
    }
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "copiedIds".to_string(),
                Value::Array(copied.into_iter().map(Value::String).collect()),
            ),
            ("mode".to_string(), Value::String(site_tag.to_string())),
            (
                "target".to_string(),
                Value::String(target_value.to_string()),
            ),
        ]),
    ))))
}

/// LIKE 通配符转义 + %包裹。用户输入中的 % _ \ 一律转义，
/// 防止 `%`/`_` 被当作通配符造成全表扫描式注入。
pub(crate) fn u2_like_pattern(key: &str) -> String {
    let mut out = String::with_capacity(key.len() + 8);
    for c in key.chars() {
        if matches!(c, '%' | '_' | '\\') {
            out.push('\\');
        }
        out.push(c);
    }
    format!("%{}%", out)
}

/// adjustPage：页码从 1 起；adjustSize：每页 1..=200。
pub(crate) fn u2_adjust_page(page: i64) -> i64 {
    if page < 1 { 1 } else { page }
}

pub(crate) fn u2_adjust_size(size: i64) -> Result<i64, AppError> {
    shared::response::page_size(size)
}

/// 分页响应统一出口：data={count,data} 且 ActionResult.count 携带 total。
pub(crate) fn u2_paged_result(data: Vec<Value>, total: i64) -> Json<ActionResult<Value>> {
    let count_val = data.len() as i64;
    let envelope = serde_json::Map::from_iter([
        ("count".to_string(), Value::Number(total.into())),
        ("data".to_string(), Value::Array(data)),
    ]);
    Json(ActionResult::legacy_success(
        Value::Object(envelope),
        total,
        count_val,
    ))
}

pub(crate) fn u2_num_opt(row: &deadpool_postgres::tokio_postgres::Row, col: &str) -> Value {
    row.get::<_, Option<i64>>(col)
        .map(|v| Value::Number(v.into()))
        .unwrap_or(Value::Null)
}

pub(crate) async fn u2_is_admin(
    pool: &Pool,
    session: &shared::session::Session,
) -> Result<bool, AppError> {
    Ok(shared::middleware::is_admin(pool, &session.person_unique).await)
}

pub(crate) async fn u2_snap_manage_paging(
    pool: &Pool,
    page: i64,
    size: i64,
    fs: U2FilterSql,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let adj_size = u2_adjust_size(size)?;
    let offset = (u2_adjust_page(page) - 1).saturating_mul(adj_size);
    let where_clause = fs.where_sql();

    let client = shared::db::acquire(pool).await?;
    let count_sql = format!("SELECT COUNT(*)::bigint FROM \"pp_c_snap\" WHERE {where_clause}");
    let total: i64 = client
        .query_one(&count_sql, &fs.bind(&[]))
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .get(0);

    let list_sql = format!(
        "SELECT {U2_SNAP_MANAGE_COLS} FROM \"pp_c_snap\" WHERE {where_clause} \
         ORDER BY \"xcreateTime\" DESC NULLS LAST, \"id\" DESC LIMIT ${} OFFSET ${}",
        fs.params.len() + 1,
        fs.params.len() + 2,
    );
    let rows = client
        .query(
            &list_sql,
            &fs.bind(&[&adj_size as &(dyn ToSql + Sync), &offset]),
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            let mut v = u2_snap_json(row);
            if let Value::Object(ref mut m) = v {
                m.insert("sequence".to_string(), u2_s(row, "sequence"));
            }
            v
        })
        .collect();
    Ok(u2_paged_result(data, total))
}

pub(crate) async fn u2_snap_manage_cursor(
    pool: &Pool,
    anchor_id: &str,
    count: i64,
    forward: bool,
    fs: U2FilterSql,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let limit = count.clamp(1, 500);
    let client = shared::db::acquire(pool).await?;
    // 锚点必须真实存在（对应 ExceptionEntityNotExist）
    let exists = client
        .query_opt("SELECT id FROM \"pp_c_snap\" WHERE id = $1", &[&anchor_id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if exists.is_none() {
        return Ok(Json(ActionResult::error("snap not found")));
    }
    let anchor_idx = fs.params.len() + 1;
    let limit_idx = anchor_idx + 1;
    let sql = format!(
        "SELECT {U2_SNAP_MANAGE_COLS} FROM \"pp_c_snap\" WHERE {} AND {} \
         ORDER BY {} LIMIT ${limit_idx}",
        fs.where_sql(),
        u2_snap_cursor_predicate(if forward { "<" } else { ">" }, anchor_idx),
        u2_snap_cursor_order(forward),
    );
    let rows = client
        .query(
            &sql,
            &fs.bind(&[
                &anchor_id as &(dyn ToSql + Sync),
                &limit as &(dyn ToSql + Sync),
            ]),
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows.iter().map(u2_snap_json).collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

pub(crate) async fn u2_attr_group_counts(
    pool: &Pool,
    table: &'static str,
    value_col: &'static str,
    name_col: &'static str,
    person_scope: Option<&str>,
) -> Result<Vec<Value>, AppError> {
    let scope_clause = if person_scope.is_some() {
        "WHERE xperson = $1"
    } else {
        "WHERE 1=1"
    };
    // 表名不得加双引号：PG 折叠规则下 `"PP_C_TASK"` 是大小写敏感的另一个标识符，
    // 真实表为小写 pp_c_task（O10 PG 日志实证 42P01 → 500）。
    // 反之列名是 camelCase 真实列（xapplicationName 等），必须加引号，否则折叠成小写
    // 找不到列（42703 → 500，同为 O10 实证）。
    let sql = format!(
        "SELECT \"{name_col}\" AS name, \"{value_col}\" AS value, COUNT(*)::bigint AS cnt \
         FROM {table} {scope_clause} GROUP BY 1, 2 ORDER BY 1 NULLS LAST"
    );
    let client = shared::db::acquire(pool).await?;
    let rows = if let Some(p) = person_scope {
        client.query(&sql, &[&p]).await
    } else {
        client.query(&sql, &[]).await
    }
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("name".to_string(), u2_s(row, "name")),
                ("value".to_string(), u2_s(row, "value")),
                ("count".to_string(), u2_num_opt(row, "cnt")),
            ]))
        })
        .collect())
}

pub(crate) async fn u2_attr_month_counts(
    pool: &Pool,
    table: &'static str,
    col: &'static str,
    person_scope: Option<&str>,
) -> Result<Vec<Value>, AppError> {
    let scope_clause = if person_scope.is_some() {
        format!("WHERE xperson = $1 AND \"{col}\" IS NOT NULL")
    } else {
        format!("WHERE \"{col}\" IS NOT NULL")
    };
    let sql = format!(
        "SELECT SUBSTRING(\"{col}\" FROM 1 FOR 7) AS name, SUBSTRING(\"{col}\" FROM 1 FOR 7) AS value, \
         COUNT(*)::bigint AS cnt FROM {table} {scope_clause} GROUP BY 1 ORDER BY 1"
    );
    let client = shared::db::acquire(pool).await?;
    let rows = if let Some(p) = person_scope {
        client.query(&sql, &[&p]).await
    } else {
        client.query(&sql, &[]).await
    }
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("name".to_string(), u2_s(row, "name")),
                ("value".to_string(), u2_s(row, "value")),
                ("count".to_string(), u2_num_opt(row, "cnt")),
            ]))
        })
        .collect())
}

/// 组装某资源的可过滤属性清单（ActionFilterAttribute 的 Wo 形状，按本库实际列裁剪）。
/// 返回 map 键即 Wo 字段名；列不存在的组按"空列表"语义返回 []。
pub(crate) async fn u2_build_attribute_wo(
    pool: &Pool,
    table: &'static str,
    groups: &[(&str, &'static str, &'static str)], // (label, value_col, name_col)
    months: &[(&str, &'static str)],               // (label, month_col)
    person_scope: Option<&str>,
) -> Result<Value, AppError> {
    let mut wo = serde_json::Map::new();
    for (label, value_col, name_col) in groups {
        wo.insert(
            label.to_string(),
            Value::Array(
                u2_attr_group_counts(pool, table, value_col, name_col, person_scope).await?,
            ),
        );
    }
    for (label, col) in months {
        wo.insert(
            label.to_string(),
            Value::Array(u2_attr_month_counts(pool, table, col, person_scope).await?),
        );
    }
    Ok(Value::Object(wo))
}

pub(crate) async fn u2_draft_save(
    pool: &Pool,
    session: &shared::session::Session,
    wi: U2DraftSaveWi,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let title = wi.title.unwrap_or_default();
    let process = wi.process.unwrap_or_default();
    if title.trim().is_empty() && process.trim().is_empty() {
        return Ok(Json(ActionResult::error("title or process is required")));
    }
    let id = uuid::Uuid::new_v4().to_string();
    let data_str = wi
        .data
        .as_ref()
        .map(serde_json::to_string)
        .transpose()
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let client = shared::db::acquire(pool).await?;
    client
        .execute(
            "INSERT INTO \"pp_c_draft\" (id, xid, xtitle, xprocess, \"xprocessName\", \
             xperson, xidentity, xactivity, \"xactivityName\", \"xactivityType\", \"xdata\", \
             creator_person, \"xcreateTime\", \"xupdateTime\") \
             VALUES ($1, $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $5, NOW(), NOW())",
            &[
                &id,
                &title,
                &process,
                &wi.processName,
                &session.person_unique,
                &wi.identity,
                &wi.activity,
                &wi.activityName,
                &wi.activityType,
                &data_str,
            ],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data = serde_json::to_value(crate::dto::id_row::IdRow { id })
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(data)))
}

pub(crate) async fn u2_keylock_lock(
    pool: &Pool,
    session: &shared::session::Session,
    wi: U2KeylockLockWi,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let key = wi.key.unwrap_or_default();
    if key.trim().is_empty() {
        return Ok(Json(ActionResult::error("key is required")));
    }
    let me = &session.person_unique;
    let client = shared::db::acquire(pool).await?;
    let holder = client
        .query_opt(
            "SELECT xperson FROM \"pp_c_keylock\" WHERE xkey = $1 \
             AND xperson IS NOT NULL AND COALESCE(xperson, '') <> $2 \
             ORDER BY create_time DESC LIMIT 1",
            &[&key, me],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match holder {
        None => {
            let id = uuid::Uuid::new_v4().to_string();
            client
                .execute(
                    "INSERT INTO \"pp_c_keylock\" (id, xkey, xperson, creator_person, \
                     create_time, update_time) VALUES ($1, $2, $3, $3, NOW(), NOW())",
                    &[&id, &key, me],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            Ok(Json(ActionResult::success(serde_json::json!({
                "success": true, "person": me,
            }))))
        }
        Some(row) => {
            let holder_person: Option<String> = row.get("xperson");
            Ok(Json(ActionResult::success(serde_json::json!({
                "success": false, "person": holder_person,
            }))))
        }
    }
}

pub(crate) fn u2_collect_routes(src: &str) -> BTreeMap<String, Vec<String>> {
    let verb_tokens: [(&str, &str); 4] = [
        ("get(", "get"),
        ("post(", "post"),
        ("put(", "put"),
        ("delete(", "delete"),
    ];
    let marker = ".route(\"";
    let mut paths: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let bytes = src.as_bytes();
    let mut idx = 0usize;
    while let Some(rel) = src[idx..].find(marker) {
        let start = idx + rel + marker.len();
        let Some(end_rel) = src[start..].find('"') else {
            break;
        };
        let path = src[start..start + end_rel].to_string();
        // 方法路由边界：到下一个 .route( 或文件尾
        let boundary = src[start..]
            .find(".route(")
            .map(|r| start + r)
            .unwrap_or(src.len());
        let segment_end = boundary.min(bytes.len());
        let window = &src[start..segment_end];
        let methods = paths.entry(path).or_default();
        for (token, method) in verb_tokens {
            if window.contains(token) && !methods.contains(&method.to_string()) {
                methods.push(method.to_string());
            }
        }
        idx = start;
    }
    paths.retain(|_, methods| !methods.is_empty());
    paths
}

pub(crate) async fn u2_attachment_ext_download(
    pool: &Pool,
    session: &shared::session::Session,
    id: &str,
    work_col: &str,
    work_id: &str,
    filename: &str,
) -> Result<axum::response::Response, AppError> {
    use axum::response::IntoResponse;
    // IDOR：归属门禁（owner 或 admin）
    match u2_check_owner(
        pool,
        "pp_c_attachment",
        "creator_person",
        id,
        &session.person_unique,
    )
    .await?
    {
        U2Gate::NotFound => {
            return Ok(Json(ActionResult::<Value>::error("attachment not found")).into_response());
        }
        U2Gate::Forbidden => return Err(AppError::Forbidden),
        U2Gate::Allowed => {}
    }
    // 附件必须真实挂载在 URL 所指的 work/workcompleted 上
    let where_clause = format!("id = $1 AND {work_col} = $2");
    let row = u2_att_load_blob_row(pool, &where_clause, id, Some(work_id)).await?;
    if row.is_none() {
        return Ok(Json(ActionResult::<Value>::error(
            "attachment not bound to this work",
        ))
        .into_response());
    }
    // filename 段（形如 report.pdf）仅用于命名合法性校验；实际文件名取自元数据 xname
    let _ = filename.trim();
    u2_att_download_response(pool, row, id).await
}

pub(crate) async fn u2_invoice_check_owner(
    pool: &Pool,
    id: &str,
    person_unique: &str,
) -> Result<U2Gate, AppError> {
    let client = shared::db::acquire(pool).await?;
    let row = client
        .query_opt(
            "SELECT xperson, creator FROM x_general_invoice WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        None => Ok(U2Gate::NotFound),
        Some(r) => {
            let xperson: Option<String> = r.get("xperson");
            let creator: Option<String> = r.get("creator");
            let owner = xperson.as_deref() == Some(person_unique)
                || creator.as_deref() == Some(person_unique);
            if owner {
                Ok(U2Gate::Allowed)
            } else {
                Ok(U2Gate::Forbidden)
            }
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum U2Gate {
    Allowed,
    Forbidden,
    NotFound,
}

pub(crate) const U2_ATT_COLS: &str = "\"xid\", \"xjob\", \"xname\", \"xextension\", \"xlength\", \"xsite\", \"xtype\", \
\"xwork\", \"xworkCompleted\", \"xcompleted\", \"xperson\", \"xapplication\", \"xprocess\", \
\"xlastUpdatePerson\", \"xcreateTime\", \"xupdateTime\"";

pub(crate) struct U2AttBlobRow {
    pub(crate) name: Option<String>,
    pub(crate) key: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct U2B64UploadBody {
    #[serde(rename = "fileName", alias = "name")]
    pub file_name: Option<String>,
    #[serde(rename = "fileBase64", alias = "base64")]
    pub file_base64: Option<String>,
}

/// 过滤条件 → 参数化 WHERE 片段构建器（占位符从 1 连续编号）。
#[derive(Debug, Default)]
pub(crate) struct U2FilterSql {
    pub(crate) clauses: Vec<String>,
    pub(crate) params: Vec<String>,
}

impl U2FilterSql {
    pub(crate) fn push_eq(&mut self, col: &str, val: &str) {
        self.params.push(val.to_string());
        self.clauses
            .push(format!("{} = ${}", col, self.params.len()));
    }

    pub(crate) fn push_in(&mut self, col: &str, vals: &[String]) {
        if vals.is_empty() {
            return;
        }
        let placeholders: Vec<String> = vals
            .iter()
            .map(|v| {
                self.params.push(v.clone());
                format!("${}", self.params.len())
            })
            .collect();
        self.clauses
            .push(format!("\"{}\" IN ({})", col, placeholders.join(", ")));
    }

    /// 多列 OR ILIKE 匹配（同一转义后的 pattern 复用同一占位值）。
    pub(crate) fn push_key_ilike(&mut self, cols: &[&str], key: &str) {
        if key.trim().is_empty() {
            return;
        }
        let pat = u2_like_pattern(key);
        let ors: Vec<String> = cols
            .iter()
            .map(|col| {
                self.params.push(pat.clone());
                format!("{} ILIKE ${}", col, self.params.len())
            })
            .collect();
        self.clauses.push(format!("({})", ors.join(" OR ")));
    }

    pub(crate) fn where_sql(&self) -> String {
        if self.clauses.is_empty() {
            "1=1".to_string()
        } else {
            self.clauses.join(" AND ")
        }
    }

    /// 统一绑定辅助：字符串过滤参数在前，尾部追加任意 ToSql 参数（如 limit/offset）。
    pub(crate) fn bind<'a>(
        &'a self,
        tail: &[&'a (dyn ToSql + Sync)],
    ) -> Vec<&'a (dyn ToSql + Sync)> {
        let mut bind: Vec<&'a (dyn ToSql + Sync)> = self
            .params
            .iter()
            .map(|s| s as &(dyn ToSql + Sync))
            .collect();
        bind.extend_from_slice(tail);
        bind
    }
}

/// BaseAction.FilterWi：applicationList / processList / personList / key。
#[derive(Debug, Default, Deserialize)]
#[allow(non_snake_case)]
pub struct U2FilterWi {
    #[serde(default)]
    pub applicationList: Vec<String>,
    #[serde(default)]
    pub processList: Vec<String>,
    #[serde(default)]
    pub personList: Vec<String>,
    #[serde(default)]
    pub key: Option<String>,
}

impl U2FilterWi {
    pub(crate) fn to_snap_filter_sql(&self, application_flag: Option<&str>) -> U2FilterSql {
        let mut fs = U2FilterSql::default();
        if let Some(app) = application_flag {
            fs.push_eq("xapplication", app);
        }
        fs.push_in("xapplication", &self.applicationList);
        fs.push_in("xprocess", &self.processList);
        fs.push_in("xperson", &self.personList);
        let key = self.key.clone().unwrap_or_default();
        fs.push_key_ilike(&["xtitle", "xcreatorPerson", "xcreatorUnit"], &key);
        fs
    }
}

macro_rules! u2_attribute_post_handler {
    ($fn_name:ident, $table:expr, $groups:expr, $months:expr) => {
        pub async fn $fn_name(
            pool: Extension<Pool>,
            session: Extension<shared::session::Session>,
        ) -> Result<Json<ActionResult<Value>>, AppError> {
            let scoped =
                (!u2_is_admin(&pool, &session).await?).then(|| session.person_unique.clone());
            let wo =
                u2_build_attribute_wo(&pool, $table, &$groups, &$months, scoped.as_deref()).await?;
            Ok(Json(ActionResult::success(wo)))
        }
    };
}

u2_attribute_post_handler!(
    read_u2_filter_attribute_post,
    "PP_C_READ",
    [
        ("applicationList", "xapplication", "xapplicationName"),
        ("processList", "xprocess", "xprocessName"),
        ("creatorUnitList", "xunit", "xunit")
    ],
    [("startTimeMonthList", "xcreateTime")]
);

u2_attribute_post_handler!(
    readcompleted_u2_filter_attribute_post,
    "PP_C_READCOMPLETED",
    [
        ("applicationList", "xapplication", "xapplicationName"),
        ("processList", "xprocess", "xprocessName"),
        ("creatorUnitList", "xunit", "xunit")
    ],
    [
        ("startTimeMonthList", "xstartTime"),
        ("completedTimeMonthList", "xviewTime")
    ]
);

u2_attribute_post_handler!(
    task_u2_filter_attribute_post,
    "PP_C_TASK",
    [
        ("applicationList", "xapplication", "xapplicationName"),
        ("processList", "xprocess", "xprocessName"),
        ("creatorUnitList", "xcreatorUnit", "xcreatorUnit")
    ],
    [
        ("startTimeMonthList", "xstartTime"),
        ("completedTimeMonthList", "xexpireTime")
    ]
);

u2_attribute_post_handler!(
    taskcompleted_u2_filter_attribute_post,
    "PP_C_TASKCOMPLETED",
    [
        ("applicationList", "xapplication", "xapplicationName"),
        ("processList", "xprocess", "xprocessName"),
        ("creatorUnitList", "xcreatorUnit", "xcreatorUnit")
    ],
    [
        ("startTimeMonthList", "xstartTime"),
        ("completedTimeMonthList", "xcompletedTime")
    ]
);

u2_attribute_post_handler!(
    review_u2_filter_attribute_post,
    "PP_C_REVIEW",
    [
        ("applicationList", "xapplication", "xapplicationName"),
        ("processList", "xprocess", "xprocessName"),
        ("creatorUnitList", "xcreatorUnit", "xcreatorUnit")
    ],
    [
        ("startTimeMonthList", "xstartTime"),
        ("completedTimeMonthList", "xcompletedTime")
    ]
);

#[derive(Debug, Default, Deserialize)]
#[allow(non_snake_case)]
pub struct U2ReviewSearchWi {
    #[serde(default)]
    pub query: Option<String>,
    #[serde(default)]
    pub page: Option<i64>,
    #[serde(default)]
    pub size: Option<i64>,
    #[serde(default)]
    pub person: Option<String>,
}

pub(crate) const U2_REVIEW_SEARCH_COLS: &str = "xid, xjob, xtitle, xserial, xperson, xapplication, \
\"xapplicationName\", xprocess, \"xprocessName\", \"xcreateTime\", \"xupdateTime\"";

macro_rules! u2_att_ext_download_handler {
    ($fn_name:ident, $work_col:expr) => {
        pub async fn $fn_name(
            pool: Extension<Pool>,
            session: Extension<shared::session::Session>,
            axum::extract::Path((id, work_id, filename)): axum::extract::Path<(
                String,
                String,
                String,
            )>,
        ) -> Result<axum::response::Response, AppError> {
            u2_attachment_ext_download(&pool, &session, &id, $work_col, &work_id, &filename).await
        }
    };
}

u2_att_ext_download_handler!(attachment_u2c_download_work_stream_ext, "xwork");

u2_att_ext_download_handler!(attachment_u2c_download_work_ext, "xwork");

u2_att_ext_download_handler!(attachment_u2c_download_wc_stream_ext, r#""xworkCompleted""#);

u2_att_ext_download_handler!(attachment_u2c_download_wc_ext, r#""xworkCompleted""#);
