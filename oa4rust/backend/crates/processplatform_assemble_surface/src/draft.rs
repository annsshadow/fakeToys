// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::*;

#[allow(non_snake_case)]
pub(crate) async fn draft_list_my_paging_page_size_size_core(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    page: i64,
    size: i64,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_require_session(session)?;
    let (size, offset) = shared::response::page_window(page, size)?;
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            r#"SELECT d.xid AS xid, COALESCE(d.xtitle, '') AS xtitle, COALESCE(d.xperson, '') AS xperson, COALESCE(d.xidentity, '') AS xidentity, COALESCE(d.xapplication, '') AS xapplication, COALESCE(d."xapplicationName", '') AS "xapplicationName", COALESCE(d.xprocess, '') AS xprocess, COALESCE(d."xprocessName", '') AS "xprocessName", COALESCE(d."xprocessAlias", '') AS "xprocessAlias", COALESCE(d.xactivity, '') AS xactivity, COALESCE(d."xactivityName", '') AS "xactivityName", COALESCE(d."xactivityType", '') AS "xactivityType", COALESCE(d."xactivityToken", '') AS "xactivityToken", COALESCE(d."xcreateTime", '') AS "xcreateTime", COALESCE(d."xupdateTime", '') AS "xupdateTime", COALESCE(d.xstatus, '') AS xstatus FROM pp_c_draft d WHERE d.xperson = $3 AND d.deleted_at IS NULL ORDER BY d."xcreateTime" DESC NULLS LAST, d.xid LIMIT $1::bigint OFFSET $2::bigint"#,
            &[&size, &offset, &session.person_unique],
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
                (
                    "title".to_string(),
                    Value::String(row.get::<_, Option<String>>("xtitle").unwrap_or_default()),
                ),
                (
                    "process".to_string(),
                    Value::String(row.get::<_, Option<String>>("xprocess").unwrap_or_default()),
                ),
                (
                    "processName".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("xprocessName")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "status".to_string(),
                    Value::String(row.get::<_, Option<String>>("xstatus").unwrap_or_default()),
                ),
            ]))
        })
        .collect();

    let total: i64 = client
        .query_one(
            "SELECT COUNT(*) FROM pp_c_draft d WHERE d.xperson = $1 AND d.deleted_at IS NULL",
            &[&session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .get(0);
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        total,
        0,
    )))
}

#[allow(non_snake_case)]
pub async fn draft_list_my_paging_page_size_size(
    pool: Extension<Pool>,
    axum::extract::Path((page, size)): axum::extract::Path<(i64, i64)>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    draft_list_my_paging_page_size_size_core(pool, session, page, size).await
}

#[allow(non_snake_case)]
pub async fn draft_list_my_paging_page_size_size_p3(
    pool: Extension<Pool>,
    axum::extract::Path((page, size, _s2)): axum::extract::Path<(i64, i64, String)>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    draft_list_my_paging_page_size_size_core(pool, session, page, size).await
}

#[allow(non_snake_case)]
pub async fn draft_list_id_next_count(
    pool: Extension<Pool>,
    axum::extract::Path((id, _count)): axum::extract::Path<(String, i64)>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u4_require_ppc_person(&pool.0, session, "PP_C_DRAFT", &id).await?;
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, xtitle, xperson, xidentity, xapplication, \"xapplicationName\", xprocess, \"xprocessName\", \"xprocessAlias\", xactivity, \"xactivityName\", \"xactivityType\", \"xactivityToken\", \"xcreateTime\", \"xupdateTime\" FROM PP_C_DRAFT WHERE xid = $1 ORDER BY \"xcreateTime\" DESC",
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

    {
        let count = data.len() as i64;
        Ok(Json(ActionResult::legacy_success(
            Value::Array(data),
            count,
            0,
        )))
    }
}

#[allow(non_snake_case)]
pub async fn draft_list_id_prev_count(
    pool: Extension<Pool>,
    axum::extract::Path((id, _count)): axum::extract::Path<(String, i64)>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u4_require_ppc_person(&pool.0, session, "PP_C_DRAFT", &id).await?;
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, xtitle, xperson, xidentity, xapplication, \"xapplicationName\", xprocess, \"xprocessName\", \"xprocessAlias\", xactivity, \"xactivityName\", \"xactivityType\", \"xactivityToken\", \"xcreateTime\", \"xupdateTime\" FROM PP_C_DRAFT WHERE xid = $1 ORDER BY \"xcreateTime\" DESC",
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

    {
        let count = data.len() as i64;
        Ok(Json(ActionResult::legacy_success(
            Value::Array(data),
            count,
            0,
        )))
    }
}

#[allow(non_snake_case)]
pub async fn draft_mockputtopost(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u4_require_ppc_person(&pool.0, session, "PP_C_DRAFT", &id).await?;
    let client = shared::db::acquire(&pool).await?;
    let result = client
        .execute(
            "UPDATE PP_C_DRAFT SET \"xupdateTime\" = NOW() WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("draft not found")));
    }

    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_DRAFT WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("xid").unwrap_or_default()),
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
            ]));
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("draft not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn draft_process_processFlag(
    pool: Extension<Pool>,
    axum::extract::Path(processFlag): axum::extract::Path<String>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u4_require_ppc_person(&pool.0, session, "PP_C_DRAFT", &processFlag).await?;
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xtitle, xperson, xidentity, xapplication, \"xapplicationName\", xprocess, \"xprocessName\", \"xprocessAlias\", xactivity, \"xactivityName\", \"xactivityType\", \"xactivityToken\", \"xcreateTime\", \"xupdateTime\" FROM PP_C_DRAFT WHERE xid = $1",
            &[&processFlag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("xid").unwrap_or_default()),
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
            ]));
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("draft not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn draft_id(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u4_require_ppc_person(&pool.0, session, "PP_C_DRAFT", &id).await?;
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xtitle, xperson, xidentity, xapplication, \"xapplicationName\", xprocess, \"xprocessName\", \"xprocessAlias\", xactivity, \"xactivityName\", \"xactivityType\", \"xactivityToken\", \"xcreateTime\", \"xupdateTime\", \"xdata\" FROM PP_C_DRAFT WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("xid").unwrap_or_default()),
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
                (
                    "data".to_string(),
                    row.get::<_, Option<String>>("xdata")
                        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
                        .unwrap_or_else(|| Value::Object(serde_json::Map::new())),
                ),
                (
                    "title".to_string(),
                    Value::String(row.get::<_, Option<String>>("xtitle").unwrap_or_default()),
                ),
                (
                    "process".to_string(),
                    Value::String(row.get::<_, Option<String>>("xprocess").unwrap_or_default()),
                ),
                (
                    "processName".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("xprocessName")
                            .unwrap_or_default(),
                    ),
                ),
            ]));
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("draft not found"))),
    }
}

/// 草稿删除的唯一实现：先过归属门（无会话 401、他人 403），再回读要被删的行
/// （删除前的时间戳要回给客户端），**只删一次**。行不存在或并发被删掉时回原有
/// \`draft not found\` 信封（200 type=error，不是 500）。
///
/// \`DELETE /draft/{id}\` 与 \`POST /draft/mockdeletetoget/{id}\`（及其 GET 别名）共用本函数，
/// 两条路由的门禁与信封逐字一致；历史缺陷是 DELETE 绑了只读详情 handler（一行不删却回
/// success），而 mockdeletetoget 删两次、第二次必然 0 行，于是恒回 not found。
pub(crate) async fn draft_delete_core(
    pool: &Pool,
    session: Option<Extension<shared::session::Session>>,
    id: String,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u4_require_ppc_person(pool, session, "PP_C_DRAFT", &id).await?;
    let client = shared::db::acquire(pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_DRAFT WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let Some(row) = row else {
        return Ok(Json(ActionResult::error("draft not found")));
    };

    let result = client
        .execute("DELETE FROM PP_C_DRAFT WHERE xid = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("draft not found")));
    }

    let data = Value::Object(serde_json::Map::from_iter([
        (
            "id".to_string(),
            Value::String(row.get::<_, Option<String>>("xid").unwrap_or_default()),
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
    ]));
    Ok(Json(ActionResult::success(data)))
}

/// \`DELETE /draft/{id}\`：真删（不是只读详情）。
#[allow(non_snake_case)]
pub async fn draft_id_delete(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    draft_delete_core(&pool.0, session, id).await
}

#[allow(non_snake_case)]
pub async fn draft_id_mockdeletetoget(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    draft_delete_core(&pool.0, session, id).await
}

#[allow(non_snake_case)]
pub async fn draft_id_start(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u4_require_ppc_person(&pool.0, session, "PP_C_DRAFT", &id).await?;
    let client = shared::db::acquire(&pool).await?;
    let result = client
        .execute(
            "UPDATE PP_C_DRAFT SET xstatus = $1, \"xupdateTime\" = NOW() WHERE xid = $2",
            &[&DRAFT_STARTED_STATUS, &id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("draft not found")));
    }

    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_DRAFT WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("xid").unwrap_or_default()),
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
            ]));
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("draft not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn draft_u2_save(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Json(wi): Json<U2DraftSaveWi>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = u4_require_session(session)?;
    u2_draft_save(&pool, &sess, wi).await
}

#[allow(non_snake_case)]
pub async fn draft_u2_save_mockputtopost(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Json(wi): Json<U2DraftSaveWi>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = u4_require_session(session)?;
    u2_draft_save(&pool, &sess, wi).await
}
/// `pp_c_draft.xstatus` 当前只有写方、无读方；值集暂为 {started}。
///
/// 三项证据（O24-3 批次 5 台账）：
/// - 无 CHECK 约束：`pg_constraint` 中 `pp_c_draft.xstatus` 无任何检查约束；
/// - 无 DEFAULT：`information_schema.columns` 该列 `column_default` 为空；
/// - 无读方：全仓（含前端 desktop/mobile/packages/apis）无读取 `xstatus` 做状态判断的代码。
///
/// 契约项：将来若引入状态词表，必须迁移已存在的 `started` 行，不许新旧混用。
const DRAFT_STARTED_STATUS: &str = "started";
#[derive(Debug, Default, Deserialize)]
#[allow(non_snake_case)]
pub struct U2DraftSaveWi {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub process: Option<String>,
    #[serde(default)]
    pub processName: Option<String>,
    #[serde(default)]
    pub identity: Option<String>,
    #[serde(default)]
    pub activity: Option<String>,
    #[serde(default)]
    pub activityName: Option<String>,
    #[serde(default)]
    pub activityType: Option<String>,
    #[serde(default)]
    pub data: Option<Value>,
}
