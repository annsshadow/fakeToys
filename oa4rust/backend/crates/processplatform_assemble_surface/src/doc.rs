// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::*;

pub(crate) async fn doc_to_word_for_job(
    pool: &Pool,
    person: &str,
    work_id: &str,
    work_table: &'static str,
    body: Value,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // work_table 仅由两个调用点的字面量决定（"pp_c_work"/"pp_c_workcompleted"）：
    // 类型上钉成 &'static str，表名要拼进 SQL，绝不能来自请求数据。
    let content = body
        .get("content")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .trim()
        .to_string();
    let file_name = body
        .get("fileName")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .trim()
        .to_string();
    let site = body
        .get("site")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .trim()
        .to_string();
    if content.is_empty() || file_name.is_empty() || site.is_empty() {
        return Err(AppError::BadRequest(
            "content, fileName and site are required (o2 Wi contract)".to_string(),
        ));
    }
    let client = shared::db::acquire(pool).await?;
    let sql = format!("SELECT xjob FROM {work_table} WHERE xid = $1 AND deleted_at IS NULL");
    let job: String = client
        .query_opt(&sql, &[&work_id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .map(|row| row.get::<_, Option<String>>("xjob").unwrap_or_default())
        .filter(|j| !j.is_empty())
        .ok_or(AppError::NotFound)?;

    // o2 对 content 先做 URLDecoder.decode（前端以 URL 编码形式提交）
    let content = percent_decode(&content);

    let bytes = u2_render::html_to_word_binary(&content)?;

    // 按 job+site+文件名匹配既有附件：命中则覆盖内容，否则新建（o2 同语义）
    let existing = client
        .query_opt(
            "SELECT id FROM pp_c_attachment WHERE xjob = $1 AND xsite = $2 AND lower(xname) = lower($3) LIMIT 1",
            &[&job, &site, &file_name],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let storage = shared::storage::storage_with_pool(pool.clone());
    let attachment_id = match existing {
        Some(row) => {
            let id: String = row.get("id");
            let key = u2_att_blob_key(&id, &file_name)?;
            u2_att_persist_verified(storage.as_ref(), &key, &bytes).await?;
            let ext = file_extension_of(&file_name);
            client
                .execute(
                    "UPDATE pp_c_attachment SET xstorage = $1, xname = $2, xextension = $3, \
                     xlength = $4, \"xupdateTime\" = NOW() WHERE id = $5",
                    &[&key, &file_name, &ext, &(bytes.len() as i64), &id],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            id
        }
        None => {
            let id = uuid::Uuid::new_v4().to_string();
            let key = u2_att_blob_key(&id, &file_name)?;
            u2_att_persist_verified(storage.as_ref(), &key, &bytes).await?;
            let ext = file_extension_of(&file_name);
            let now = chrono::Utc::now().to_rfc3339();
            client
                .execute(
                    "INSERT INTO pp_c_attachment \
                     (\"xid\",\"xname\",\"xextension\",\"xlength\",\"xstorage\",\"xsite\",\"xjob\",\
                      \"xperson\",\"xlastUpdatePerson\",\"xcreateTime\",\"xupdateTime\",\
                      id,\"creator\",\"creator_person\",\"create_time\",\"update_time\") \
                     VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$8,$9,$9,$1,$8,$8,$9,$9)",
                    &[
                        &id,
                        &file_name,
                        &ext,
                        &(bytes.len() as i64),
                        &key,
                        &site,
                        &job,
                        &person,
                        &now,
                    ],
                )
                .await
                .map_err(|e| {
                    tracing::warn!(error = %e, "docToWord attachment insert failed after blob write");
                    AppError::Internal
                })?;
            id
        }
    };

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("id".to_string(), Value::String(attachment_id))]),
    ))))
}
