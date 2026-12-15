// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::*;
use crate::dto::read::ReadListRow;

#[allow(non_snake_case)]
pub async fn read_count_filter(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let count: i64 = client
        .query_one("SELECT COUNT(*) FROM PP_C_READ WHERE 1=1", &[])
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
pub(crate) async fn read_count_credential_core(
    pool: Extension<Pool>,
    credential: String,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let count: i64 = client
        .query_one(
            "SELECT COUNT(*) FROM PP_C_READ WHERE xperson = $1",
            &[&credential],
        )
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
pub async fn read_count_credential(
    pool: Extension<Pool>,
    axum::extract::Path(credential): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    read_count_credential_core(pool, credential).await
}

#[allow(non_snake_case)]
pub async fn read_count_credential_p2(
    pool: Extension<Pool>,
    axum::extract::Path((_s0, credential)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    read_count_credential_core(pool, credential).await
}

pub async fn read_filter_attribute(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let data = Value::Object(serde_json::Map::from_iter([
        (
            "applicationList".to_string(),
            filter_attr_options(&client, "PP_C_READ", "xapplication", "xapplicationName").await?,
        ),
        (
            "processList".to_string(),
            filter_attr_options(&client, "PP_C_READ", "xprocess", "xprocessName").await?,
        ),
        (
            "personList".to_string(),
            filter_attr_options(&client, "PP_C_READ", "xperson", "xperson").await?,
        ),
    ]));
    Ok(Json(ActionResult::success(data)))
}

#[allow(non_snake_case)]
pub async fn read_filter_attribute_filter(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xjob, xwork, \"xworkCompleted\", xread, xtitle, xapplication, \"xapplicationName\", \"xapplicationAlias\", xprocess, \"xprocessName\", xserial, xperson, xidentity, xunit, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READ WHERE xid = $1",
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
        None => Ok(Json(ActionResult::error("read not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn read_list_count_application(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t102：计数与 /read/list/my 同源同谓词（x_read.person + 软删排除，read_my_total 同式），
    // 不再数 PP_C_READ 快照表；admin 不特赦。
    let sess = u4_require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let count: i64 = client
        .query_one(
            "SELECT COUNT(*) FROM x_read WHERE person = $1 AND deleted_at IS NULL",
            &[&sess.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .get(0);

    Ok(Json(ActionResult::legacy_success(
        Value::Array(vec![]),
        count,
        0,
    )))
}

#[allow(non_snake_case)]
pub(crate) async fn read_list_count_application_applicationFlag_process_core(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    applicationFlag: String,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t102：core 里的 touch 写操作自带会话+归属门，不靠调用方兜底。
    u4_require_ppc_person(&pool.0, session, "PP_C_READ", &applicationFlag).await?;
    let client = shared::db::acquire(&pool).await?;
    let result = client
        .execute(
            "UPDATE PP_C_READ SET \"xupdateTime\" = NOW() WHERE xid = $1",
            &[&applicationFlag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("read not found")));
    }

    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READ WHERE xid = $1",
            &[&applicationFlag],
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
        None => Ok(Json(ActionResult::error("read not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn read_list_count_application_applicationFlag_process(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(applicationFlag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    read_list_count_application_applicationFlag_process_core(pool, session, applicationFlag).await
}

#[allow(non_snake_case)]
pub async fn read_list_count_application_applicationFlag_process_p2(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((_s0, applicationFlag)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    read_list_count_application_applicationFlag_process_core(pool, session, applicationFlag).await
}

#[allow(non_snake_case)]
pub async fn read_list_date_date_manage(
    pool: Extension<Pool>,
    axum::extract::Path(date): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xjob, xwork, \"xworkCompleted\", xread, xtitle, xapplication, \"xapplicationName\", \"xapplicationAlias\", xprocess, \"xprocessName\", xserial, xperson, xidentity, xunit, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READ WHERE xid = $1",
            &[&date],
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
        None => Ok(Json(ActionResult::error("read not found"))),
    }
}

#[allow(non_snake_case)]
pub(crate) async fn read_list_filter_page_size_size_manage_core(
    pool: Extension<Pool>,
    page: i64,
    size: i64,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let (size, offset) = shared::response::page_window(page, size)?;
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, xjob, xwork, \"xworkCompleted\", xread, xtitle, xapplication, \"xapplicationName\", \"xapplicationAlias\", xprocess, \"xprocessName\", xserial, xperson, xidentity, xunit, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READ WHERE 1=1 ORDER BY \"xcreateTime\" DESC LIMIT $1::bigint OFFSET $2::bigint",
            &[&size, &offset],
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
pub async fn read_list_filter_page_size_size_manage(
    pool: Extension<Pool>,
    axum::extract::Path((page, _size)): axum::extract::Path<(i64, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    read_list_filter_page_size_size_manage_core(pool, page, _size).await
}

#[allow(non_snake_case)]
pub async fn read_list_filter_page_size_size_manage_p3(
    pool: Extension<Pool>,
    axum::extract::Path((page, _size, _s2)): axum::extract::Path<(i64, i64, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    read_list_filter_page_size_size_manage_core(pool, page, _size).await
}

#[allow(non_snake_case)]
pub async fn read_list_job_job(
    pool: Extension<Pool>,
    axum::extract::Path(job): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, xjob, xwork, \"xworkCompleted\", xread, xtitle, xapplication, \"xapplicationName\", \"xapplicationAlias\", xprocess, \"xprocessName\", xserial, xperson, xidentity, xunit, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READ WHERE xjob = $1 ORDER BY \"xcreateTime\" DESC",
            &[&job],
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
pub(crate) async fn read_list_my_filter_page_size_size_core(
    pool: Extension<Pool>,
    page: i64,
    size: i64,
    person: String,
) -> Result<Json<ActionResult<Vec<ReadListRow>>>, AppError> {
    let (size, offset) = shared::response::page_window(page, size)?;
    let client = shared::db::acquire(&pool).await?;
    let total = read_my_total(&client, &person).await?;
    let rows = client
        .query(
            "SELECT r.id AS \"xid\", ''::text AS \"xjob\", r.work_id AS \"xwork\", CASE WHEN r.scope = 'workcompleted' THEN r.work_id ELSE ''::text END AS \"xworkCompleted\", ''::text AS \"xread\", COALESCE(w.title, '') AS \"xtitle\", COALESCE(w.application, '') AS \"xapplication\", COALESCE(w.application, '') AS \"xapplicationName\", ''::text AS \"xapplicationAlias\", COALESCE(w.process, '') AS \"xprocess\", COALESCE((SELECT pd.name FROM x_process_definition pd WHERE pd.id = w.process OR pd.name = w.process LIMIT 1), w.process, '') AS \"xprocessName\", ''::text AS \"xserial\", r.person AS \"xperson\", ''::text AS \"xidentity\", ''::text AS \"xunit\", COALESCE(to_char(r.read_time, 'YYYY-MM-DD HH24:MI:SS'), '') AS \"xcreateTime\", COALESCE(to_char(r.read_time, 'YYYY-MM-DD HH24:MI:SS'), '') AS \"xupdateTime\" FROM x_read r LEFT JOIN x_work w ON w.id = r.work_id WHERE r.person = $3 AND r.deleted_at IS NULL ORDER BY r.read_time DESC NULLS LAST, r.id LIMIT $1::bigint OFFSET $2::bigint",
            &[&size, &offset, &person],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<ReadListRow> = rows.iter().map(ReadListRow::from_row).collect();

    Ok(Json(ActionResult::legacy_success(data, total, 0)))
}

#[allow(non_snake_case)]
pub async fn read_list_my_filter_page_size_size(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((page, size)): axum::extract::Path<(i64, i64)>,
) -> Result<Json<ActionResult<Vec<ReadListRow>>>, AppError> {
    let sess = u4_require_session(session)?;
    read_list_my_filter_page_size_size_core(pool, page, size, sess.person_unique).await
}

#[allow(non_snake_case)]
pub async fn read_list_my_filter_page_size_size_p3(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((page, size, _s2)): axum::extract::Path<(i64, i64, String)>,
) -> Result<Json<ActionResult<Vec<ReadListRow>>>, AppError> {
    let sess = u4_require_session(session)?;
    read_list_my_filter_page_size_size_core(pool, page, size, sess.person_unique).await
}

#[allow(non_snake_case)]
pub(crate) async fn read_list_my_paging_page_size_size_core(
    pool: Extension<Pool>,
    page: i64,
    size: i64,
    person: String,
) -> Result<Json<ActionResult<Vec<ReadListRow>>>, AppError> {
    let (size, offset) = shared::response::page_window(page, size)?;
    let client = shared::db::acquire(&pool).await?;
    let total = read_my_total(&client, &person).await?;
    let rows = client
        .query(
            "SELECT r.id AS \"xid\", ''::text AS \"xjob\", r.work_id AS \"xwork\", CASE WHEN r.scope = 'workcompleted' THEN r.work_id ELSE ''::text END AS \"xworkCompleted\", ''::text AS \"xread\", COALESCE(w.title, '') AS \"xtitle\", COALESCE(w.application, '') AS \"xapplication\", COALESCE(w.application, '') AS \"xapplicationName\", ''::text AS \"xapplicationAlias\", COALESCE(w.process, '') AS \"xprocess\", COALESCE((SELECT pd.name FROM x_process_definition pd WHERE pd.id = w.process OR pd.name = w.process LIMIT 1), w.process, '') AS \"xprocessName\", ''::text AS \"xserial\", r.person AS \"xperson\", ''::text AS \"xidentity\", ''::text AS \"xunit\", COALESCE(to_char(r.read_time, 'YYYY-MM-DD HH24:MI:SS'), '') AS \"xcreateTime\", COALESCE(to_char(r.read_time, 'YYYY-MM-DD HH24:MI:SS'), '') AS \"xupdateTime\" FROM x_read r LEFT JOIN x_work w ON w.id = r.work_id WHERE r.person = $3 AND r.deleted_at IS NULL ORDER BY r.read_time DESC NULLS LAST, r.id LIMIT $1::bigint OFFSET $2::bigint",
            &[&size, &offset, &person],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<ReadListRow> = rows.iter().map(ReadListRow::from_row).collect();

    Ok(Json(ActionResult::legacy_success(data, total, 0)))
}

#[allow(non_snake_case)]
pub async fn read_list_my_paging_page_size_size(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((page, size)): axum::extract::Path<(i64, i64)>,
) -> Result<Json<ActionResult<Vec<ReadListRow>>>, AppError> {
    let sess = u4_require_session(session)?;
    read_list_my_paging_page_size_size_core(pool, page, size, sess.person_unique).await
}

#[allow(non_snake_case)]
pub async fn read_list_my_paging_page_size_size_p3(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((page, size, _s2)): axum::extract::Path<(i64, i64, String)>,
) -> Result<Json<ActionResult<Vec<ReadListRow>>>, AppError> {
    let sess = u4_require_session(session)?;
    read_list_my_paging_page_size_size_core(pool, page, size, sess.person_unique).await
}

/// 待阅列表总数：与列表同一谓词（登录人 + 未删除），独立 COUNT(*) 而非本页 data.len()。
pub(crate) async fn read_my_total<C: deadpool_postgres::GenericClient>(
    client: &C,
    person: &str,
) -> Result<i64, AppError> {
    let row = client
        .query_one(
            "SELECT COUNT(*)::bigint FROM x_read r WHERE r.person = $1 AND r.deleted_at IS NULL",
            &[&person],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(row.get(0))
}

#[allow(non_snake_case)]
pub async fn read_list_person_person_manage(
    pool: Extension<Pool>,
    axum::extract::Path(person): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xjob, xwork, \"xworkCompleted\", xread, xtitle, xapplication, \"xapplicationName\", \"xapplicationAlias\", xprocess, \"xprocessName\", xserial, xperson, xidentity, xunit, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READ WHERE xid = $1",
            &[&person],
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
        None => Ok(Json(ActionResult::error("read not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn read_list_work_work(
    pool: Extension<Pool>,
    axum::extract::Path(work): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, xjob, xwork, \"xworkCompleted\", xread, xtitle, xapplication, \"xapplicationName\", \"xapplicationAlias\", xprocess, \"xprocessName\", xserial, xperson, xidentity, xunit, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READ WHERE xwork = $1 ORDER BY \"xcreateTime\" DESC",
            &[&work],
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
pub async fn read_list_workorworkcompleted_workOrWorkCompleted(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(workOrWorkCompleted): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t136：无会话在任何 db 调用之前 401（离线可证）；非归属 403（不做存在性泄露）。
    let session = u4_require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    u4_work_read_access(&pool.0, &client, &session, &workOrWorkCompleted).await?;
    let rows = client
        .query(
            "SELECT xid, xjob, xwork, \"xworkCompleted\", xread, xtitle, xapplication, \"xapplicationName\", \"xapplicationAlias\", xprocess, \"xprocessName\", xserial, xperson, xidentity, xunit, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READ WHERE xwork = $1 ORDER BY \"xcreateTime\" DESC",
            &[&workOrWorkCompleted],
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
pub async fn read_list_id_next_count(
    pool: Extension<Pool>,
    axum::extract::Path((id, _count)): axum::extract::Path<(String, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, xjob, xwork, \"xworkCompleted\", xread, xtitle, xapplication, \"xapplicationName\", \"xapplicationAlias\", xprocess, \"xprocessName\", xserial, xperson, xidentity, xunit, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READ WHERE xid = $1 ORDER BY \"xcreateTime\" DESC",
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
pub async fn read_list_id_next_count_application_applicationFlag(
    pool: Extension<Pool>,
    axum::extract::Path((id, _count, applicationFlag)): axum::extract::Path<(String, i64, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, xjob, xwork, \"xworkCompleted\", xread, xtitle, xapplication, \"xapplicationName\", \"xapplicationAlias\", xprocess, \"xprocessName\", xserial, xperson, xidentity, xunit, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READ WHERE xid = $1 AND xapplication = $2 ORDER BY \"xcreateTime\" DESC",
            &[&id, &applicationFlag],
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
pub async fn read_list_id_next_count_filter(
    pool: Extension<Pool>,
    axum::extract::Path((id, _count)): axum::extract::Path<(String, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, xjob, xwork, \"xworkCompleted\", xread, xtitle, xapplication, \"xapplicationName\", \"xapplicationAlias\", xprocess, \"xprocessName\", xserial, xperson, xidentity, xunit, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READ WHERE xid = $1 ORDER BY \"xcreateTime\" DESC",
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
pub async fn read_list_id_next_count_process_processFlag(
    pool: Extension<Pool>,
    axum::extract::Path((id, _count, processFlag)): axum::extract::Path<(String, i64, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, xjob, xwork, \"xworkCompleted\", xread, xtitle, xapplication, \"xapplicationName\", \"xapplicationAlias\", xprocess, \"xprocessName\", xserial, xperson, xidentity, xunit, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READ WHERE xid = $1 AND xprocess = $2 ORDER BY \"xcreateTime\" DESC",
            &[&id, &processFlag],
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
pub async fn read_list_id_prev_count(
    pool: Extension<Pool>,
    axum::extract::Path((id, _count)): axum::extract::Path<(String, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, xjob, xwork, \"xworkCompleted\", xread, xtitle, xapplication, \"xapplicationName\", \"xapplicationAlias\", xprocess, \"xprocessName\", xserial, xperson, xidentity, xunit, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READ WHERE xid = $1 ORDER BY \"xcreateTime\" DESC",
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
pub async fn read_list_id_prev_count_application_applicationFlag(
    pool: Extension<Pool>,
    axum::extract::Path((id, _count, applicationFlag)): axum::extract::Path<(String, i64, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, xjob, xwork, \"xworkCompleted\", xread, xtitle, xapplication, \"xapplicationName\", \"xapplicationAlias\", xprocess, \"xprocessName\", xserial, xperson, xidentity, xunit, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READ WHERE xid = $1 AND xapplication = $2 ORDER BY \"xcreateTime\" DESC",
            &[&id, &applicationFlag],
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
pub async fn read_list_id_prev_count_filter(
    pool: Extension<Pool>,
    axum::extract::Path((id, _count)): axum::extract::Path<(String, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, xjob, xwork, \"xworkCompleted\", xread, xtitle, xapplication, \"xapplicationName\", \"xapplicationAlias\", xprocess, \"xprocessName\", xserial, xperson, xidentity, xunit, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READ WHERE xid = $1 ORDER BY \"xcreateTime\" DESC",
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
pub async fn read_list_id_prev_count_process_processFlag(
    pool: Extension<Pool>,
    axum::extract::Path((id, _count, processFlag)): axum::extract::Path<(String, i64, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, xjob, xwork, \"xworkCompleted\", xread, xtitle, xapplication, \"xapplicationName\", \"xapplicationAlias\", xprocess, \"xprocessName\", xserial, xperson, xidentity, xunit, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READ WHERE xid = $1 AND xprocess = $2 ORDER BY \"xcreateTime\" DESC",
            &[&id, &processFlag],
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
pub async fn read_v2_count(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let count: i64 = client
        .query_one("SELECT COUNT(*) FROM PP_C_READ WHERE 1=1", &[])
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
pub async fn read_v2_list(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, xjob, xwork, \"xworkCompleted\", xread, xtitle, xapplication, \"xapplicationName\", \"xapplicationAlias\", xprocess, \"xprocessName\", xserial, xperson, xidentity, xunit, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READ WHERE 1=1 ORDER BY \"xcreateTime\" DESC",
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

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

#[allow(non_snake_case)]
pub(crate) async fn read_v2_list_create_paging_page_size_size_core(
    pool: Extension<Pool>,
    page: i64,
    size: i64,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let (size, offset) = shared::response::page_window(page, size)?;
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, xjob, xwork, \"xworkCompleted\", xread, xtitle, xapplication, \"xapplicationName\", \"xapplicationAlias\", xprocess, \"xprocessName\", xserial, xperson, xidentity, xunit, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READ WHERE 1=1 ORDER BY \"xcreateTime\" DESC LIMIT $1::bigint OFFSET $2::bigint",
            &[&size, &offset],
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
pub async fn read_v2_list_create_paging_page_size_size(
    pool: Extension<Pool>,
    axum::extract::Path((page, size)): axum::extract::Path<(i64, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    read_v2_list_create_paging_page_size_size_core(pool, page, size).await
}

#[allow(non_snake_case)]
pub async fn read_v2_list_create_paging_page_size_size_p3(
    pool: Extension<Pool>,
    axum::extract::Path((page, size, _s2)): axum::extract::Path<(i64, i64, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    read_v2_list_create_paging_page_size_size_core(pool, page, size).await
}

#[allow(non_snake_case)]
pub async fn read_v2_list_create_id_next_count(
    pool: Extension<Pool>,
    axum::extract::Path((id, _count)): axum::extract::Path<(String, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, xjob, xwork, \"xworkCompleted\", xread, xtitle, xapplication, \"xapplicationName\", \"xapplicationAlias\", xprocess, \"xprocessName\", xserial, xperson, xidentity, xunit, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READ WHERE xid = $1 ORDER BY \"xcreateTime\" DESC",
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
pub async fn read_v2_list_create_id_prev_count(
    pool: Extension<Pool>,
    axum::extract::Path((id, _count)): axum::extract::Path<(String, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, xjob, xwork, \"xworkCompleted\", xread, xtitle, xapplication, \"xapplicationName\", \"xapplicationAlias\", xprocess, \"xprocessName\", xserial, xperson, xidentity, xunit, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READ WHERE xid = $1 ORDER BY \"xcreateTime\" DESC",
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
pub(crate) async fn read_v2_list_paging_page_size_size_core(
    pool: Extension<Pool>,
    page: i64,
    size: i64,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let (size, offset) = shared::response::page_window(page, size)?;
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, xjob, xwork, \"xworkCompleted\", xread, xtitle, xapplication, \"xapplicationName\", \"xapplicationAlias\", xprocess, \"xprocessName\", xserial, xperson, xidentity, xunit, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READ WHERE 1=1 ORDER BY \"xcreateTime\" DESC LIMIT $1::bigint OFFSET $2::bigint",
            &[&size, &offset],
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
pub async fn read_v2_list_paging_page_size_size(
    pool: Extension<Pool>,
    axum::extract::Path((page, size)): axum::extract::Path<(i64, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    read_v2_list_paging_page_size_size_core(pool, page, size).await
}

#[allow(non_snake_case)]
pub async fn read_v2_list_paging_page_size_size_p3(
    pool: Extension<Pool>,
    axum::extract::Path((page, size, _s2)): axum::extract::Path<(i64, i64, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    read_v2_list_paging_page_size_size_core(pool, page, size).await
}

#[allow(non_snake_case)]
pub async fn read_v2_list_id_next_count(
    pool: Extension<Pool>,
    axum::extract::Path((id, _count)): axum::extract::Path<(String, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, xjob, xwork, \"xworkCompleted\", xread, xtitle, xapplication, \"xapplicationName\", \"xapplicationAlias\", xprocess, \"xprocessName\", xserial, xperson, xidentity, xunit, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READ WHERE xid = $1 ORDER BY \"xcreateTime\" DESC",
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
pub async fn read_v2_list_id_prev_count(
    pool: Extension<Pool>,
    axum::extract::Path((id, _count)): axum::extract::Path<(String, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, xjob, xwork, \"xworkCompleted\", xread, xtitle, xapplication, \"xapplicationName\", \"xapplicationAlias\", xprocess, \"xprocessName\", xserial, xperson, xidentity, xunit, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READ WHERE xid = $1 ORDER BY \"xcreateTime\" DESC",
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
pub async fn read_work_workId(
    pool: Extension<Pool>,
    axum::extract::Path(workId): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xjob, xwork, \"xworkCompleted\", xread, xtitle, xapplication, \"xapplicationName\", \"xapplicationAlias\", xprocess, \"xprocessName\", xserial, xperson, xidentity, xunit, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READ WHERE xid = $1",
            &[&workId],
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
        None => Ok(Json(ActionResult::error("read not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn read_workcompleted_workCompletedId(
    pool: Extension<Pool>,
    axum::extract::Path(workCompletedId): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xjob, xwork, \"xworkCompleted\", xread, xtitle, xapplication, \"xapplicationName\", \"xapplicationAlias\", xprocess, \"xprocessName\", xserial, xperson, xidentity, xunit, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READ WHERE xid = $1",
            &[&workCompletedId],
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
        None => Ok(Json(ActionResult::error("read not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn read_id(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<ReadListRow>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xjob, xwork, \"xworkCompleted\", xread, xtitle, xapplication, \"xapplicationName\", \"xapplicationAlias\", xprocess, \"xprocessName\", xserial, xperson, xidentity, xunit, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READ WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = ReadListRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("read not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn read_id_manage(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xjob, xwork, \"xworkCompleted\", xread, xtitle, xapplication, \"xapplicationName\", \"xapplicationAlias\", xprocess, \"xprocessName\", xserial, xperson, xidentity, xunit, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READ WHERE xid = $1",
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
        None => Ok(Json(ActionResult::error("read not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn read_id_manage_mockdeletetoget(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u4_require_ppc_person(&pool.0, session, "PP_C_READ", &id).await?;
    let client = shared::db::acquire(&pool).await?;
    let result = client
        .execute("DELETE FROM PP_C_READ WHERE xid = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("read not found")));
    }

    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READ WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let result = client
        .execute("DELETE FROM PP_C_READ WHERE xid = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("read not found")));
    }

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
        None => Ok(Json(ActionResult::error("read not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn read_id_mockputtopost(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u4_require_ppc_person(&pool.0, session, "PP_C_READ", &id).await?;
    let client = shared::db::acquire(&pool).await?;
    let result = client
        .execute(
            "UPDATE PP_C_READ SET \"xupdateTime\" = NOW() WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("read not found")));
    }

    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READ WHERE xid = $1",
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
        None => Ok(Json(ActionResult::error("read not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn read_id_opinion_manage(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xjob, xwork, \"xworkCompleted\", xread, xtitle, xapplication, \"xapplicationName\", \"xapplicationAlias\", xprocess, \"xprocessName\", xserial, xperson, xidentity, xunit, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READ WHERE xid = $1",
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
        None => Ok(Json(ActionResult::error("read not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn read_id_opinion_manage_mockputtopost(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 第五十八批：待阅意见改写按 xperson 校归属（无会话 401）。
    u4_require_ppc_person(&pool.0, session, "PP_C_READ", &id).await?;
    let client = shared::db::acquire(&pool).await?;
    let result = client
        .execute(
            "UPDATE PP_C_READ SET \"xupdateTime\" = NOW() WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("read not found")));
    }

    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READ WHERE xid = $1",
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
        None => Ok(Json(ActionResult::error("read not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn read_id_processing(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xjob, xwork, \"xworkCompleted\", xread, xtitle, xapplication, \"xapplicationName\", \"xapplicationAlias\", xprocess, \"xprocessName\", xserial, xperson, xidentity, xunit, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READ WHERE xid = $1",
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
        None => Ok(Json(ActionResult::error("read not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn read_id_processing_manage(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xjob, xwork, \"xworkCompleted\", xread, xtitle, xapplication, \"xapplicationName\", \"xapplicationAlias\", xprocess, \"xprocessName\", xserial, xperson, xidentity, xunit, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READ WHERE xid = $1",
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
        None => Ok(Json(ActionResult::error("read not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn read_id_processing_manage_mockputtopost(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 第五十八批：待阅办理按 xperson 校归属（无会话 401）。
    u4_require_ppc_person(&pool.0, session, "PP_C_READ", &id).await?;
    let client = shared::db::acquire(&pool).await?;
    let result = client
        .execute(
            "UPDATE PP_C_READ SET \"xupdateTime\" = NOW() WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("read not found")));
    }

    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READ WHERE xid = $1",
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
        None => Ok(Json(ActionResult::error("read not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn read_id_reference(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xjob, xwork, \"xworkCompleted\", xread, xtitle, xapplication, \"xapplicationName\", \"xapplicationAlias\", xprocess, \"xprocessName\", xserial, xperson, xidentity, xunit, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READ WHERE xid = $1",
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
        None => Ok(Json(ActionResult::error("read not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn read_id_reset_manage(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xjob, xwork, \"xworkCompleted\", xread, xtitle, xapplication, \"xapplicationName\", \"xapplicationAlias\", xprocess, \"xprocessName\", xserial, xperson, xidentity, xunit, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READ WHERE xid = $1",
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
        None => Ok(Json(ActionResult::error("read not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn read_id_reset_manage_mockputtopost(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 第五十八批：待阅重置按 xperson 校归属（无会话 401）。
    u4_require_ppc_person(&pool.0, session, "PP_C_READ", &id).await?;
    let client = shared::db::acquire(&pool).await?;
    let result = client
        .execute(
            "UPDATE PP_C_READ SET \"xupdateTime\" = NOW() WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("read not found")));
    }

    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READ WHERE xid = $1",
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
        None => Ok(Json(ActionResult::error("read not found"))),
    }
}

/// 读附件（归属门禁 + blob）。crate 内 preview/转换共用。
pub(crate) async fn read_attachment_blob(
    pool: &Pool,
    person: &str,
    id: &str,
) -> Result<(String, Vec<u8>), AppError> {
    let client = shared::db::acquire(pool).await?;
    let row = client
        .query_opt(
            "SELECT xname, xstorage FROM pp_c_attachment WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let (name, key) = match row {
        Some(row) => (
            row.get::<_, Option<String>>("xname").unwrap_or_default(),
            row.get::<_, Option<String>>("xstorage").unwrap_or_default(),
        ),
        None => return Err(AppError::NotFound),
    };
    u2_gate_att_or_business_error(pool, id, person).await?;
    if key.is_empty() {
        // db-row 模式（内容不在 BlobStorage），无法渲染
        return Err(u2_capability_unavailable("attachment blob conversion"));
    }
    let storage = shared::storage::storage_with_pool(pool.clone());
    let bytes = storage
        .get(&key)
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok((name, bytes))
}
