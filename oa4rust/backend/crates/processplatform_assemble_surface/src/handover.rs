// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::*;

#[allow(non_snake_case)]
pub(crate) async fn handover_list_paging_page_size_size_core(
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
            r#"SELECT xid, xtitle, xperson, xidentity, "xcreateTime", "xupdateTime" FROM PP_C_HANDOVER WHERE xperson = $3 ORDER BY "xcreateTime" DESC LIMIT $1::bigint OFFSET $2::bigint"#,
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
            ]))
        })
        .collect();

    let total: i64 = client
        .query_one(
            "SELECT COUNT(*) FROM PP_C_HANDOVER WHERE xperson = $1",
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
pub async fn handover_list_paging_page_size_size(
    pool: Extension<Pool>,
    axum::extract::Path((page, size)): axum::extract::Path<(i64, i64)>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    handover_list_paging_page_size_size_core(pool, session, page, size).await
}

#[allow(non_snake_case)]
pub async fn handover_list_paging_page_size_size_p3(
    pool: Extension<Pool>,
    axum::extract::Path((page, size, _s2)): axum::extract::Path<(i64, i64, String)>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    handover_list_paging_page_size_size_core(pool, session, page, size).await
}

#[allow(non_snake_case)]
pub async fn handover_id(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xtitle, xperson, xidentity, \"xcreateTime\", \"xupdateTime\" FROM PP_C_HANDOVER WHERE xid = $1",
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
        None => Ok(Json(ActionResult::error("handover not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn handover_id_cancel(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u4_require_ppc_person(&pool.0, session, "PP_C_HANDOVER", &id).await?;
    let client = shared::db::acquire(&pool).await?;
    let result = client
        .execute(
            "UPDATE PP_C_HANDOVER SET \"xupdateTime\" = NOW() WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("handover not found")));
    }

    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_HANDOVER WHERE xid = $1",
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
        None => Ok(Json(ActionResult::error("handover not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn handover_id_process(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u4_require_ppc_person(&pool.0, session, "PP_C_HANDOVER", &id).await?;
    let client = shared::db::acquire(&pool).await?;
    let result = client
        .execute(
            "UPDATE PP_C_HANDOVER SET \"xupdateTime\" = NOW() WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("handover not found")));
    }

    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_HANDOVER WHERE xid = $1",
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
        None => Ok(Json(ActionResult::error("handover not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn handover_u2_create(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(wi): Json<U2HandoverCreateWi>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_require_admin(&pool, &session).await?;
    // ExceptionFieldEmpty：type/scheme/person/targetIdentity 必填
    let missing: Vec<&str> = [
        ("type", wi.r#type.as_deref()),
        ("scheme", wi.scheme.as_deref()),
        ("person", wi.person.as_deref()),
        ("targetIdentity", wi.targetIdentity.as_deref()),
    ]
    .into_iter()
    .filter_map(|(k, v)| {
        let blank = v.map(|s| s.trim().is_empty()).unwrap_or(true);
        blank.then_some(k)
    })
    .collect();
    if !missing.is_empty() {
        return Ok(Json(ActionResult::error(format!(
            "{} is required",
            missing.join(", ")
        ))));
    }
    let id = uuid::Uuid::new_v4().to_string();
    let target_identity = wi.targetIdentity.clone().unwrap_or_default();
    // 本库无组织解析服务：targetPerson 以 targetIdentity 原样落库（既有由 organization 解析）
    let client = shared::db::acquire(&pool).await?;
    client
        .execute(
            "INSERT INTO \"pp_c_handover\" (id, xid, xtitle, xperson, \"xtargetIdentity\", \
             \"xtargetPerson\", xtype, xscheme, xstatus, creator_person, \
             \"xcreateTime\", \"xupdateTime\") \
             VALUES ($1, $1, $2, $3, $4, $4, $5, $6, 'wait', $7, NOW(), NOW())",
            &[
                &id,
                &wi.title,
                &wi.person,
                &Some(target_identity),
                &wi.r#type,
                &wi.scheme,
                &session.person_unique,
            ],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("id".to_string(), Value::String(id))]),
    ))))
}
#[derive(Debug, Default, Deserialize)]
#[allow(non_snake_case)]
pub struct U2HandoverCreateWi {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub person: Option<String>,
    #[serde(default)]
    pub targetIdentity: Option<String>,
    #[serde(default)]
    pub r#type: Option<String>,
    #[serde(default)]
    pub scheme: Option<String>,
}
