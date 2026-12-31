// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::*;
use crate::dto::count_row::CountRow;
use crate::dto::idtime::IdTimeRow;
use crate::dto::read::ReadListRow;

#[allow(non_snake_case)]
pub(crate) async fn readcompleted_count_credential_core(
    pool: Extension<Pool>,
    credential: String,
) -> Result<Json<ActionResult<CountRow>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_one(
            "SELECT COUNT(*) FROM PP_C_READCOMPLETED WHERE xperson = $1",
            &[&credential],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(CountRow::from_row(&row))))
}

#[allow(non_snake_case)]
pub async fn readcompleted_count_credential(
    pool: Extension<Pool>,
    axum::extract::Path(credential): axum::extract::Path<String>,
) -> Result<Json<ActionResult<CountRow>>, AppError> {
    readcompleted_count_credential_core(pool, credential).await
}

#[allow(non_snake_case)]
pub async fn readcompleted_count_credential_p2(
    pool: Extension<Pool>,
    axum::extract::Path((_s0, credential)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<CountRow>>, AppError> {
    readcompleted_count_credential_core(pool, credential).await
}

#[allow(non_snake_case)]
pub async fn readcompleted_filter_attribute(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let data = Value::Object(serde_json::Map::from_iter([
        (
            "applicationList".to_string(),
            filter_attr_options(
                &client,
                "PP_C_READCOMPLETED",
                "xapplication",
                "xapplicationName",
            )
            .await?,
        ),
        (
            "processList".to_string(),
            filter_attr_options(&client, "PP_C_READCOMPLETED", "xprocess", "xprocessName").await?,
        ),
        (
            "personList".to_string(),
            filter_attr_options(&client, "PP_C_READCOMPLETED", "xperson", "xperson").await?,
        ),
    ]));
    Ok(Json(ActionResult::success(data)))
}

#[allow(non_snake_case)]
pub async fn readcompleted_filter_attribute_filter(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READCOMPLETED WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("readcompleted not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn readcompleted_list_count_application(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = u4_require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let count = readcompleted_my_total(&client, &sess.person_unique).await?;

    Ok(Json(ActionResult::legacy_success(
        Value::Array(vec![]),
        count,
        0,
    )))
}

#[allow(non_snake_case)]
pub(crate) async fn readcompleted_list_count_application_applicationFlag_process_core(
    pool: Extension<Pool>,
    applicationFlag: String,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let result = client
        .execute(
            "UPDATE PP_C_READCOMPLETED SET \"xupdateTime\" = NOW() WHERE xid = $1",
            &[&applicationFlag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("readcompleted not found")));
    }

    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READCOMPLETED WHERE xid = $1",
            &[&applicationFlag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("readcompleted not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn readcompleted_list_count_application_applicationFlag_process(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(applicationFlag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    u4_require_ppc_person(&pool.0, session, "PP_C_READCOMPLETED", &applicationFlag).await?;
    readcompleted_list_count_application_applicationFlag_process_core(pool, applicationFlag).await
}

#[allow(non_snake_case)]
pub async fn readcompleted_list_count_application_applicationFlag_process_p2(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((_s0, applicationFlag)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    u4_require_ppc_person(&pool.0, session, "PP_C_READCOMPLETED", &applicationFlag).await?;
    readcompleted_list_count_application_applicationFlag_process_core(pool, applicationFlag).await
}

#[allow(non_snake_case)]
pub async fn readcompleted_list_date_date_manage(
    pool: Extension<Pool>,
    axum::extract::Path(date): axum::extract::Path<String>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READCOMPLETED WHERE xid = $1",
            &[&date],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("readcompleted not found"))),
    }
}

#[allow(non_snake_case)]
pub(crate) async fn readcompleted_list_filter_page_size_size_manage_core(
    pool: Extension<Pool>,
    page: i64,
    size: i64,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    let (size, offset) = shared::response::page_window(page, size)?;
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READCOMPLETED WHERE 1=1 ORDER BY \"xcreateTime\" DESC LIMIT $1::bigint OFFSET $2::bigint",
            &[&size, &offset],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<IdTimeRow> = rows.iter().map(IdTimeRow::from_row).collect();

    {
        let count = data.len() as i64;
        Ok(Json(ActionResult::legacy_success(data, count, 0)))
    }
}

#[allow(non_snake_case)]
pub async fn readcompleted_list_filter_page_size_size_manage(
    pool: Extension<Pool>,
    axum::extract::Path((page, _size)): axum::extract::Path<(i64, i64)>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    readcompleted_list_filter_page_size_size_manage_core(pool, page, _size).await
}

#[allow(non_snake_case)]
pub async fn readcompleted_list_filter_page_size_size_manage_p3(
    pool: Extension<Pool>,
    axum::extract::Path((page, _size, _s2)): axum::extract::Path<(i64, i64, String)>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    readcompleted_list_filter_page_size_size_manage_core(pool, page, _size).await
}

#[allow(non_snake_case)]
pub async fn readcompleted_list_job_job(
    pool: Extension<Pool>,
    axum::extract::Path(job): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READCOMPLETED WHERE xjob = $1 ORDER BY \"xcreateTime\" DESC",
            &[&job],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<IdTimeRow> = rows.iter().map(IdTimeRow::from_row).collect();

    {
        let count = data.len() as i64;
        Ok(Json(ActionResult::legacy_success(data, count, 0)))
    }
}

#[allow(non_snake_case)]
pub(crate) async fn readcompleted_list_my_filter_page_size_size_core(
    pool: Extension<Pool>,
    page: i64,
    size: i64,
    person: String,
) -> Result<Json<ActionResult<Vec<ReadListRow>>>, AppError> {
    let (size, offset) = shared::response::page_window(page, size)?;
    let client = shared::db::acquire(&pool).await?;
    let total = readcompleted_my_total(&client, &person).await?;
    let rows = client
        .query(
            "SELECT rc.id AS \"xid\", ''::text AS \"xjob\", rc.work_id AS \"xwork\", rc.work_id AS \"xworkCompleted\", ''::text AS \"xread\", COALESCE(w.title, '') AS \"xtitle\", COALESCE(w.application, '') AS \"xapplication\", COALESCE(w.application, '') AS \"xapplicationName\", ''::text AS \"xapplicationAlias\", COALESCE(w.process, '') AS \"xprocess\", COALESCE((SELECT pd.name FROM x_process_definition pd WHERE pd.id = w.process OR pd.name = w.process LIMIT 1), w.process, '') AS \"xprocessName\", ''::text AS \"xserial\", rc.person AS \"xperson\", ''::text AS \"xidentity\", ''::text AS \"xunit\", COALESCE(to_char(rc.completed_time, 'YYYY-MM-DD HH24:MI:SS'), '') AS \"xcreateTime\", COALESCE(to_char(rc.completed_time, 'YYYY-MM-DD HH24:MI:SS'), '') AS \"xupdateTime\" FROM x_readcompleted rc LEFT JOIN x_work w ON w.id = rc.work_id WHERE rc.person = $3 AND rc.deleted_at IS NULL ORDER BY rc.completed_time DESC NULLS LAST, rc.id LIMIT $1::bigint OFFSET $2::bigint",
            &[&size, &offset, &person],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<ReadListRow> = rows.iter().map(ReadListRow::from_row).collect();

    Ok(Json(ActionResult::legacy_success(data, total, 0)))
}

#[allow(non_snake_case)]
pub async fn readcompleted_list_my_filter_page_size_size(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((page, size)): axum::extract::Path<(i64, i64)>,
) -> Result<Json<ActionResult<Vec<ReadListRow>>>, AppError> {
    let sess = u4_require_session(session)?;
    readcompleted_list_my_filter_page_size_size_core(pool, page, size, sess.person_unique).await
}

#[allow(non_snake_case)]
pub async fn readcompleted_list_my_filter_page_size_size_p3(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((page, size, _s2)): axum::extract::Path<(i64, i64, String)>,
) -> Result<Json<ActionResult<Vec<ReadListRow>>>, AppError> {
    let sess = u4_require_session(session)?;
    readcompleted_list_my_filter_page_size_size_core(pool, page, size, sess.person_unique).await
}

#[allow(non_snake_case)]
pub(crate) async fn readcompleted_list_my_paging_page_size_size_core(
    pool: Extension<Pool>,
    page: i64,
    size: i64,
    person: String,
) -> Result<Json<ActionResult<Vec<ReadListRow>>>, AppError> {
    let (size, offset) = shared::response::page_window(page, size)?;
    let client = shared::db::acquire(&pool).await?;
    let total = readcompleted_my_total(&client, &person).await?;
    let rows = client
        .query(
            "SELECT rc.id AS \"xid\", ''::text AS \"xjob\", rc.work_id AS \"xwork\", rc.work_id AS \"xworkCompleted\", ''::text AS \"xread\", COALESCE(w.title, '') AS \"xtitle\", COALESCE(w.application, '') AS \"xapplication\", COALESCE(w.application, '') AS \"xapplicationName\", ''::text AS \"xapplicationAlias\", COALESCE(w.process, '') AS \"xprocess\", COALESCE((SELECT pd.name FROM x_process_definition pd WHERE pd.id = w.process OR pd.name = w.process LIMIT 1), w.process, '') AS \"xprocessName\", ''::text AS \"xserial\", rc.person AS \"xperson\", ''::text AS \"xidentity\", ''::text AS \"xunit\", COALESCE(to_char(rc.completed_time, 'YYYY-MM-DD HH24:MI:SS'), '') AS \"xcreateTime\", COALESCE(to_char(rc.completed_time, 'YYYY-MM-DD HH24:MI:SS'), '') AS \"xupdateTime\" FROM x_readcompleted rc LEFT JOIN x_work w ON w.id = rc.work_id WHERE rc.person = $3 AND rc.deleted_at IS NULL ORDER BY rc.completed_time DESC NULLS LAST, rc.id LIMIT $1::bigint OFFSET $2::bigint",
            &[&size, &offset, &person],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<ReadListRow> = rows.iter().map(ReadListRow::from_row).collect();

    Ok(Json(ActionResult::legacy_success(data, total, 0)))
}

#[allow(non_snake_case)]
pub async fn readcompleted_list_my_paging_page_size_size(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((page, size)): axum::extract::Path<(i64, i64)>,
) -> Result<Json<ActionResult<Vec<ReadListRow>>>, AppError> {
    let sess = u4_require_session(session)?;
    readcompleted_list_my_paging_page_size_size_core(pool, page, size, sess.person_unique).await
}

#[allow(non_snake_case)]
pub async fn readcompleted_list_my_paging_page_size_size_p3(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((page, size, _s2)): axum::extract::Path<(i64, i64, String)>,
) -> Result<Json<ActionResult<Vec<ReadListRow>>>, AppError> {
    let sess = u4_require_session(session)?;
    readcompleted_list_my_paging_page_size_size_core(pool, page, size, sess.person_unique).await
}

/// 抄送已办总数：与列表同一谓词（登录人 + 未删除），独立 COUNT(*) 而非本页 data.len()。
pub(crate) async fn readcompleted_my_total<C: deadpool_postgres::GenericClient>(
    client: &C,
    person: &str,
) -> Result<i64, AppError> {
    let row = client
        .query_one(
            "SELECT COUNT(*)::bigint FROM x_readcompleted rc WHERE rc.person = $1 AND rc.deleted_at IS NULL",
            &[&person],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(row.get(0))
}

#[allow(non_snake_case)]
pub async fn readcompleted_list_work_work(
    pool: Extension<Pool>,
    axum::extract::Path(work): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READCOMPLETED WHERE xwork = $1 ORDER BY \"xcreateTime\" DESC",
            &[&work],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<IdTimeRow> = rows.iter().map(IdTimeRow::from_row).collect();

    {
        let count = data.len() as i64;
        Ok(Json(ActionResult::legacy_success(data, count, 0)))
    }
}

#[allow(non_snake_case)]
pub async fn readcompleted_list_workorworkcompleted_workOrWorkCompleted(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(workOrWorkCompleted): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    // t136：无会话在任何 db 调用之前 401（离线可证）；非归属 403（不做存在性泄露）。
    let session = u4_require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    u4_work_read_access(&pool.0, &client, &session, &workOrWorkCompleted).await?;
    let rows = client
        .query(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READCOMPLETED WHERE xwork = $1 ORDER BY \"xcreateTime\" DESC",
            &[&workOrWorkCompleted],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<IdTimeRow> = rows.iter().map(IdTimeRow::from_row).collect();

    {
        let count = data.len() as i64;
        Ok(Json(ActionResult::legacy_success(data, count, 0)))
    }
}

#[allow(non_snake_case)]
pub async fn readcompleted_list_id_next_count(
    pool: Extension<Pool>,
    axum::extract::Path((id, _count)): axum::extract::Path<(String, i64)>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let limit = if _count <= 0 { 0i64 } else { _count };
    let anchor = client
        .query_opt(
            "SELECT \"xcreateTime\" FROM PP_C_READCOMPLETED WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(anchor_row) = anchor else {
        let empty: Vec<IdTimeRow> = Vec::new();
        return Ok(Json(ActionResult::success(empty)));
    };
    let anchor_time: Option<String> = anchor_row.get("xcreateTime");
    let rows = client
        .query(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READCOMPLETED WHERE (\"xcreateTime\" < $1 OR (\"xcreateTime\" = $1 AND xid < $2)) ORDER BY \"xcreateTime\" DESC, xid DESC LIMIT $3",
            &[&anchor_time, &id, &limit],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<IdTimeRow> = rows.iter().map(IdTimeRow::from_row).collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(data, count, 0)))
}

#[allow(non_snake_case)]
pub async fn readcompleted_list_id_next_count_application_applicationFlag(
    pool: Extension<Pool>,
    axum::extract::Path((id, _count, applicationFlag)): axum::extract::Path<(String, i64, String)>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let limit = if _count <= 0 { 0i64 } else { _count };
    let anchor = client
        .query_opt(
            "SELECT \"xcreateTime\" FROM PP_C_READCOMPLETED WHERE xid = $1 AND xapplication = $2",
            &[&id, &applicationFlag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(anchor_row) = anchor else {
        let empty: Vec<IdTimeRow> = Vec::new();
        return Ok(Json(ActionResult::success(empty)));
    };
    let anchor_time: Option<String> = anchor_row.get("xcreateTime");
    let rows = client
        .query(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READCOMPLETED WHERE (\"xcreateTime\" < $1 OR (\"xcreateTime\" = $1 AND xid < $2)) AND xapplication = $4 ORDER BY \"xcreateTime\" DESC, xid DESC LIMIT $3",
            &[&anchor_time, &id, &limit, &applicationFlag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<IdTimeRow> = rows.iter().map(IdTimeRow::from_row).collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(data, count, 0)))
}

#[allow(non_snake_case)]
pub async fn readcompleted_list_id_next_count_filter(
    pool: Extension<Pool>,
    axum::extract::Path((id, _count)): axum::extract::Path<(String, i64)>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let limit = if _count <= 0 { 0i64 } else { _count };
    let anchor = client
        .query_opt(
            "SELECT \"xcreateTime\" FROM PP_C_READCOMPLETED WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(anchor_row) = anchor else {
        let empty: Vec<IdTimeRow> = Vec::new();
        return Ok(Json(ActionResult::success(empty)));
    };
    let anchor_time: Option<String> = anchor_row.get("xcreateTime");
    let rows = client
        .query(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READCOMPLETED WHERE (\"xcreateTime\" < $1 OR (\"xcreateTime\" = $1 AND xid < $2)) ORDER BY \"xcreateTime\" DESC, xid DESC LIMIT $3",
            &[&anchor_time, &id, &limit],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<IdTimeRow> = rows.iter().map(IdTimeRow::from_row).collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(data, count, 0)))
}

#[allow(non_snake_case)]
pub async fn readcompleted_list_id_next_count_process_processFlag(
    pool: Extension<Pool>,
    axum::extract::Path((id, _count, processFlag)): axum::extract::Path<(String, i64, String)>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let limit = if _count <= 0 { 0i64 } else { _count };
    let anchor = client
        .query_opt(
            "SELECT \"xcreateTime\" FROM PP_C_READCOMPLETED WHERE xid = $1 AND xprocess = $2",
            &[&id, &processFlag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(anchor_row) = anchor else {
        let empty: Vec<IdTimeRow> = Vec::new();
        return Ok(Json(ActionResult::success(empty)));
    };
    let anchor_time: Option<String> = anchor_row.get("xcreateTime");
    let rows = client
        .query(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READCOMPLETED WHERE (\"xcreateTime\" < $1 OR (\"xcreateTime\" = $1 AND xid < $2)) AND xprocess = $4 ORDER BY \"xcreateTime\" DESC, xid DESC LIMIT $3",
            &[&anchor_time, &id, &limit, &processFlag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<IdTimeRow> = rows.iter().map(IdTimeRow::from_row).collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(data, count, 0)))
}

#[allow(non_snake_case)]
pub async fn readcompleted_list_id_prev_count(
    pool: Extension<Pool>,
    axum::extract::Path((id, _count)): axum::extract::Path<(String, i64)>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let limit = if _count <= 0 { 0i64 } else { _count };
    let anchor = client
        .query_opt(
            "SELECT \"xcreateTime\" FROM PP_C_READCOMPLETED WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(anchor_row) = anchor else {
        let empty: Vec<IdTimeRow> = Vec::new();
        return Ok(Json(ActionResult::success(empty)));
    };
    let anchor_time: Option<String> = anchor_row.get("xcreateTime");
    let rows = client
        .query(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READCOMPLETED WHERE (\"xcreateTime\" > $1 OR (\"xcreateTime\" = $1 AND xid > $2)) ORDER BY \"xcreateTime\" ASC, xid ASC LIMIT $3",
            &[&anchor_time, &id, &limit],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let mut data: Vec<IdTimeRow> = rows.iter().map(IdTimeRow::from_row).collect();
    data.reverse();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(data, count, 0)))
}

#[allow(non_snake_case)]
pub async fn readcompleted_list_id_prev_count_application_applicationFlag(
    pool: Extension<Pool>,
    axum::extract::Path((id, _count, applicationFlag)): axum::extract::Path<(String, i64, String)>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let limit = if _count <= 0 { 0i64 } else { _count };
    let anchor = client
        .query_opt(
            "SELECT \"xcreateTime\" FROM PP_C_READCOMPLETED WHERE xid = $1 AND xapplication = $2",
            &[&id, &applicationFlag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(anchor_row) = anchor else {
        let empty: Vec<IdTimeRow> = Vec::new();
        return Ok(Json(ActionResult::success(empty)));
    };
    let anchor_time: Option<String> = anchor_row.get("xcreateTime");
    let rows = client
        .query(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READCOMPLETED WHERE (\"xcreateTime\" > $1 OR (\"xcreateTime\" = $1 AND xid > $2)) AND xapplication = $4 ORDER BY \"xcreateTime\" ASC, xid ASC LIMIT $3",
            &[&anchor_time, &id, &limit, &applicationFlag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let mut data: Vec<IdTimeRow> = rows.iter().map(IdTimeRow::from_row).collect();
    data.reverse();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(data, count, 0)))
}

#[allow(non_snake_case)]
pub async fn readcompleted_list_id_prev_count_filter(
    pool: Extension<Pool>,
    axum::extract::Path((id, _count)): axum::extract::Path<(String, i64)>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let limit = if _count <= 0 { 0i64 } else { _count };
    let anchor = client
        .query_opt(
            "SELECT \"xcreateTime\" FROM PP_C_READCOMPLETED WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(anchor_row) = anchor else {
        let empty: Vec<IdTimeRow> = Vec::new();
        return Ok(Json(ActionResult::success(empty)));
    };
    let anchor_time: Option<String> = anchor_row.get("xcreateTime");
    let rows = client
        .query(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READCOMPLETED WHERE (\"xcreateTime\" > $1 OR (\"xcreateTime\" = $1 AND xid > $2)) ORDER BY \"xcreateTime\" ASC, xid ASC LIMIT $3",
            &[&anchor_time, &id, &limit],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let mut data: Vec<IdTimeRow> = rows.iter().map(IdTimeRow::from_row).collect();
    data.reverse();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(data, count, 0)))
}

#[allow(non_snake_case)]
pub async fn readcompleted_list_id_prev_count_process_processFlag(
    pool: Extension<Pool>,
    axum::extract::Path((id, _count, processFlag)): axum::extract::Path<(String, i64, String)>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let limit = if _count <= 0 { 0i64 } else { _count };
    let anchor = client
        .query_opt(
            "SELECT \"xcreateTime\" FROM PP_C_READCOMPLETED WHERE xid = $1 AND xprocess = $2",
            &[&id, &processFlag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(anchor_row) = anchor else {
        let empty: Vec<IdTimeRow> = Vec::new();
        return Ok(Json(ActionResult::success(empty)));
    };
    let anchor_time: Option<String> = anchor_row.get("xcreateTime");
    let rows = client
        .query(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READCOMPLETED WHERE (\"xcreateTime\" > $1 OR (\"xcreateTime\" = $1 AND xid > $2)) AND xprocess = $4 ORDER BY \"xcreateTime\" ASC, xid ASC LIMIT $3",
            &[&anchor_time, &id, &limit, &processFlag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let mut data: Vec<IdTimeRow> = rows.iter().map(IdTimeRow::from_row).collect();
    data.reverse();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(data, count, 0)))
}

#[allow(non_snake_case)]
pub async fn readcompleted_v2_count(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = u4_require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let count = readcompleted_my_total(&client, &sess.person_unique).await?;

    // 本函数没有自己的 SELECT（转发给 readcompleted_my_total），改成 DTO 后
    // 字段清单只剩签名，会让整个 handler 从快照里消失；保留字面量 Map。
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([(
            "count".to_string(),
            Value::Number(serde_json::Number::from(count)),
        )]),
    ))))
}

#[allow(non_snake_case)]
pub async fn readcompleted_v2_list(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READCOMPLETED WHERE 1=1 ORDER BY \"xcreateTime\" DESC",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<IdTimeRow> = rows.iter().map(IdTimeRow::from_row).collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(data, count, 0)))
}

#[allow(non_snake_case)]
pub(crate) async fn readcompleted_v2_list_create_paging_page_size_size_core(
    pool: Extension<Pool>,
    page: i64,
    size: i64,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    let (size, offset) = shared::response::page_window(page, size)?;
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READCOMPLETED WHERE 1=1 ORDER BY \"xcreateTime\" DESC LIMIT $1::bigint OFFSET $2::bigint",
            &[&size, &offset],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<IdTimeRow> = rows.iter().map(IdTimeRow::from_row).collect();

    {
        let count = data.len() as i64;
        Ok(Json(ActionResult::legacy_success(data, count, 0)))
    }
}

#[allow(non_snake_case)]
pub async fn readcompleted_v2_list_create_paging_page_size_size(
    pool: Extension<Pool>,
    axum::extract::Path((page, size)): axum::extract::Path<(i64, i64)>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    readcompleted_v2_list_create_paging_page_size_size_core(pool, page, size).await
}

#[allow(non_snake_case)]
pub async fn readcompleted_v2_list_create_paging_page_size_size_p3(
    pool: Extension<Pool>,
    axum::extract::Path((page, size, _s2)): axum::extract::Path<(i64, i64, String)>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    readcompleted_v2_list_create_paging_page_size_size_core(pool, page, size).await
}

#[allow(non_snake_case)]
pub async fn readcompleted_v2_list_create_id_next_count(
    pool: Extension<Pool>,
    axum::extract::Path((id, _count)): axum::extract::Path<(String, i64)>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    u4_require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let limit = if _count <= 0 { 0i64 } else { _count };
    let anchor = client
        .query_opt(
            "SELECT \"xcreateTime\" FROM PP_C_READCOMPLETED WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(anchor_row) = anchor else {
        let empty: Vec<IdTimeRow> = Vec::new();
        return Ok(Json(ActionResult::success(empty)));
    };
    let anchor_time: Option<String> = anchor_row.get("xcreateTime");
    let rows = client
        .query(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READCOMPLETED WHERE (\"xcreateTime\" < $1 OR (\"xcreateTime\" = $1 AND xid < $2)) ORDER BY \"xcreateTime\" DESC, xid DESC LIMIT $3",
            &[&anchor_time, &id, &limit],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<IdTimeRow> = rows.iter().map(IdTimeRow::from_row).collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(data, count, 0)))
}

#[allow(non_snake_case)]
pub async fn readcompleted_v2_list_create_id_prev_count(
    pool: Extension<Pool>,
    axum::extract::Path((id, _count)): axum::extract::Path<(String, i64)>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    u4_require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let limit = if _count <= 0 { 0i64 } else { _count };
    let anchor = client
        .query_opt(
            "SELECT \"xcreateTime\" FROM PP_C_READCOMPLETED WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(anchor_row) = anchor else {
        let empty: Vec<IdTimeRow> = Vec::new();
        return Ok(Json(ActionResult::success(empty)));
    };
    let anchor_time: Option<String> = anchor_row.get("xcreateTime");
    let rows = client
        .query(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READCOMPLETED WHERE (\"xcreateTime\" > $1 OR (\"xcreateTime\" = $1 AND xid > $2)) ORDER BY \"xcreateTime\" ASC, xid ASC LIMIT $3",
            &[&anchor_time, &id, &limit],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let mut data: Vec<IdTimeRow> = rows.iter().map(IdTimeRow::from_row).collect();
    data.reverse();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(data, count, 0)))
}

#[allow(non_snake_case)]
pub(crate) async fn readcompleted_v2_list_paging_page_size_size_core(
    pool: Extension<Pool>,
    page: i64,
    size: i64,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    let (size, offset) = shared::response::page_window(page, size)?;
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READCOMPLETED WHERE 1=1 ORDER BY \"xcreateTime\" DESC LIMIT $1::bigint OFFSET $2::bigint",
            &[&size, &offset],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<IdTimeRow> = rows.iter().map(IdTimeRow::from_row).collect();

    {
        let count = data.len() as i64;
        Ok(Json(ActionResult::legacy_success(data, count, 0)))
    }
}

#[allow(non_snake_case)]
pub async fn readcompleted_v2_list_paging_page_size_size(
    pool: Extension<Pool>,
    axum::extract::Path((page, size)): axum::extract::Path<(i64, i64)>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    readcompleted_v2_list_paging_page_size_size_core(pool, page, size).await
}

#[allow(non_snake_case)]
pub async fn readcompleted_v2_list_paging_page_size_size_p3(
    pool: Extension<Pool>,
    axum::extract::Path((page, size, _s2)): axum::extract::Path<(i64, i64, String)>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    readcompleted_v2_list_paging_page_size_size_core(pool, page, size).await
}

#[allow(non_snake_case)]
pub async fn readcompleted_v2_list_id_next_count(
    pool: Extension<Pool>,
    axum::extract::Path((id, _count)): axum::extract::Path<(String, i64)>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let limit = if _count <= 0 { 0i64 } else { _count };
    let anchor = client
        .query_opt(
            "SELECT \"xcreateTime\" FROM PP_C_READCOMPLETED WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(anchor_row) = anchor else {
        let empty: Vec<IdTimeRow> = Vec::new();
        return Ok(Json(ActionResult::success(empty)));
    };
    let anchor_time: Option<String> = anchor_row.get("xcreateTime");
    let rows = client
        .query(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READCOMPLETED WHERE (\"xcreateTime\" < $1 OR (\"xcreateTime\" = $1 AND xid < $2)) ORDER BY \"xcreateTime\" DESC, xid DESC LIMIT $3",
            &[&anchor_time, &id, &limit],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<IdTimeRow> = rows.iter().map(IdTimeRow::from_row).collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(data, count, 0)))
}

#[allow(non_snake_case)]
pub async fn readcompleted_v2_list_id_prev_count(
    pool: Extension<Pool>,
    axum::extract::Path((id, _count)): axum::extract::Path<(String, i64)>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let limit = if _count <= 0 { 0i64 } else { _count };
    let anchor = client
        .query_opt(
            "SELECT \"xcreateTime\" FROM PP_C_READCOMPLETED WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(anchor_row) = anchor else {
        let empty: Vec<IdTimeRow> = Vec::new();
        return Ok(Json(ActionResult::success(empty)));
    };
    let anchor_time: Option<String> = anchor_row.get("xcreateTime");
    let rows = client
        .query(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READCOMPLETED WHERE (\"xcreateTime\" > $1 OR (\"xcreateTime\" = $1 AND xid > $2)) ORDER BY \"xcreateTime\" ASC, xid ASC LIMIT $3",
            &[&anchor_time, &id, &limit],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let mut data: Vec<IdTimeRow> = rows.iter().map(IdTimeRow::from_row).collect();
    data.reverse();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(data, count, 0)))
}

#[allow(non_snake_case)]
pub async fn readcompleted_id(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READCOMPLETED WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("readcompleted not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn readcompleted_id_manage(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READCOMPLETED WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("readcompleted not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn readcompleted_id_manage_mockdeletetoget(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    u4_require_ppc_person(&pool.0, session, "PP_C_READCOMPLETED", &id).await?;
    let client = shared::db::acquire(&pool).await?;
    let result = client
        .execute("DELETE FROM PP_C_READCOMPLETED WHERE xid = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("readcompleted not found")));
    }

    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READCOMPLETED WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let result = client
        .execute("DELETE FROM PP_C_READCOMPLETED WHERE xid = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("readcompleted not found")));
    }

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("readcompleted not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn readcompleted_id_opinion_manage(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READCOMPLETED WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("readcompleted not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn readcompleted_id_reference(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READCOMPLETED WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("readcompleted not found"))),
    }
}
