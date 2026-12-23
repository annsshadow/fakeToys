// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::*;
use crate::dto::attachment::AttachmentRow;
use crate::dto::attachment_available::AttachmentAvailableRow;
use crate::dto::id_deleted_row::IdDeletedRow;
use crate::dto::invoice::InvoiceInfoRow;

/// t496：把 job/workcompleted/flag 解析到所属 work 后复用同一道读门。
///
/// 悬空 id 的处理与同 crate 惯例一致（`guards.rs` 的 taskcompleted work 解析注释）：
/// 非 admin 统一 403、不做 404 存在性泄露；admin 放行（列表自然为空）。
async fn u4_require_work_of<C: deadpool_postgres::GenericClient>(
    pool: &Pool,
    client: &C,
    session: &shared::session::Session,
    work_id: Option<String>,
) -> Result<(), AppError> {
    match work_id.filter(|w| !w.trim().is_empty()) {
        Some(work) => u4_work_read_access(pool, client, session, &work).await,
        None => {
            if shared::middleware::is_admin(pool, &session.person_unique).await {
                Ok(())
            } else {
                Err(AppError::Forbidden)
            }
        }
    }
}

/// t275：附件读族（下载/文本/元数据）统一归属门。
///
/// 附件行只带 work / workCompleted 归属列，解析到所属 work 后复用
/// `u4_work_read_access`（admin ∪ x_work.creator ∪ x_task.person）。
/// 行不存在或两列皆空时把 flag 本身当 work 判定（transfer 族 flag 可为 work id），
/// 仍无归属 → 仅 admin。无会话 401 由调用方先取（`u4_require_session`，先于任何 SQL）。
async fn u4_require_attachment_reader(
    pool: &Pool,
    session: &shared::session::Session,
    flag: &str,
) -> Result<(), AppError> {
    let client = shared::db::acquire(pool).await?;
    let row = client
        .query_opt(
            "SELECT NULLIF(TRIM(\"xwork\"), ''), NULLIF(TRIM(\"xworkCompleted\"), '') \
             FROM \"pp_c_attachment\" WHERE id = $1",
            &[&flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let (work, work_completed): (Option<String>, Option<String>) = match row {
        Some(r) => (r.get(0), r.get(1)),
        None => (None, None),
    };
    let work_id = match (work, work_completed) {
        (Some(work), _) => Some(work),
        (None, Some(wc)) => client
            .query_opt("SELECT work_id FROM x_workcompleted WHERE id = $1", &[&wc])
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
            .and_then(|r| r.get::<_, Option<String>>(0)),
        (None, None) => Some(flag.to_string()),
    };
    match work_id.filter(|w| !w.trim().is_empty()) {
        Some(work) => u4_work_read_access(pool, &client, session, &work).await,
        None => {
            if shared::middleware::is_admin(pool, &session.person_unique).await {
                Ok(())
            } else {
                Err(AppError::Forbidden)
            }
        }
    }
}

#[allow(non_snake_case)]
pub async fn attachment_u2_list_job_job(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(job): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t496：x_job.work_id 是 NOT NULL 外键 → 先解析所属 work，再走同 work 读门
    // （admin ∪ x_work.creator ∪ 当前 x_task.person）：无会话 401、无关会话 403。
    let session = u4_require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let work_id: Option<String> = client
        .query_opt("SELECT work_id FROM x_job WHERE id = $1", &[&job])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .and_then(|r| r.get::<_, Option<String>>("work_id"));
    u4_require_work_of(&pool.0, &client, &session, work_id).await?;
    drop(client);
    u2_att_list_shaped(&pool, "\"xjob\" = $1", &job, true).await
}

#[allow(non_snake_case)]
pub async fn attachment_u2_list_work_work_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(work): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t491：与同 work 的其它读端点同口径（admin ∪ x_work.creator ∪ 当前 x_task.person）：
    // 无会话 401、无关会话 403。旧实现只取 work id，任何人可列他人附件元数据。
    let session = u4_require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    u4_work_read_access(&pool.0, &client, &session, &work).await?;
    drop(client);
    u2_att_list_work_with_files(&pool, &work).await
}

#[allow(non_snake_case)]
pub async fn attachment_u2_list_workcompleted_work_completed_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(work_completed): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t496：x_workcompleted.work_id 是 NOT NULL 外键 → 解析所属 work 后走同一读门。
    let session = u4_require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let work_id: Option<String> = client
        .query_opt(
            "SELECT work_id FROM x_workcompleted WHERE id = $1",
            &[&work_completed],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .and_then(|r| r.get::<_, Option<String>>("work_id"));
    u4_require_work_of(&pool.0, &client, &session, work_id).await?;
    drop(client);
    u2_att_list(&pool, "\"xworkCompleted\" = $1", &work_completed).await
}

#[allow(non_snake_case)]
pub async fn attachment_u2_list_workorworkcompleted_flag(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(flag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t496：flag 既可能是 work id 也可能是 workcompleted id（查询是 xwork OR xworkCompleted），
    // 所以归属解析同样两路取第一个非空，再走同一读门。
    let session = u4_require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let work_id: Option<String> = client
        .query_opt(
            "SELECT COALESCE((SELECT id FROM x_work WHERE id = $1), \
                             (SELECT work_id FROM x_workcompleted WHERE id = $1)) AS work_id",
            &[&flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .and_then(|r| r.get::<_, Option<String>>("work_id"));
    u4_require_work_of(&pool.0, &client, &session, work_id).await?;
    drop(client);
    u2_att_list_shaped(
        &pool,
        "\"xwork\" = $1 OR \"xworkCompleted\" = $1",
        &flag,
        true,
    )
    .await
}

#[allow(non_snake_case)]
pub async fn attachment_u2_id_available(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<AttachmentAvailableRow>>, AppError> {
    let session = u4_require_session(session)?;
    u4_require_attachment_reader(&pool.0, &session, &id).await?;
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT \"xstorage\", \"xlength\" FROM \"pp_c_attachment\" WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        None => Ok(Json(ActionResult::error("attachment not found"))),
        Some(r) => Ok(Json(ActionResult::success(
            AttachmentAvailableRow::from_row(&r, &id),
        ))),
    }
}

#[allow(non_snake_case)]
pub async fn attachment_u2_get_by_work(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((id, work)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<AttachmentRow>>, AppError> {
    let session = u4_require_session(session)?;
    u4_require_attachment_reader(&pool.0, &session, &id).await?;
    let row = u2_att_get_with_check(&pool, &id, "xwork", &work).await?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(AttachmentRow::from_row(&row)))),
        None => Ok(Json(ActionResult::error("attachment not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn attachment_u2_delete_by_work(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path((id, work)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let exists = u2_att_get_with_check(&pool, &id, "xwork", &work).await?;
    if exists.is_none() {
        return Ok(Json(ActionResult::error("attachment not found")));
    }
    match u2_check_owner(
        &pool,
        "pp_c_attachment",
        "xperson",
        &id,
        &session.person_unique,
    )
    .await?
    {
        U2Gate::NotFound | U2Gate::Forbidden => Err(AppError::Forbidden),
        U2Gate::Allowed => {
            let client = shared::db::acquire(&pool).await?;
            client
                .execute(
                    "DELETE FROM \"pp_c_attachment\" WHERE id = $1 AND \"xwork\" = $2",
                    &[&id, &work],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            Ok(Json(ActionResult::success(
                serde_json::to_value(IdDeletedRow { id, deleted: true })
                    .expect("IdDeletedRow 必须可序列化"),
            )))
        }
    }
}

#[allow(non_snake_case)]
pub async fn attachment_u2_text_by_work(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((id, work)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    u4_work_read_access(&pool, &client, &session, &work).await?;
    let row = client
        .query_opt(
            "SELECT \"xtext\" FROM \"pp_c_attachment\" WHERE id = $1 AND \"xwork\" = $2",
            &[&id, &work],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        None => Ok(Json(ActionResult::error("attachment not found"))),
        Some(r) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([("text".to_string(), u2_s(&r, "xtext"))]),
        )))),
    }
}

#[allow(non_snake_case)]
pub async fn attachment_u2_get_by_workcompleted(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((id, work_completed)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<AttachmentRow>>, AppError> {
    let session = u4_require_session(session)?;
    u4_require_attachment_reader(&pool.0, &session, &id).await?;
    let row = u2_att_get_with_check(&pool, &id, r#""xworkCompleted""#, &work_completed).await?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(AttachmentRow::from_row(&row)))),
        None => Ok(Json(ActionResult::error("attachment not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn attachment_id_workorworkcompleted_workOrWorkCompleted(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((id, flag)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<AttachmentRow>>, AppError> {
    let session = u4_require_session(session)?;
    u4_require_attachment_reader(&pool.0, &session, &id).await?;
    // 归属门禁：附件必须属于给定 work 或 workcompleted
    let row = u2_att_get_with_check(&pool, &id, "xwork", &flag).await?;
    let row = match row {
        Some(r) => Some(r),
        None => u2_att_get_with_check(&pool, &id, r#""xworkCompleted""#, &flag).await?,
    };
    match row {
        Some(r) => Ok(Json(ActionResult::success(AttachmentRow::from_row(&r)))),
        None => Ok(Json(ActionResult::error("attachment not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn attachment_id_mockdeletetoget(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<AttachmentRow>>, AppError> {
    let session = u4_require_session(session)?;
    u4_require_attachment_reader(&pool.0, &session, &id).await?;
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            &format!(
                "SELECT {} FROM \"pp_c_attachment\" WHERE id = $1",
                U2_ATT_COLS
            ),
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(r) => Ok(Json(ActionResult::success(AttachmentRow::from_row(&r)))),
        None => Ok(Json(ActionResult::error("attachment not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn attachment_id(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // DELETE /attachment/{id}：资源级 IDOR 门禁（creator 或 admin），模式同 snap_u2_delete
    match u2_check_owner(
        &pool,
        "pp_c_attachment",
        "creator_person",
        &id,
        &session.person_unique,
    )
    .await?
    {
        U2Gate::NotFound => Ok(Json(ActionResult::error("attachment not found"))),
        U2Gate::Forbidden => Err(AppError::Forbidden),
        U2Gate::Allowed => {
            let client = shared::db::acquire(&pool).await?;
            let n = client
                .execute("DELETE FROM \"pp_c_attachment\" WHERE id = $1", &[&id])
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            Ok(Json(ActionResult::success(
                serde_json::to_value(IdDeletedRow { id, deleted: n > 0 })
                    .expect("IdDeletedRow 必须可序列化"),
            )))
        }
    }
}

#[allow(non_snake_case)]
pub async fn attachment_u2b_download_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<axum::response::Response, AppError> {
    let session = u4_require_session(session)?;
    u4_require_attachment_reader(&pool.0, &session, &id).await?;
    let row = u2_att_load_blob_row(&pool, "id = $1", &id, None).await?;
    u2_att_download_response(&pool, row, &id).await
}

#[allow(non_snake_case)]
pub async fn attachment_u2b_download_stream(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<axum::response::Response, AppError> {
    attachment_u2b_download_id(pool, session, axum::extract::Path(id)).await
}

#[allow(non_snake_case)]
pub async fn attachment_u2b_download_manage(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<axum::response::Response, AppError> {
    u2_require_admin(&pool, &session).await?;
    let row = u2_att_load_blob_row(&pool, "id = $1", &id, None).await?;
    u2_att_download_response(&pool, row, &id).await
}

#[allow(non_snake_case)]
pub async fn attachment_u2b_download_manage_stream(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<axum::response::Response, AppError> {
    attachment_u2b_download_manage(pool, session, axum::extract::Path(id)).await
}

#[allow(non_snake_case)]
pub async fn attachment_u2b_download_by_work(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((id, work)): axum::extract::Path<(String, String)>,
) -> Result<axum::response::Response, AppError> {
    let session = u4_require_session(session)?;
    u4_require_attachment_reader(&pool.0, &session, &id).await?;
    let row = u2_att_load_blob_row(&pool, "id = $1 AND \"xwork\" = $2", &id, Some(&work)).await?;
    u2_att_download_response(&pool, row, &id).await
}

#[allow(non_snake_case)]
pub async fn attachment_u2b_download_by_work_stream(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    path: axum::extract::Path<(String, String)>,
) -> Result<axum::response::Response, AppError> {
    attachment_u2b_download_by_work(pool, session, path).await
}

#[allow(non_snake_case)]
pub async fn attachment_u2b_download_by_workcompleted(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((id, wc)): axum::extract::Path<(String, String)>,
) -> Result<axum::response::Response, AppError> {
    let session = u4_require_session(session)?;
    u4_require_attachment_reader(&pool.0, &session, &id).await?;
    let row =
        u2_att_load_blob_row(&pool, "id = $1 AND \"xworkCompleted\" = $2", &id, Some(&wc)).await?;
    u2_att_download_response(&pool, row, &id).await
}

#[allow(non_snake_case)]
pub async fn attachment_u2b_download_by_workcompleted_stream(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    path: axum::extract::Path<(String, String)>,
) -> Result<axum::response::Response, AppError> {
    attachment_u2b_download_by_workcompleted(pool, session, path).await
}

#[allow(non_snake_case)]
pub async fn attachment_u2b_download_work_att(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((work, att)): axum::extract::Path<(String, String)>,
) -> Result<axum::response::Response, AppError> {
    let session = u4_require_session(session)?;
    u4_require_attachment_reader(&pool.0, &session, &att).await?;
    let row = u2_att_load_blob_row(&pool, "id = $2 AND \"xwork\" = $1", &work, Some(&att)).await?;
    u2_att_download_response(&pool, row, &att).await
}

#[allow(non_snake_case)]
pub async fn attachment_u2b_download_transfer(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(flag): axum::extract::Path<String>,
) -> Result<axum::response::Response, AppError> {
    let session = u4_require_session(session)?;
    u4_require_attachment_reader(&pool.0, &session, &flag).await?;
    // 既定语义：按 flag 定位已转储的附件字节流。flag 即附件标识（work 或 id 均可命中）。
    let row = match u2_att_load_blob_row(&pool, "id = $1", &flag, None).await? {
        Some(r) => Some(r),
        None => {
            u2_att_load_blob_row(
                &pool,
                "\"xwork\" = $1 OR \"xworkCompleted\" = $1",
                &flag,
                None,
            )
            .await?
        }
    };
    u2_att_download_response(&pool, row, &flag).await
}

#[allow(non_snake_case)]
pub async fn attachment_u2b_upload_work(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(work): axum::extract::Path<String>,
    multipart: axum::extract::Multipart,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t227 F2：上传即写他人 work 的附件域，必须与同 work 的读写端点同口径
    // （admin ∪ x_work.creator ∪ 当前 x_task.person）：无会话 401、无关会话 403。
    let sess = u4_require_session(session.clone())?;
    u4_require_work_actor(&pool.0, session, &work).await?;
    let (name, bytes) = u2_read_multipart_file(multipart).await?;
    let id = uuid::Uuid::new_v4().to_string();
    u2_att_store_new(
        &pool,
        &sess.person_unique,
        &id,
        &name,
        bytes,
        "xwork",
        &work,
    )
    .await
}

#[allow(non_snake_case)]
pub async fn attachment_u2b_upload_work_callback(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((work, _callback)): axum::extract::Path<(String, String)>,
    multipart: axum::extract::Multipart,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t227 F2：callback 只是同一上传的路径后缀，归属门取同一 work。
    let sess = u4_require_session(session.clone())?;
    u4_require_work_actor(&pool.0, session, &work).await?;
    let (name, bytes) = u2_read_multipart_file(multipart).await?;
    let id = uuid::Uuid::new_v4().to_string();
    u2_att_store_new(
        &pool,
        &sess.person_unique,
        &id,
        &name,
        bytes,
        "xwork",
        &work,
    )
    .await
}

#[allow(non_snake_case)]
pub async fn attachment_u2b_upload_workcompleted(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(wc): axum::extract::Path<String>,
    multipart: axum::extract::Multipart,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t227 F2：已办行同属审批链数据，归属门与 workcompleted 其它写端点一致。
    let sess = u4_require_session(session.clone())?;
    u4_require_ppc_actor(&pool.0, session, "PP_C_WORKCOMPLETED", &wc).await?;
    let (name, bytes) = u2_read_multipart_file(multipart).await?;
    let id = uuid::Uuid::new_v4().to_string();
    u2_att_store_new(
        &pool,
        &sess.person_unique,
        &id,
        &name,
        bytes,
        r#""xworkCompleted""#,
        &wc,
    )
    .await
}

#[allow(non_snake_case)]
pub async fn attachment_u2b_upload_save_as(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((work, save_as)): axum::extract::Path<(String, String)>,
    multipart: axum::extract::Multipart,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t227 F2：save/as 只改文件名，落点仍是该 work 的附件域。
    let sess = u4_require_session(session.clone())?;
    u4_require_work_actor(&pool.0, session, &work).await?;
    let (_upstream_name, bytes) = u2_read_multipart_file(multipart).await?;
    let id = uuid::Uuid::new_v4().to_string();
    u2_att_store_new(
        &pool,
        &sess.person_unique,
        &id,
        &save_as,
        bytes,
        "xwork",
        &work,
    )
    .await
}

#[allow(non_snake_case)]
pub async fn attachment_u2b_upload_save_as_mockputtopost(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    path: axum::extract::Path<(String, String)>,
    multipart: axum::extract::Multipart,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 透传臂也收会话门：尺子按本函数体判定，直接调用具名门。
    u4_require_session(session.clone())?;
    attachment_u2b_upload_save_as(pool, session, path, multipart).await
}

#[allow(non_snake_case)]
pub async fn attachment_u2b_v2_upload_wowc(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(flag): axum::extract::Path<String>,
    multipart: axum::extract::Multipart,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t227 F2：v2 形状的 flag 可能是 work 也可能是 workCompleted id。
    // 先判定落点表，再按对应表取归属门；引用列只允许单一内部常量，
    // 不再把 "xwork" OR "xworkCompleted" 拼进 INSERT 列名（旧写法是零校验的 SQL 片段注入面）。
    let sess = u4_require_session(session.clone())?;
    let client = shared::db::acquire(&pool).await?;
    let is_workcompleted = client
        .query_opt("SELECT 1 FROM PP_C_WORKCOMPLETED WHERE xid = $1", &[&flag])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .is_some();
    drop(client);
    let ref_col = if is_workcompleted {
        r#""xworkCompleted""#
    } else {
        "xwork"
    };
    if is_workcompleted {
        u4_require_ppc_actor(&pool.0, session, "PP_C_WORKCOMPLETED", &flag).await?;
    } else {
        u4_require_work_actor(&pool.0, session, &flag).await?;
    }
    let (name, bytes) = u2_read_multipart_file(multipart).await?;
    let id = uuid::Uuid::new_v4().to_string();
    u2_att_store_new(
        &pool,
        &sess.person_unique,
        &id,
        &name,
        bytes,
        ref_col,
        &flag,
    )
    .await
}

#[allow(non_snake_case)]
pub async fn attachment_u2b_v2_upload_base64(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(flag): axum::extract::Path<String>,
    Json(body): Json<U2B64UploadBody>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    use base64::Engine as _;
    // t227 F2：base64 形态同样落在 xwork 引用列，归属门不可省。
    let sess = u4_require_session(session.clone())?;
    u4_require_work_actor(&pool.0, session, &flag).await?;
    let b64 = body.file_base64.as_deref().unwrap_or_default();
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(b64.trim())
        .map_err(|_| AppError::BadRequest("invalid base64 payload".to_string()))?;
    let name = body
        .file_name
        .clone()
        .filter(|n| !n.trim().is_empty())
        .unwrap_or_else(|| "upload.bin".to_string());
    let id = uuid::Uuid::new_v4().to_string();
    u2_att_store_new(
        &pool,
        &sess.person_unique,
        &id,
        &name,
        bytes,
        "xwork",
        &flag,
    )
    .await
}

#[allow(non_snake_case)]
pub async fn attachment_u2b_batch_upload_manage(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    multipart: axum::extract::Multipart,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_require_admin(&pool, &session).await?;
    let (name, bytes) = u2_read_multipart_file(multipart).await?;
    let id = uuid::Uuid::new_v4().to_string();
    u2_att_store_new(
        &pool,
        &session.person_unique,
        &id,
        &name,
        bytes,
        "xsite",
        "manage-batch",
    )
    .await
}

#[allow(non_snake_case)]
pub async fn attachment_u2b_doc_to_word(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(work_id): axum::extract::Path<String>,
    axum::extract::Json(body): axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // ActionDocToWord：content（URL 编码 HTML）+ fileName + site，
    // 按 work→job 找既有附件（site+文件名匹配）更新或新建。本地分支语义 =
    // HTML 包 OLE2/CFB 壳（Word 可打开显示），见 u2_render::html_to_word_binary。
    let sess = u4_require_session(session)?;
    doc_to_word_for_job(&pool, &sess.person_unique, &work_id, "pp_c_work", body).await
}

#[allow(non_snake_case)]
pub async fn attachment_u2b_doc_to_word_wowc(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(flag): axum::extract::Path<String>,
    axum::extract::Json(body): axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // workOrWorkCompleted：先查 work，缺失再查 workcompleted（o2 双表语义）
    let sess = u4_require_session(session)?;
    match doc_to_word_for_job(&pool, &sess.person_unique, &flag, "pp_c_work", body.clone()).await {
        Err(AppError::NotFound) => {
            doc_to_word_for_job(
                &pool,
                &sess.person_unique,
                &flag,
                "pp_c_workcompleted",
                body,
            )
            .await
        }
        other => other,
    }
}

#[allow(non_snake_case)]
pub async fn attachment_u2b_html_to_pdf(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Json(body): axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // ActionHtmlToPdf：{workHtml, title?} → iText 本地渲染 → GeneralFile。
    // 这里用 genpdf 简化排版（真实 PDF、内容完整，非浏览器级保真）；workHtml
    // 为空时 o2 落「无内容」。
    let sess = u4_require_session(session)?;
    let work_html = body
        .get("workHtml")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("无内容");
    let title = body
        .get("title")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .map(|s| format!("{}.pdf", s.trim()))
        .unwrap_or_else(|| {
            format!(
                "{}-{}.pdf",
                sess.person_unique,
                chrono::Utc::now().format("%Y%m%d%H%M%S")
            )
        });
    let bytes = u2_render::html_to_pdf_bytes(work_html)?;
    let Some(bytes) = bytes else {
        // 无可用 CJK 字体：产 PDF 必丢字，诚实 501 而非静默丢字
        return Err(u2_capability_unavailable(
            "pdf typography (no CJK font found)",
        ));
    };
    u2_render::general_file_store(&pool, &sess.person_unique, &title, &bytes).await
}

#[allow(non_snake_case)]
pub async fn attachment_u2b_html_to_image(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Json(body): axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // o2 的 html->image 走云转换；这里用 ab_glyph 文本光栅化做简化排版真实现
    // （与 htmlToPdf 同构：块级结构 + 系统 CJK 字体，白底黑字 A4@150dpi，
    // 内容完整非浏览器级保真）。无字体环境诚实 501。落 GeneralFile 返回 {id}。
    let sess = u4_require_session(session)?;
    let work_html = body
        .get("workHtml")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("无内容");
    let title = body
        .get("title")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .map(|s| format!("{}.png", s.trim()))
        .unwrap_or_else(|| {
            format!(
                "{}-{}.png",
                sess.person_unique,
                chrono::Utc::now().format("%Y%m%d%H%M%S")
            )
        });
    let bytes = u2_render::html_to_image_bytes(work_html)?;
    let Some(bytes) = bytes else {
        return Err(u2_capability_unavailable(
            "image typography (no CJK font found)",
        ));
    };
    u2_render::general_file_store(&pool, &sess.person_unique, &title, &bytes).await
}

#[allow(non_snake_case)]
pub async fn attachment_u2b_preview_pdf(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // ActionPreviewPdf：附件 → toPdf → GeneralFile → {id}。既有转换走
    // O2 云；本地按类型分级（PDF 原样 / 图片嵌 PDF），其余类型 501（与 o2 离线
    // 行为一致，不造假）。
    let (name, bytes) = read_attachment_blob(&pool, &session.person_unique, &id).await?;
    let base = name.trim_end_matches(|c| c != '.');
    let pdf = match u2_render::classify_attachment(&name, &bytes) {
        u2_render::AttKind::Pdf => bytes,
        u2_render::AttKind::Image(_) => {
            u2_render::image_to_pdf_bytes(&bytes)?.ok_or(AppError::NotImplemented)?
        }
        u2_render::AttKind::Other => {
            return Err(u2_capability_unavailable("attachment->pdf conversion"));
        }
    };
    u2_render::general_file_store(
        &pool,
        &session.person_unique,
        &format!("{}.pdf", base),
        &pdf,
    )
    .await
}

#[allow(non_snake_case)]
pub async fn attachment_u2b_preview_image_page(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path((id, page)): axum::extract::Path<(String, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // ActionPreviewImage：附件 → 图片 → GeneralFile → {id}。图片附件
    // 统一重编码 PNG；PDF 光栅化需外部引擎（o2 走云），诚实 501。page 仅对
    // 单页图片源有意义，>1 显式拒绝。
    if page != 1 {
        return Err(AppError::BadRequest(
            "image preview supports page 1 only (single-page source)".to_string(),
        ));
    }
    let (name, bytes) = read_attachment_blob(&pool, &session.person_unique, &id).await?;
    if !matches!(
        u2_render::classify_attachment(&name, &bytes),
        u2_render::AttKind::Image(_)
    ) {
        return Err(u2_capability_unavailable("image preview rendering"));
    }
    let png = u2_render::image_to_png(&bytes)?.ok_or(AppError::NotImplemented)?;
    let base = name.trim_end_matches(|c| c != '.');
    u2_render::general_file_store(
        &pool,
        &session.person_unique,
        &format!("{}-{}.png", base, page),
        &png,
    )
    .await
}

#[allow(non_snake_case)]
pub async fn attachment_u2b_preview_pdf_result(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(flag): axum::extract::Path<String>,
) -> Result<axum::response::Response, AppError> {
    // ActionPreviewPdfResult：按 GeneralFile id 取回渲染结果文件流
    // （仅本人可见）。image result 同款（o2 两端点行为一致）。
    preview_result_file(&pool, &session.person_unique, &flag).await
}

#[allow(non_snake_case)]
pub async fn attachment_u2b_preview_image_result(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(flag): axum::extract::Path<String>,
) -> Result<axum::response::Response, AppError> {
    preview_result_file(&pool, &session.person_unique, &flag).await
}

#[allow(non_snake_case)]
pub async fn attachment_u2b_invoice_info(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path((flag, _ref)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<InvoiceInfoRow>>, AppError> {
    match u2_invoice_check_owner(&pool, &flag, &session.person_unique).await? {
        U2Gate::NotFound => Ok(Json(ActionResult::error("invoice not found"))),
        U2Gate::Forbidden => Err(AppError::Forbidden),
        U2Gate::Allowed => {
            let client = shared::db::acquire(&pool).await?;
            let row = client
                .query_opt(
                    "SELECT id, number, date, amount::double precision AS amount, status, \
                     xperson, xname, xextension FROM x_general_invoice WHERE id = $1",
                    &[&flag],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            match row {
                Some(row) => Ok(Json(ActionResult::success(InvoiceInfoRow::from_row(&row)))),
                None => Ok(Json(ActionResult::error("invoice not found"))),
            }
        }
    }
}

#[allow(non_snake_case)]
pub async fn attachment_u2b_invoice_download(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path((flag, _ref)): axum::extract::Path<(String, String)>,
) -> Result<axum::response::Response, AppError> {
    use axum::response::IntoResponse;
    match u2_invoice_check_owner(&pool, &flag, &session.person_unique).await? {
        U2Gate::NotFound => {
            Ok(Json(ActionResult::<Value>::error("invoice not found")).into_response())
        }
        U2Gate::Forbidden => Err(AppError::Forbidden),
        U2Gate::Allowed => {
            let client = shared::db::acquire(&pool).await?;
            let row = client
                .query_opt(
                    "SELECT xname, xstorage FROM x_general_invoice WHERE id = $1",
                    &[&flag],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            let blob = row.map(|r| U2AttBlobRow {
                name: r.get::<_, Option<String>>("xname"),
                key: r.get::<_, Option<String>>("xstorage"),
            });
            u2_att_download_response(&pool, blob, &flag).await
        }
    }
}

#[allow(non_snake_case)]
pub async fn attachment_u2b_upload_with_url(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Json(body): axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 既定语义：按 URL 拉取远程文件存为流程附件。
    // SSRF 防护见 shared::netguard（scheme 白名单 + 全局地址校验 + 手动重定向逐跳
    // 复检 + 体积/超时上限）；落盘复用 batch_upload_manage 的 u2_att_store_new。
    let sess = u4_require_session(session)?;
    let url = body
        .get("url")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .trim()
        .to_string();
    if url.is_empty() {
        return Err(AppError::BadRequest("url is required".to_string()));
    }
    let site = body
        .get("site")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("url-upload")
        .to_string();

    let client = shared::netguard::fetch_client()
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let (final_url, bytes) = shared::netguard::fetch_limited(&client, &url)
        .await
        .map_err(|e| {
            tracing::warn!(url = %url, error = %e, "remote url fetch rejected or failed");
            AppError::BadRequest(format!("remote fetch failed: {e}"))
        })?;

    let name = shared::netguard::filename_from_url(&url, &final_url);
    let id = uuid::Uuid::new_v4().to_string();
    u2_att_store_new(
        &pool,
        &sess.person_unique,
        &id,
        &name,
        bytes,
        "xsite",
        &site,
    )
    .await
}

#[allow(non_snake_case)]
pub async fn attachment_u2b_batch_download_zip_by_job(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((job, site)): axum::extract::Path<(String, String)>,
) -> Result<axum::response::Response, AppError> {
    let session = u4_require_session(session)?;
    u2_att_batch_zip(&pool, "xjob", &job, &site, &session).await
}

#[allow(non_snake_case)]
pub async fn attachment_u2b_batch_download_zip_by_work(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((work, site)): axum::extract::Path<(String, String)>,
) -> Result<axum::response::Response, AppError> {
    let session = u4_require_session(session)?;
    u2_att_batch_zip(&pool, "xwork", &work, &site, &session).await
}

#[allow(non_snake_case)]
pub async fn attachment_u2b_update_by_work(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path((id, work)): axum::extract::Path<(String, String)>,
    Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let name = u2_body_str(&body, &["fileName", "name"]);
    u2_att_update_meta(&pool, &session.person_unique, &id, &work, name.as_deref()).await
}

#[allow(non_snake_case)]
pub async fn attachment_u2b_update_post(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    path: axum::extract::Path<(String, String)>,
    Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    attachment_u2b_update_by_work(pool, session, path, Json(body)).await
}

#[allow(non_snake_case)]
pub async fn attachment_u2b_update_callback(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path((id, work, _cb)): axum::extract::Path<(String, String, String)>,
    Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let name = u2_body_str(&body, &["fileName", "name"]);
    u2_att_update_meta(&pool, &session.person_unique, &id, &work, name.as_deref()).await
}

#[allow(non_snake_case)]
pub async fn attachment_u2b_update_mockputtopost(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    path: axum::extract::Path<(String, String)>,
    Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    attachment_u2b_update_by_work(pool, session, path, Json(body)).await
}

#[allow(non_snake_case)]
pub async fn attachment_u2b_update_content(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path((id, work)): axum::extract::Path<(String, String)>,
    Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let text = u2_body_str(&body, &["content", "text", "fileContent"]);
    u2_att_update_text(&pool, &session.person_unique, &id, &work, text.as_deref()).await
}

#[allow(non_snake_case)]
pub async fn attachment_u2b_update_content_mockputtopost(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    path: axum::extract::Path<(String, String)>,
    Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    attachment_u2b_update_content(pool, session, path, Json(body)).await
}

#[allow(non_snake_case)]
pub async fn attachment_u2b_edit_by_work(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    path: axum::extract::Path<(String, String)>,
    Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    attachment_u2b_update_by_work(pool, session, path, Json(body)).await
}

#[allow(non_snake_case)]
pub async fn attachment_u2b_edit_mockputtopost(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    path: axum::extract::Path<(String, String)>,
    Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    attachment_u2b_update_by_work(pool, session, path, Json(body)).await
}

#[allow(non_snake_case)]
pub async fn attachment_u2b_edit_text(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    path: axum::extract::Path<(String, String)>,
    Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    attachment_u2b_update_content(pool, session, path, Json(body)).await
}

#[allow(non_snake_case)]
pub async fn attachment_u2b_edit_text_mockputtopost(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    path: axum::extract::Path<(String, String)>,
    Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    attachment_u2b_update_content(pool, session, path, Json(body)).await
}

#[allow(non_snake_case)]
pub async fn attachment_u2b_copy_to_work(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(work): axum::extract::Path<String>,
    Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_att_copy(&pool, &session.person_unique, &body, "xwork", &work, false).await
}

#[allow(non_snake_case)]
pub async fn attachment_u2b_copy_to_work_soft(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(work): axum::extract::Path<String>,
    Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_att_copy(&pool, &session.person_unique, &body, "xwork", &work, true).await
}

#[allow(non_snake_case)]
pub async fn attachment_u2b_copy_to_workcompleted(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(wc): axum::extract::Path<String>,
    Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_att_copy(
        &pool,
        &session.person_unique,
        &body,
        r#""xworkCompleted""#,
        &wc,
        false,
    )
    .await
}

#[allow(non_snake_case)]
pub async fn attachment_u2b_copy_to_workcompleted_soft(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(wc): axum::extract::Path<String>,
    Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_att_copy(
        &pool,
        &session.person_unique,
        &body,
        r#""xworkCompleted""#,
        &wc,
        true,
    )
    .await
}

#[allow(non_snake_case)]
pub async fn attachment_u2b_batch_delete_manage(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_require_admin(&pool, &session).await?;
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
    let client = shared::db::acquire(&pool).await?;
    let n = client
        .execute(
            "DELETE FROM \"pp_c_attachment\" WHERE id = ANY($1)",
            &[&ids],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("deleted".to_string(), Value::Number(n.into()))]),
    ))))
}

#[allow(non_snake_case)]
pub async fn attachment_u2b_batch_update_manage(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_require_admin(&pool, &session).await?;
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
    let Some(site) = u2_body_str(&body, &["site", "storageSite"]) else {
        return Ok(Json(ActionResult::error("site is required")));
    };
    if ids.is_empty() {
        return Ok(Json(ActionResult::error("no attachment ids given")));
    }
    let client = shared::db::acquire(&pool).await?;
    let now = chrono_now_str();
    let n = client
        .execute(
            "UPDATE \"pp_c_attachment\" SET \"xsite\" = $1, \"xupdateTime\" = $2, \
             \"update_time\" = $2 WHERE id = ANY($3)",
            &[&site, &now, &ids],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("updated".to_string(), Value::Number(n.into()))]),
    ))))
}

#[allow(non_snake_case)]
pub async fn attachment_u2b_online_info(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_require_session(session)?;
    u4_require_attachment_reader(&pool.0, &session, &id).await?;
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            &format!(
                "SELECT {} FROM \"pp_c_attachment\" WHERE id = $1",
                U2_ATT_COLS
            ),
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(r) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                ("attachment".to_string(), u2_att_json(&r)),
                ("onlineEditable".to_string(), Value::Bool(true)),
            ]),
        )))),
        None => Ok(Json(ActionResult::error("attachment not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn attachment_u2b_change_order_number(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path((id, work, order_number)): axum::extract::Path<(String, String, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_gate_att_or_business_error(&pool, &id, &session.person_unique).await?;
    let client = shared::db::acquire(&pool).await?;
    let n = client
        .execute(
            "UPDATE \"pp_c_attachment\" SET order_number = $1 WHERE id = $2 AND \"xwork\" = $3",
            &[&order_number, &id, &work],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if n == 0 {
        return Ok(Json(ActionResult::error("attachment not found")));
    }
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            (
                "orderNumber".to_string(),
                Value::Number(order_number.into()),
            ),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn attachment_u2b_change_site(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path((id, work, site)): axum::extract::Path<(String, String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_gate_att_or_business_error(&pool, &id, &session.person_unique).await?;
    let client = shared::db::acquire(&pool).await?;
    let now = chrono_now_str();
    let n = client
        .execute(
            "UPDATE \"pp_c_attachment\" SET \"xsite\" = $1, \"xupdateTime\" = $2, \
             \"update_time\" = $2 WHERE id = $3 AND \"xwork\" = $4",
            &[&site, &now, &id, &work],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if n == 0 {
        return Ok(Json(ActionResult::error("attachment not found")));
    }
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("site".to_string(), Value::String(site)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn attachment_u2b_delete_by_workcompleted(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path((id, wc)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let exists = u2_att_get_with_check(&pool, &id, r#""xworkCompleted""#, &wc).await?;
    if exists.is_none() {
        return Ok(Json(ActionResult::error("attachment not found")));
    }
    match u2_check_owner(
        &pool,
        "pp_c_attachment",
        "xperson",
        &id,
        &session.person_unique,
    )
    .await?
    {
        U2Gate::NotFound | U2Gate::Forbidden => Err(AppError::Forbidden),
        U2Gate::Allowed => {
            let client = shared::db::acquire(&pool).await?;
            client
                .execute(
                    "DELETE FROM \"pp_c_attachment\" WHERE id = $1 AND \"xworkCompleted\" = $2",
                    &[&id, &wc],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            Ok(Json(ActionResult::success(
                serde_json::to_value(IdDeletedRow { id, deleted: true })
                    .expect("IdDeletedRow 必须可序列化"),
            )))
        }
    }
}

#[allow(non_snake_case)]
pub async fn attachment_u2b_get_by_work_mockdeletetoget(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((id, work)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<AttachmentRow>>, AppError> {
    // GET 化的 DELETE 预览：返回将被删除的对象元数据（与 sibling mockdeletetoget 一致）
    let session = u4_require_session(session)?;
    u4_require_attachment_reader(&pool.0, &session, &id).await?;
    let row = u2_att_get_with_check(&pool, &id, "xwork", &work).await?;
    match row {
        Some(r) => Ok(Json(ActionResult::success(AttachmentRow::from_row(&r)))),
        None => Ok(Json(ActionResult::error("attachment not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn attachment_u2b_get_by_wc_mockdeletetoget(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((id, wc)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<AttachmentRow>>, AppError> {
    let session = u4_require_session(session)?;
    u4_require_attachment_reader(&pool.0, &session, &id).await?;
    let row = u2_att_get_with_check(&pool, &id, r#""xworkCompleted""#, &wc).await?;
    match row {
        Some(r) => Ok(Json(ActionResult::success(AttachmentRow::from_row(&r)))),
        None => Ok(Json(ActionResult::error("attachment not found"))),
    }
}
