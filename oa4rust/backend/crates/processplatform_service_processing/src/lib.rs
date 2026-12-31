// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

#![allow(dead_code, clippy::type_complexity)]
use axum::{Json, extract::Extension};
use chrono::NaiveDateTime;
use deadpool_postgres::Pool;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use shared::{error::AppError, response::ActionResult, response::row_to_json};
use std::collections::HashMap;
use uuid::Uuid;

pub mod approval_automation;
pub mod automation_outbox;
pub mod dto;
pub mod maintenance;
pub mod routes;
pub mod u2;
pub mod work_actions;

#[derive(Debug, Deserialize)]
pub struct CreateProcessRequest {
    pub name: Option<String>,
    pub description: Option<String>,
    pub category: Option<String>,
}

#[allow(non_snake_case)]
pub async fn get_process(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u4_require_work_owner(&pool.0, session, &id).await?;
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, title, process, application, work_status, creator, create_time, start_time, end_time FROM x_work WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let row = match rows.first() {
        Some(r) => r,
        None => {
            return Ok(Json(ActionResult::success(Value::Object(
                serde_json::Map::from_iter([
                    ("id".to_string(), Value::String(id)),
                    ("title".to_string(), Value::String("".to_string())),
                    ("process".to_string(), Value::String("".to_string())),
                    ("application".to_string(), Value::String("".to_string())),
                    ("workStatus".to_string(), Value::String("".to_string())),
                    ("creator".to_string(), Value::String("".to_string())),
                    ("tasks".to_string(), Value::Array(vec![])),
                ]),
            ))));
        }
    };

    let tasks = client
        .query(
            "SELECT id, title, activity, activity_token, person, task_status, start_time, end_time FROM x_task WHERE work = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|err| AppError::internal_with_source(concat!(file!(), ":", line!()), err))?;
    let fmt_ts = |v: Option<chrono::NaiveDateTime>| v.map(|t| t.to_string()).unwrap_or_default();
    // F-P2-1：task_status 为催办目标选择（active/processing 优先）提供真值。
    let task_list: Vec<Value> = tasks
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "title".to_string(),
                    Value::String(row.get::<_, Option<String>>("title").unwrap_or_default()),
                ),
                (
                    "activity".to_string(),
                    Value::String(row.get::<_, Option<String>>("activity").unwrap_or_default()),
                ),
                (
                    "activityToken".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("activity_token")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "person".to_string(),
                    Value::String(row.get::<_, Option<String>>("person").unwrap_or_default()),
                ),
                (
                    "startTime".to_string(),
                    Value::String(fmt_ts(row.get("start_time"))),
                ),
                (
                    "endTime".to_string(),
                    Value::String(fmt_ts(row.get("end_time"))),
                ),
                (
                    "taskStatus".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("task_status")
                            .unwrap_or_default(),
                    ),
                ),
            ]))
        })
        .collect();

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(row.get("id"))),
            (
                "title".to_string(),
                Value::String(row.get::<_, Option<String>>("title").unwrap_or_default()),
            ),
            (
                "process".to_string(),
                Value::String(row.get::<_, Option<String>>("process").unwrap_or_default()),
            ),
            (
                "application".to_string(),
                Value::String(
                    row.get::<_, Option<String>>("application")
                        .unwrap_or_default(),
                ),
            ),
            (
                "workStatus".to_string(),
                Value::String(
                    row.get::<_, Option<String>>("work_status")
                        .unwrap_or_default(),
                ),
            ),
            (
                "creator".to_string(),
                Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default()),
            ),
            (
                "createTime".to_string(),
                Value::String(fmt_ts(row.get("create_time"))),
            ),
            (
                "startTime".to_string(),
                Value::String(fmt_ts(row.get("start_time"))),
            ),
            (
                "endTime".to_string(),
                Value::String(fmt_ts(row.get("end_time"))),
            ),
            ("tasks".to_string(), Value::Array(task_list)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn create_process(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Json(req): Json<CreateProcessRequest>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 第五十三批：建单要求有效会话（无会话 401，不落库）。
    u4_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let id = Uuid::new_v4().to_string();
    let title = req.name.unwrap_or_default();
    let application = req.category.clone().unwrap_or_default();
    let process = req.category.unwrap_or_else(|| "default".to_string());

    client
        .execute(
            "INSERT INTO x_work (id, title, process, application, work_status, creator, create_time, start_time, current_node) \
             VALUES ($1, $2, $3, $4, $5, $6, NOW(), NOW(), $7)",
            &[&id, &title, &process, &application, &"pending", &"system", &"Start Event"],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("id".to_string(), Value::String(id))]),
    ))))
}

#[allow(non_snake_case)]
pub async fn list_processes(
    pool: Extension<Pool>,
    axum::extract::Path(category): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, title, process, application, work_status, creator, create_time FROM x_work WHERE application = $1 ORDER BY create_time DESC",
            &[&category],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("title"))),
                (
                    "category".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("application")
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
pub async fn execute_process(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_session(session)?;
    let mut client = shared::db::acquire(&pool).await?;
    let tx = client.transaction().await?;
    let locked = tx
        .query_opt(
            "SELECT creator, work_status FROM x_work WHERE id = $1 FOR UPDATE",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let creator: Option<String> = locked
        .as_ref()
        .and_then(|row| row.get::<_, Option<String>>("creator"));
    let work_status: Option<String> = locked
        .as_ref()
        .and_then(|row| row.get::<_, Option<String>>("work_status"));
    u4_require_actor(&pool.0, &session, creator.as_deref().unwrap_or("")).await?;
    // 状态机：重复 retract 会重复取消任务（并可能在已完成单据上回退状态）。
    work_actions::validate_work_action(
        work_actions::WorkAction::Retract,
        work_status.as_deref().unwrap_or(""),
    )?;
    tx.execute(
        "UPDATE x_work SET work_status = $1 WHERE id = $2",
        &[&"processing", &id],
    )
    .await
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let task_id = Uuid::new_v4().to_string();
    let app_name = resolve_application_name(&tx, &id).await?;
    // t144：首个待办的负责人原写空串，导致 task_list_my 一类按 person 取数的端点永远看不到
    // 自己刚发起的任务（真机 person='' 行只增不减）。此处落 work 发起人；creator 为空（脏行）
    // 时退到会话人，绝不写 "system" 之类的伪人员。
    let task_person: String = creator.clone().unwrap_or_default();
    tx.execute(
        "INSERT INTO x_task (id, title, work, activity, activity_token, person, application_name, start_time) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, NOW())",
        &[&task_id, &"Process Task", &id, &"start", &"", &task_person, &app_name],
    )
    .await
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    tx.commit().await?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("taskId".to_string(), Value::String(task_id)),
            (
                "status".to_string(),
                Value::String("processing".to_string()),
            ),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn get_process_instance(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(execution_id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_session(session)?;
    u4_require_work_read_access(&pool.0, &session, &execution_id).await?;
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, title, process, application, work_status, creator, create_time, start_time, end_time FROM x_work WHERE id = $1",
            &[&execution_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;

    let tasks = client
        .query(
            "SELECT id, title, activity, activity_token, person, start_time, end_time FROM x_task WHERE work = $1",
            &[&execution_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    // x_work/x_task 的时间列都是 TIMESTAMP，统一按 NaiveDateTime 读取再回写字符串。
    let fmt_ts = |v: Option<chrono::NaiveDateTime>| v.map(|t| t.to_string()).unwrap_or_default();
    let task_list: Vec<Value> = tasks
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "title".to_string(),
                    Value::String(row.get::<_, Option<String>>("title").unwrap_or_default()),
                ),
                (
                    "activity".to_string(),
                    Value::String(row.get::<_, Option<String>>("activity").unwrap_or_default()),
                ),
                (
                    "activityToken".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("activity_token")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "person".to_string(),
                    Value::String(row.get::<_, Option<String>>("person").unwrap_or_default()),
                ),
                (
                    "startTime".to_string(),
                    Value::String(fmt_ts(row.get("start_time"))),
                ),
                (
                    "endTime".to_string(),
                    Value::String(fmt_ts(row.get("end_time"))),
                ),
            ]))
        })
        .collect();

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(row.get("id"))),
            (
                "title".to_string(),
                Value::String(row.get::<_, Option<String>>("title").unwrap_or_default()),
            ),
            (
                "process".to_string(),
                Value::String(row.get::<_, Option<String>>("process").unwrap_or_default()),
            ),
            (
                "application".to_string(),
                Value::String(
                    row.get::<_, Option<String>>("application")
                        .unwrap_or_default(),
                ),
            ),
            (
                "workStatus".to_string(),
                Value::String(
                    row.get::<_, Option<String>>("work_status")
                        .unwrap_or_default(),
                ),
            ),
            (
                "creator".to_string(),
                Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default()),
            ),
            (
                "createTime".to_string(),
                Value::String(fmt_ts(row.get("create_time"))),
            ),
            (
                "startTime".to_string(),
                Value::String(fmt_ts(row.get("start_time"))),
            ),
            (
                "endTime".to_string(),
                Value::String(fmt_ts(row.get("end_time"))),
            ),
            ("tasks".to_string(), Value::Array(task_list)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn cancel_process_instance(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(execution_id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let creator: Option<String> = client
        .query_opt("SELECT creator FROM x_work WHERE id = $1", &[&execution_id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .and_then(|row| row.get::<_, Option<String>>("creator"));
    u4_require_actor(&pool.0, &session, creator.as_deref().unwrap_or("")).await?;
    client
        .execute(
            "UPDATE x_work SET work_status = $1, end_time = NOW() WHERE id = $2",
            &[&"cancelled", &execution_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let row = client
        .query_opt(
            "SELECT id, title, process, application, work_status, creator, create_time, start_time, end_time FROM x_work WHERE id = $1",
            &[&execution_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    Ok(Json(ActionResult::success(row_to_json(&row))))
}

pub fn router(pool: deadpool_postgres::Pool) -> axum::Router {
    routes::router(pool)
}

// ──────────────────────────────────────────────────────────────────────────────
// Work operations
// ──────────────────────────────────────────────────────────────────────────────

/// 四轮 R4-1：引擎运行面的状态/归属写（task 认领·完成·退回·转办、work 终止·撤销）
/// 此前既不取 Session 也不校归属，任一登录用户可按 ID 办理他人待办并落审批记录。
/// 无会话一律 401，不落到 SQL。
fn u4_session(
    session: Option<Extension<shared::session::Session>>,
) -> Result<shared::session::Session, AppError> {
    session.map(|ext| ext.0).ok_or(AppError::Unauthorized)
}

/// 归属门：负责人 / 发起人非空 → 本人或 admin（`require_owner`，无 DB 时 fail-closed）；
/// 为空（脏行 / 孤儿行）→ **仅 admin**，不用「空归属 = 人人可写」把数据缺陷洗成权限放行。
/// 注意引擎 Start Event 任务的 person 写成 "system"，该类任务只有 admin 能代办。
async fn u4_require_actor(
    pool: &Pool,
    session: &shared::session::Session,
    actor: &str,
) -> Result<(), AppError> {
    if actor.trim().is_empty() {
        return if shared::middleware::is_admin(pool, &session.person_unique).await {
            Ok(())
        } else {
            Err(AppError::Forbidden)
        };
    }
    shared::middleware::require_owner(pool, session, actor).await
}

/// 四轮 R4-10 第三批：`data/delete/{work}/{id}` 与 `data/path/delete/{work}/{id}`
/// 两把 POST 此前不取会话、不校归属，未认证请求按 ID 就能软删他人 work
/// （`x_work.deleted_at`）或批量改写其下 task/review 状态。 destructive 写按
/// surface 同口径收紧：无会话 401（先于任何 SQL，离线可证）；发起人非空 → 本人或 admin，
/// 发起人为空/行不存在 → 只允许 admin。
async fn u4_require_work_owner(
    pool: &Pool,
    session: Option<Extension<shared::session::Session>>,
    work_id: &str,
) -> Result<(), AppError> {
    let session = u4_session(session)?;
    let client = shared::db::acquire(pool).await?;
    let creator = client
        .query_opt("SELECT creator FROM x_work WHERE id = $1", &[&work_id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .and_then(|r| r.get::<_, Option<String>>("creator"))
        .map(|c| c.trim().to_string())
        .filter(|c| !c.is_empty());
    match creator.as_deref() {
        Some(c) => shared::middleware::require_owner(pool, &session, c).await,
        None => {
            if shared::middleware::is_admin(pool, &session.person_unique).await {
                Ok(())
            } else {
                Err(AppError::Forbidden)
            }
        }
    }
}

/// t441：读型 work 端点归属门（与 surface `u4_work_read_access` 同口径）：
/// admin 全量旁路；否则发起人或该 work 下 task 参与人；其余 403。
async fn u4_require_work_read_access(
    pool: &Pool,
    session: &shared::session::Session,
    work_id: &str,
) -> Result<(), AppError> {
    if shared::middleware::is_admin(pool, &session.person_unique).await {
        return Ok(());
    }
    let client = shared::db::acquire(pool).await?;
    let allowed = client
        .query_one(
            "SELECT (EXISTS(SELECT 1 FROM x_work w WHERE w.id = $1 AND w.deleted_at IS NULL AND LOWER(TRIM(w.creator)) = LOWER(TRIM($2))) OR EXISTS(SELECT 1 FROM x_task t WHERE t.work = $1 AND t.deleted_at IS NULL AND LOWER(TRIM(t.person)) = LOWER(TRIM($2)))) AS allowed",
            &[&work_id.to_string(), &session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .get::<_, bool>("allowed");
    if allowed {
        Ok(())
    } else {
        Err(AppError::Forbidden)
    }
}

/// t352 IDOR-08：按 `workcompleted_id` 读内容型附件时经 `x_workcompleted.work_id`
/// 落到所属 work 的归属门（admin ∪ x_work.creator）；解析不到归属 → 仅 admin。
async fn u4_require_workcompleted_read(
    pool: &Pool,
    session: Option<Extension<shared::session::Session>>,
    work_completed_id: &str,
) -> Result<(), AppError> {
    let current = u4_session(session)?;
    let client = shared::db::acquire(pool).await?;
    let work_id = client
        .query_opt(
            "SELECT work_id FROM x_workcompleted WHERE id = $1",
            &[&work_completed_id.to_string()],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .and_then(|r| r.get::<_, Option<String>>("work_id"))
        .map(|w| w.trim().to_string())
        .filter(|w| !w.is_empty());
    match work_id.as_deref() {
        Some(w) => u4_require_work_owner(pool, Some(Extension(current)), w).await,
        None => {
            if shared::middleware::is_admin(pool, &current.person_unique).await {
                Ok(())
            } else {
                Err(AppError::Forbidden)
            }
        }
    }
}

/// 解析任务 applicationName：优先 x_work.application（去空白非空），否则经 x_work.process
/// 取 x_process_definition.name；两处皆空或无 work 行返回 None，由读侧投影 fallback 兜底，
/// 绝不伪造名称。供本 crate 各建任务路径（含 u2 子模块）共用，保证三端投影一致。
pub(crate) async fn resolve_application_name<C: deadpool_postgres::GenericClient>(
    db: &C,
    work_id: &str,
) -> Result<Option<String>, AppError> {
    let row = db
        .query_opt(
            "SELECT application, process FROM x_work WHERE id = $1",
            &[&work_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(row) = row else {
        return Ok(None);
    };
    let application = row
        .get::<_, Option<String>>("application")
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    if application.is_some() {
        return Ok(application);
    }
    let process = row.get::<_, Option<String>>("process");
    let Some(process) = process else {
        return Ok(None);
    };
    let name = db
        .query_opt(
            "SELECT name FROM x_process_definition WHERE id = $1 OR name = $1 LIMIT 1",
            &[&process],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .and_then(|r| r.get::<_, Option<String>>("name"))
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    Ok(name)
}

/// completed_time 一类「无时区 TIMESTAMP 文本列」的统一时间源（t998）。
///
/// 无时区列存的是 UTC 裸墙钟：docs/plans/f2e-endpoint-tracker.md 的时区同族扫描
/// 明确 `x_record.create_time（UTC 裸时间）`，同 crate 另有大量
/// `Utc::now().naive_utc()` 写入。用 `Local::now().naive_local()` 会在 +08 主机上
/// 写出快 8 小时的 completedTime，与其它时间列按字符串排序/比较时错位。
/// 展示层需要本地时间请按偏移自行转换，不要污染存储。
pub(crate) fn completed_time_now() -> String {
    chrono::Utc::now()
        .naive_utc()
        .format("%Y-%m-%d %H:%M:%S")
        .to_string()
}

/// t113：把「审批完成 → 已办投影 `pp_c_taskcompleted`」收成单一写入口，三条完成路径共用。
///
/// 此前只有 `task_complete` 写这张表；`work_complete` 与 u2 `work_processing_signal`
/// 完成工作/信号处理后不留痕，导致「已办」列表为空，而 surface 的撤回门禁
/// （`assemble_surface` 按 xjob + xperson 查该表）依赖这一行判定持有关系 ——
/// 缺投影等于撤回校验可绕过。三条路径统一在本函数落一行。
///
/// 列映射（032 migration 既有列）：`xid`=`task_id`，`xjob`/`job_id`=任务所属 work，
/// `xtitle`/`xstartTime`/`xcreateTime`/`xapplication`/`xprocess`/`creator_person` 取自
/// `x_work`（`creator_person` = `x_work.creator`），`xperson`=任务负责人（`x_task.person`），
/// `xactivityUnique`=`x_task.activity_token`，`xcreatorPerson`/`creator`=传入的会话操作人，
/// `xcompletedTime`/`xupdateTime`/`update_time`=传入的 `completed_time`。
///
/// 名称列不伪造：`xapplicationName` 走 `resolve_application_name`，`xprocessName` 查
/// `x_process_definition.name`（按 `xprocess` 的 id 匹配、`deleted_at IS NULL`）；
/// 解析不到一律落空串，**绝不回退成裸 id**（真机旧行 `xprocessName` 直接是 UUID）。
/// `xserial` 当前 = 任务 id，不是真流水号（全仓无流水号生成者）。
/// `xcreatorIdentity`/`xcreatorUnit`/`xapplicationAlias` 保持空值，不伪造身份/别名。
///
/// 幂等：该表唯一索引全部非唯一，重复调用会插重复行；本函数先按 `xid` 删除旧投影再插入，
/// 保证同一任务在「已办」里只有一行最新状态。`x_task` / `x_record` 才是只增不删的历史。
pub(crate) async fn insert_taskcompleted_projection<C: deadpool_postgres::GenericClient>(
    db: &C,
    task_id: &str,
    actor: &str,
    completed_time: &str,
    task_status: &str,
) -> Result<String, AppError> {
    let task_row = db
        .query_opt(
            "SELECT work, person, activity_token FROM x_task WHERE id = $1",
            &[&task_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    let work_id: String = task_row
        .get::<_, Option<String>>("work")
        .unwrap_or_default();
    let task_person: String = task_row
        .get::<_, Option<String>>("person")
        .unwrap_or_default();
    let activity_token: String = task_row
        .get::<_, Option<String>>("activity_token")
        .unwrap_or_default();
    let work_row = db
        .query_opt(
            "SELECT title, create_time, start_time, application, process, creator FROM x_work WHERE id = $1",
            &[&work_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let work_title: String = work_row
        .as_ref()
        .and_then(|r| r.get::<_, Option<String>>("title"))
        .unwrap_or_default();
    let work_process: String = work_row
        .as_ref()
        .and_then(|r| r.get::<_, Option<String>>("process"))
        .unwrap_or_default();
    let work_app: String = work_row
        .as_ref()
        .and_then(|r| r.get::<_, Option<String>>("application"))
        .unwrap_or_default();
    let work_creator: String = work_row
        .as_ref()
        .and_then(|r| r.get::<_, Option<String>>("creator"))
        .unwrap_or_default();
    let fmt_ts = |t: chrono::NaiveDateTime| t.to_string();
    let start_time = work_row
        .as_ref()
        .and_then(|r| r.get::<_, Option<chrono::NaiveDateTime>>("start_time"))
        .map(fmt_ts)
        .unwrap_or_default();
    let create_time = work_row
        .as_ref()
        .and_then(|r| r.get::<_, Option<chrono::NaiveDateTime>>("create_time"))
        .map(fmt_ts)
        .unwrap_or_default();
    let application_name = resolve_application_name(db, &work_id)
        .await?
        .unwrap_or_default();
    let process_name: String = db
        .query_opt(
            "SELECT name FROM x_process_definition WHERE id = $1 AND deleted_at IS NULL LIMIT 1",
            &[&work_process],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .and_then(|r| r.get::<_, Option<String>>("name"))
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_default();
    let completed_id = Uuid::new_v4().to_string();
    db.execute("DELETE FROM pp_c_taskcompleted WHERE xid = $1", &[&task_id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    db.execute(
        "INSERT INTO pp_c_taskcompleted \
         (xid, xjob, xtitle, \"xstartTime\", \"xcompletedTime\", \"xcreatorPerson\", \
          xapplication, \"xapplicationName\", xprocess, \"xprocessName\", xserial, xperson, \
          \"xactivityUnique\", \"xcreateTime\", \"xupdateTime\", id, create_time, update_time, creator, creator_person, task_status, job_id) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19, $20, $21, $22)",
        &[
            &task_id,
            &work_id,
            &work_title,
            &start_time,
            &completed_time,
            &actor,
            &work_app,
            &application_name,
            &work_process,
            &process_name,
            &task_id,
            &task_person,
            &activity_token,
            &create_time,
            &completed_time,
            &completed_id,
            &create_time,
            &completed_time,
            &actor,
            &work_creator,
            &task_status,
            &work_id,
        ],
    )
    .await
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(completed_id)
}

/// 从流程定义 JSON 中按 activity id 解析业务名：name 去空白非空则用之，否则回退 id；
/// 定义 JSON 缺失/不可解析/找不到 activity 返回 None（由投影 fallback 兜底）。
pub(crate) fn resolve_activity_name_from_definition(
    definition_json: Option<&str>,
    activity_id: &str,
) -> Option<String> {
    let value: Value = serde_json::from_str(definition_json?).ok()?;
    let activities = value.get("activities")?.as_array()?;
    let found = activities
        .iter()
        .find(|a| a.get("id").and_then(|v| v.as_str()) == Some(activity_id))?;
    let name = found
        .get("name")
        .and_then(|v| v.as_str())
        .map(str::to_string)
        .filter(|s| !s.trim().is_empty());
    Some(name.unwrap_or_else(|| activity_id.to_string()))
}

/// fork 用：经 work_id → x_work.process → x_process_definition.process_definition 解析 activity 业务名。
pub(crate) async fn resolve_activity_name<C: deadpool_postgres::GenericClient>(
    db: &C,
    work_id: &str,
    activity_id: &str,
) -> Result<Option<String>, AppError> {
    let definition = db
        .query_opt(
            "SELECT d.process_definition FROM x_process_definition d \
             JOIN x_work w ON (w.process = d.id OR w.process = d.name) \
             WHERE w.id = $1 LIMIT 1",
            &[&work_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .and_then(|r| r.get::<_, Option<String>>("process_definition"));
    Ok(resolve_activity_name_from_definition(
        definition.as_deref(),
        activity_id,
    ))
}

/// 管理员判定（`$2` = 会话身份）。与写面 `u4_require_actor` 同一张表/同一口径。
fn u4_admin_exists(actor_ph: &str) -> String {
    format!(
        "EXISTS(SELECT 1 FROM auth_person p \
          JOIN auth_person_role pr ON pr.person_id = p.id \
          JOIN auth_role r ON r.id = pr.role_id \
         WHERE {} \
           AND r.name = 'admin' AND r.deleted_at IS NULL AND r.disable = false)",
        shared::identity::caller_id_is("p", actor_ph)
    )
}

/// 读归属门（`x_task`）：负责人或发起人等于本人、或管理员。归属列空 → 不命中（fail-closed）。
/// 谓词写进 `WHERE`，行不存在与无权访问由 `u4_row_exists_error` 事后区分。
async fn u4_task_read_row(
    client: &deadpool_postgres::Client,
    id: &str,
    me: &str,
) -> Result<Option<deadpool_postgres::tokio_postgres::Row>, AppError> {
    let sql = format!(
        "SELECT t.id, t.title, t.work, t.activity, t.activity_token, t.person, t.task_status \
           FROM x_task t LEFT JOIN x_work w ON w.id = t.work \
          WHERE t.id = $1 \
            AND (NULLIF(BTRIM(t.person), '') = $2 \
                 OR NULLIF(BTRIM(w.creator), '') = $2 \
                 OR {})",
        u4_admin_exists("$2")
    );
    client
        .query_opt(&sql, &[&id, &me])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))
}

/// 读归属门（`x_attachment`）：`creator` 本人或管理员；空归属仅管理员。
async fn u4_attachment_read_row(
    client: &deadpool_postgres::Client,
    id: &str,
    me: &str,
) -> Result<Option<deadpool_postgres::tokio_postgres::Row>, AppError> {
    let sql = format!(
        "SELECT id, work_id, name, content, creator, create_time FROM x_attachment \
          WHERE id = $1 \
            AND (NULLIF(BTRIM(creator), '') = $2 OR {})",
        u4_admin_exists("$2")
    );
    client
        .query_opt(&sql, &[&id, &me])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))
}

/// 读归属门（单列版）：归属列非空且等于本人，或管理员；空归属/行不存在 →
/// 由 `u4_row_exists_error` 事后区分 403/404。调用点把整句 SELECT 字面量传进来，
/// 列名只做谓词拼接，不接收请求数据。
async fn u4_owner_read_row(
    client: &deadpool_postgres::Client,
    select_sql: &str,
    owner_col: &str,
    id: &str,
    me: &str,
) -> Result<Option<deadpool_postgres::tokio_postgres::Row>, AppError> {
    let sql = format!(
        "{select_sql} WHERE id = $1 \
           AND (NULLIF(BTRIM({owner_col}), '') = $2 OR {})",
        u4_admin_exists("$2")
    );
    client
        .query_opt(&sql, &[&id, &me])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))
}

/// 0 行命中时区分 403/404。该读**不参与授权**：判定已由带谓词的 SELECT 完成。
async fn u4_row_exists_error(
    client: &deadpool_postgres::Client,
    table: &str,
    id: &str,
) -> AppError {
    let sql = format!("SELECT EXISTS(SELECT 1 FROM {table} WHERE id = $1) AS row_exists");
    match client.query_one(&sql, &[&id]).await {
        Ok(row) => match row.try_get::<_, bool>("row_exists") {
            Ok(true) => AppError::Forbidden,
            Ok(false) => AppError::NotFound,
            Err(e) => AppError::internal_with_source(concat!(file!(), ":", line!()), e),
        },
        Err(e) => AppError::internal_with_source(concat!(file!(), ":", line!()), e),
    }
}

/// 第十六批：本 crate GET 面 27 条注册 / 22 把 handler 的归属门。
/// 键 → (整句字面量 SQL, 归属列名)；SQL 常量集中在此，调用点只给键与 ID，不做拼接。
/// WorkCompleted / Snap 两把键 hop 到 `x_work.creator`：快照行自身没有可用属主——
/// migration 033 虽然给 x_snap 加了 creator / person，本 crate 的写入路径从不填它们，
/// 全是 NULL，按「空归属」算等于没有。
enum U4ActorKey {
    Task,
    WorkCompleted,
    Snap,
}

fn u4_actor_key_sql(key: U4ActorKey) -> (&'static str, &'static [&'static str]) {
    match key {
        U4ActorKey::Task => (
            "SELECT t.person AS person, w.creator AS work_creator \
             FROM x_task t LEFT JOIN x_work w ON w.id = t.work WHERE t.id = $1",
            &["person", "work_creator"],
        ),
        U4ActorKey::WorkCompleted => (
            "SELECT wc.creator AS wc_creator, w.creator AS work_creator \
             FROM x_workcompleted wc LEFT JOIN x_work w ON w.id = wc.work_id WHERE wc.id = $1",
            &["wc_creator", "work_creator"],
        ),
        U4ActorKey::Snap => (
            "SELECT w.creator AS work_creator FROM x_snap s \
             LEFT JOIN x_work w ON w.id = s.work_id WHERE s.id = $1",
            &["work_creator"],
        ),
    }
}

/// 严格归属门（多列版，与 `u4_require_work_owner` 同口径）：任一非空归属列等于本人
/// → 放行；否则只允许 admin；行不存在 / 归属列全空 → admin only，不用「空归属 =
/// 人人可写」把数据缺陷洗成权限放行。
/// task 族为什么要两列：催办、过期、暂停这些动作的合法操作人本来就是流程双方——
/// 发起人催别人手里的办，负责人转办·暂停自己的办。只校其中一侧会把另一侧的正常
/// 流程判成越权；本批要关的是「双方之外的陌生会话按 ID 就能办他人待办」。
async fn u4_require_actors(
    pool: &Pool,
    session: &shared::session::Session,
    key: U4ActorKey,
    id: &str,
) -> Result<(), AppError> {
    let (sql, cols) = u4_actor_key_sql(key);
    let client = shared::db::acquire(pool).await?;
    let row = client
        .query_opt(sql, &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let me = session.person_unique.as_str();
    if let Some(r) = row.as_ref() {
        for col in cols {
            let actor = r
                .try_get::<_, Option<String>>(*col)
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
                .unwrap_or_default();
            let actor = actor.trim();
            if !actor.is_empty() && actor == me {
                return Ok(());
            }
        }
    }
    if shared::middleware::is_admin(pool, me).await {
        Ok(())
    } else {
        Err(AppError::Forbidden)
    }
}

#[allow(non_snake_case)]
pub async fn work_id_processing(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, title, process, application, work_status, creator, create_time FROM x_work WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    u4_require_actor(
        &pool.0,
        &session,
        &row.get::<_, Option<String>>("creator").unwrap_or_default(),
    )
    .await?;
    client
        .execute(
            "UPDATE x_work SET work_status = $1 WHERE id = $2",
            &[&"processing", &id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(row_to_json(&row))))
}

#[allow(non_snake_case)]
pub async fn work_v2_id_terminate(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_session(session)?;
    let mut client = shared::db::acquire(&pool).await?;
    let tx = client.transaction().await?;
    // 归属门先于状态写：终止是「发起人终止自己的单据」，原实现按 ID 可终止任意 work。
    let locked = tx
        .query_opt(
            "SELECT creator, work_status FROM x_work WHERE id = $1 FOR UPDATE",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let creator: Option<String> = locked
        .as_ref()
        .and_then(|row| row.get::<_, Option<String>>("creator"));
    let work_status: Option<String> = locked
        .as_ref()
        .and_then(|row| row.get::<_, Option<String>>("work_status"));
    u4_require_actor(&pool.0, &session, creator.as_deref().unwrap_or("")).await?;
    // 状态机：终态上再终止会重复写 x_record（副作用翻倍），显式拒绝而不是静默成功。
    work_actions::validate_work_action(
        work_actions::WorkAction::Terminate,
        work_status.as_deref().unwrap_or(""),
    )?;
    tx.execute(
        "UPDATE x_work SET work_status = $1, end_time = NOW() WHERE id = $2",
        &[&"terminated", &id],
    )
    .await
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    // 终止必须连带取消在办任务：否则 x_task 仍是 active/pending，会继续出现在
    // 办理人的「待我处理」里，且 task_complete 只看 task_status 仍可把它办完，
    // 反向把已终止的 work 改回 completed（写读不对称）。
    tx.execute(
        "UPDATE x_task SET task_status = $1, end_time = NOW() \
         WHERE work = $2 AND task_status IN ('active','pending','processing')",
        &[&"cancelled", &id],
    )
    .await
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let id2 = Uuid::new_v4().to_string();
    tx.execute(
            "INSERT INTO x_record (id, work_id, record_type, content, creator, create_time) VALUES ($1, $2, $3, $4, $5, NOW())",
            &[&id2, &id, &"terminate", &"workflow terminated", &session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let row = tx
        .query_opt(
            "SELECT id, title, process, application, work_status, creator, create_time, start_time, end_time FROM x_work WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    tx.commit().await?;
    Ok(Json(ActionResult::success(row_to_json(&row))))
}

#[allow(non_snake_case)]
pub async fn work_v2_id_retract(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_session(session)?;
    // 撤销 = work 置 retracted + 该 work 全部 task 置 cancelled，两写必须原子：
    // 中途失败会留「流程已撤销但任务仍 active 可继续审批」的矛盾态。
    let mut client = shared::db::acquire(&pool).await?;
    let tx = client.transaction().await?;
    let locked = tx
        .query_opt(
            "SELECT creator, work_status FROM x_work WHERE id = $1 FOR UPDATE",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let creator: Option<String> = locked
        .as_ref()
        .and_then(|row| row.get::<_, Option<String>>("creator"));
    let work_status: Option<String> = locked
        .as_ref()
        .and_then(|row| row.get::<_, Option<String>>("work_status"));
    u4_require_actor(&pool.0, &session, creator.as_deref().unwrap_or("")).await?;
    // t431：终态守卫。此前只校会话+归属，对已完成的 work 也会把状态改回 retracted
    // 并把全部 task 置 cancelled，直接破坏已办记录。与 terminate 同一判据来源。
    work_actions::validate_work_action(
        work_actions::WorkAction::Retract,
        work_status.as_deref().unwrap_or(""),
    )?;
    tx.execute(
        "UPDATE x_work SET work_status = $1, end_time = NOW() WHERE id = $2",
        &[&"retracted", &id],
    )
    .await
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    // 只取消在办任务：已完成的历史节点保持 completed，与已办投影一致。
    tx.execute(
        "UPDATE x_task SET task_status = $1, end_time = NOW() \
         WHERE work = $2 AND task_status IN ('active','pending','processing')",
        &[&"cancelled", &id],
    )
    .await
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    tx.execute(
        "INSERT INTO x_record (id, work_id, record_type, content, creator, create_time) \
         VALUES ($1, $2, $3, $4, $5, NOW())",
        &[
            &Uuid::new_v4().to_string(),
            &id,
            &"retract",
            &"workflow retracted",
            &session.person_unique,
        ],
    )
    .await
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    tx.commit().await?;
    let row = client
        .query_opt(
            "SELECT id, title, process, application, work_status, creator, create_time, start_time, end_time FROM x_work WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    Ok(Json(ActionResult::success(row_to_json(&row))))
}

async fn work_v2_id_goback_core(
    pool: Extension<Pool>,
    session: &shared::session::Session,
    id: String,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let mut client = shared::db::acquire(&pool).await?;
    let tx = client.transaction().await?;
    // 归属门进核心：此前两个调用点各自门了，但核心本身无 session，新增调用点
    // 忘门即可回退他人 work。锁行后按 x_work.creator 判归属（空 creator 仅 admin），
    // 与 terminate/retract 的 u4_require_actor 同型。
    let creator: Option<String> = tx
        .query_opt(
            "SELECT creator FROM x_work WHERE id = $1 FOR UPDATE",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .and_then(|row| row.get::<_, Option<String>>("creator"));
    u4_require_actor(&pool.0, session, creator.as_deref().unwrap_or("")).await?;
    tx.execute(
        "UPDATE x_work SET work_status = $1 WHERE id = $2",
        &[&"pending", &id],
    )
    .await
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    tx.execute(
        "UPDATE x_task SET task_status = $1 WHERE work = $2 AND task_status = $3",
        &[&"pending", &id, &"active"],
    )
    .await
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let id2 = Uuid::new_v4().to_string();
    tx.execute(
            "INSERT INTO x_record (id, work_id, record_type, content, creator, create_time) VALUES ($1, $2, $3, $4, $5, NOW())",
            &[&id2, &id, &"goback", &"workflow back to pending", &"system"],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let row = tx
        .query_opt(
            "SELECT id, title, process, application, work_status, creator, create_time, start_time, end_time FROM x_work WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    tx.commit().await?;
    Ok(Json(ActionResult::success(row_to_json(&row))))
}

#[allow(non_snake_case)]
pub async fn work_v2_id_goback(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 归属门在核心内（按 x_work.creator；无会话 401 / 非属主且非 admin 403）。
    let session = u4_session(session)?;
    work_v2_id_goback_core(pool, &session, id).await
}

#[allow(non_snake_case)]
pub async fn work_v2_id_goback_p2(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((_work, id)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_session(session)?;
    work_v2_id_goback_core(pool, &session, id).await
}

/// 退回：回到上一节点重新审批（t474，用户 2026-12-19 拍板）。
///
/// 守卫：work 非终态（work_actions 状态机）；当前节点存在审批中的任务且调用者
/// 是该任务办理人（或 admin）。恢复：上一节点取自已办投影（pp_c_taskcompleted，
/// 排除当前任务）的 xactivityUnique + xperson；当前任务置 returned（保留行与意见），
/// 在上一节点新开 active 任务（原办理人），work 保持 processing，并追加
/// x_record(return)（含退回人/原因/目标节点）。历史审批与意见只增不删。
async fn work_v2_id_rollback_core(
    pool: Extension<Pool>,
    session: &shared::session::Session,
    id: String,
    reason: String,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let mut client = shared::db::acquire(&pool).await?;
    let tx = client.transaction().await?;
    let work = tx
        .query_opt(
            "SELECT id, creator, work_status FROM x_work WHERE id = $1 AND deleted_at IS NULL FOR UPDATE",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    let work_status: String = work
        .get::<_, Option<String>>("work_status")
        .unwrap_or_default();
    // 终态（completed/terminated/retracted/cancelled）一律拒绝：退回会把已结束的
    // 单据重新变成活跃，破坏已办与统计。
    work_actions::validate_work_action(work_actions::WorkAction::Rollback, &work_status)?;

    let cur = tx
        .query_opt(
            "SELECT id, person, title, application_name, activity, activity_token FROM x_task \
             WHERE work = $1 AND deleted_at IS NULL AND task_status IN ('active','processing') \
             ORDER BY start_time DESC NULLS LAST, id DESC LIMIT 1 FOR UPDATE",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or_else(|| AppError::BadRequest("当前没有审批中的任务，无法退回".to_string()))?;
    let cur_id: String = cur.get("id");
    let cur_person: String = cur.get::<_, Option<String>>("person").unwrap_or_default();
    let cur_activity: String = cur.get::<_, Option<String>>("activity").unwrap_or_default();
    let cur_token: String = cur
        .get::<_, Option<String>>("activity_token")
        .unwrap_or_default();
    u4_require_actor(&pool.0, session, &cur_person).await?;

    let correction = cur_token == "oa-approval";
    if cur_token == "oa-revise" {
        return Err(AppError::BadRequest("请补正后重新提交，或撤回申请".into()));
    }
    let (prev_task, prev_person, prev_token, prev_activity) = if correction {
        if reason.is_empty() {
            return Err(AppError::BadRequest("请填写退回原因".into()));
        }
        (
            cur,
            work.get::<_, Option<String>>("creator").unwrap_or_default(),
            "oa-revise".to_string(),
            "补正申请".to_string(),
        )
    } else {
        let prev = tx
            .query_opt(
                "SELECT title, application_name, person, activity_token, activity FROM x_task \
             WHERE work = $1 AND task_status = 'completed' AND deleted_at IS NULL \
             AND activity_token <> $2 AND activity_token <> '' \
             ORDER BY end_time DESC NULLS LAST, create_time DESC, id DESC LIMIT 1",
                &[&id, &cur_token],
            )
            .await?
            .ok_or_else(|| AppError::BadRequest("没有可退回的上一节点".into()))?;
        let person = prev.get::<_, Option<String>>("person").unwrap_or_default();
        let token = prev
            .get::<_, Option<String>>("activity_token")
            .unwrap_or_default();
        let activity = prev
            .get::<_, Option<String>>("activity")
            .unwrap_or_default();
        (prev, person, token, activity)
    };
    if prev_person.trim().is_empty() {
        return Err(AppError::BadRequest("上一节点缺少办理人".into()));
    }
    let prev_title: String = prev_task
        .get::<_, Option<String>>("title")
        .unwrap_or_default();

    tx.execute(
        "UPDATE x_task SET task_status = $1, end_time = NOW() WHERE id = $2",
        &[&"returned", &cur_id],
    )
    .await
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let new_task_id = Uuid::new_v4().to_string();
    let prev_app: Option<String> = prev_task.get::<_, Option<String>>("application_name");
    tx.execute(
        "INSERT INTO x_task (id, title, work, activity, activity_token, person, task_status, start_time, create_time, application_name, next_task_identity, activity_name, process) \
         SELECT $1, $2, id, $4::text, $5, $6, 'active', NOW(), NOW(), $7, $8, $4::text, process FROM x_work WHERE id = $3",
        &[&new_task_id, &prev_title, &id, &prev_activity, &prev_token, &prev_person, &prev_app, &correction.then_some(&cur_person)],
    )
    .await
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    insert_taskcompleted_projection(
        &tx,
        &cur_id,
        &session.person_unique,
        &completed_time_now(),
        "returned",
    )
    .await?;
    let record_id = Uuid::new_v4().to_string();
    let content = serde_json::json!({
        "action": "return",
        "operator": session.person_unique,
        "reason": reason,
        "fromTask": cur_id,
        "fromActivity": cur_activity,
        "fromActivityToken": cur_token,
        "toTask": new_task_id,
        "toActivity": prev_activity,
        "toActivityToken": prev_token,
        "toPerson": prev_person,
    })
    .to_string();
    tx.execute(
        "INSERT INTO x_record (id, work_id, task_id, record_type, content, creator, create_time) \
         VALUES ($1, $2, $3, $4, $5, $6, NOW())",
        &[
            &record_id,
            &id,
            &cur_id,
            &"return",
            &content,
            &session.person_unique,
        ],
    )
    .await
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    tx.commit().await?;
    Ok(Json(ActionResult::success(serde_json::json!({
        "id": id,
        "returned": true,
        "newTaskId": new_task_id,
        "toActivity": prev_activity,
        "toActivityToken": prev_token,
        "toPerson": prev_person,
    }))))
}

#[allow(non_snake_case)]
pub async fn work_v2_id_rollback(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
    body: Option<Json<Value>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_session(session)?;
    let reason = body
        .as_ref()
        .and_then(|Json(v)| v.get("reason"))
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .trim()
        .to_string();
    work_v2_id_rollback_core(pool, &session, id, reason).await
}

#[allow(non_snake_case)]
pub async fn work_v2_id_rollback_p2(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((_work, id)): axum::extract::Path<(String, String)>,
    body: Option<Json<Value>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_session(session)?;
    let reason = body
        .as_ref()
        .and_then(|Json(v)| v.get("reason"))
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .trim()
        .to_string();
    work_v2_id_rollback_core(pool, &session, id, reason).await
}

async fn work_v2_id_add_split_core(
    pool: Extension<Pool>,
    id: String,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let mut client = shared::db::acquire(&pool).await?;
    let tx = client.transaction().await?;
    let row = tx
        .query_opt(
            "SELECT id, title, process, application, work_status, creator FROM x_work WHERE id = $1 FOR UPDATE",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    let title: String = row.get("title");
    let new_id = Uuid::new_v4().to_string();
    tx.execute(
            "INSERT INTO x_work (id, title, process, application, work_status, creator, create_time, start_time) VALUES ($1, $2, $3, $4, $5, $6, NOW(), NOW())",
            &[&new_id, &title, &row.get::<_, String>("process"), &row.get::<_, Option<String>>("application").unwrap_or_default(), &"pending", &row.get::<_, Option<String>>("creator").unwrap_or_default()],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    tx.execute(
            "INSERT INTO x_record (id, work_id, record_type, content, creator, create_time) VALUES ($1, $2, $3, $4, $5, NOW())",
            &[&Uuid::new_v4().to_string(), &id, &"split", &format!("split to {}", new_id), &"system"],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    tx.commit().await?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("splitId".to_string(), Value::String(new_id)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn work_v2_id_add_split(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 与同核 `_p2` 别名同锁：拆分工作按 `x_work.creator` 归属。
    u4_require_work_owner(&pool.0, session, &id).await?;
    work_v2_id_add_split_core(pool, id).await
}

#[allow(non_snake_case)]
pub async fn work_v2_id_add_split_p2(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((_work, id)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 第五十三批：与同核 `_p2` 别名同锁——拆分工作按 `x_work.creator` 归属。
    u4_require_work_owner(&pool.0, session, &id).await?;
    work_v2_id_add_split_core(pool, id).await
}

async fn work_v2_id_reroute_core(
    pool: Extension<Pool>,
    id: String,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let mut client = shared::db::acquire(&pool).await?;
    let tx = client.transaction().await?;
    let locked = tx
        .query_opt(
            "SELECT id, work_status FROM x_work WHERE id = $1 FOR UPDATE",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    let work_status: String = locked
        .get::<_, Option<String>>("work_status")
        .unwrap_or_default();
    if work_actions::is_terminal_work_status(&work_status) {
        tx.rollback().await?;
        return Err(AppError::Forbidden);
    }
    tx.execute(
        "UPDATE x_work SET work_status = $1, end_time = NOW() WHERE id = $2",
        &[&"rerouted", &id],
    )
    .await
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    // 只取消在办任务；已完成节点保留 completed 与已办投影，历史不被改写。
    tx.execute(
        "UPDATE x_task SET task_status = $1, end_time = NOW() \
         WHERE work = $2 AND task_status IN ('active','pending','processing')",
        &[&"cancelled", &id],
    )
    .await
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let row = tx
        .query_opt(
            "SELECT id, title, process, application, work_status, creator, create_time, start_time, end_time FROM x_work WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    tx.commit().await?;
    Ok(Json(ActionResult::success(row_to_json(&row))))
}

#[allow(non_snake_case)]
pub async fn work_v2_id_reroute(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 与同核 `_p2` 别名同锁：改派工作按 `x_work.creator` 归属。
    u4_require_work_owner(&pool.0, session, &id).await?;
    work_v2_id_reroute_core(pool, id).await
}

#[allow(non_snake_case)]
pub async fn work_v2_id_reroute_p2(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((_work, id)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u4_require_work_owner(&pool.0, session, &id).await?;
    work_v2_id_reroute_core(pool, id).await
}

#[allow(non_snake_case)]
pub async fn work_id_draft(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((_s0, id)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t352 IDOR-09：草稿内容按 work 归属门，匿名 401、非发起人 403。
    u4_require_work_owner(&pool, session, &id).await?;
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, work_id, content, creator, create_time FROM x_draft WHERE work_id = $1 AND deleted_at IS NULL LIMIT 1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(r) => Ok(Json(ActionResult::success(row_to_json(&r)))),
        None => Err(AppError::NotFound),
    }
}

async fn work_id_manual_append_identity_core(
    pool: Extension<Pool>,
    id: String,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, title, process, application, work_status, creator FROM x_work WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    Ok(Json(ActionResult::success(row_to_json(&row))))
}

#[allow(non_snake_case)]
pub async fn work_id_manual_append_identity(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    work_id_manual_append_identity_core(pool, id).await
}

#[allow(non_snake_case)]
pub async fn work_id_manual_append_identity_p2(
    pool: Extension<Pool>,
    axum::extract::Path((_work, id)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    work_id_manual_append_identity_core(pool, id).await
}

async fn work_id_projection_core(
    pool: Extension<Pool>,
    id: String,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, work, activity, activity_token, person, task_status FROM x_task WHERE work = $1 AND task_status != $2",
            &[&id, &"completed"],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let list: Vec<Value> = rows.iter().map(row_to_json).collect();
    let total_list = list.len();
    Ok(Json(ActionResult::legacy_success(
        Value::Array(list),
        total_list as i64,
        0,
    )))
}

#[allow(non_snake_case)]
pub async fn work_id_projection(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    work_id_projection_core(pool, id).await
}

#[allow(non_snake_case)]
pub async fn work_id_projection_p2(
    pool: Extension<Pool>,
    axum::extract::Path((_work, id)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    work_id_projection_core(pool, id).await
}

#[allow(non_snake_case)]
pub async fn work_id_series_series_activitytoken_activityToken_processing_signal(
    pool: Extension<Pool>,
    axum::extract::Path((_s0, series, activity_token)): axum::extract::Path<(
        String,
        String,
        String,
    )>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, work, activity, activity_token, person, task_status, start_time FROM x_task WHERE activity_token = $1 AND task_status = $2",
            &[&activity_token, &"processing"],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let list: Vec<Value> = rows.iter().map(row_to_json).collect();
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("series".to_string(), Value::String(series)),
            ("tasks".to_string(), Value::Array(list)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn work_process_processId(
    pool: Extension<Pool>,
    axum::extract::Path((_s0, process_id)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, name, category, version, status, creator, create_time FROM x_process_definition WHERE id = $1",
            &[&process_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    Ok(Json(ActionResult::success(row_to_json(&row))))
}

#[allow(non_snake_case)]
pub async fn work_process_processId_name_name_serial(
    pool: Extension<Pool>,
    axum::extract::Path((_s0, process_id, _name, _s3, _s4)): axum::extract::Path<(
        String,
        String,
        String,
        String,
        String,
    )>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let max_val = client
        .query_opt(
            r"SELECT MAX(CAST(SUBSTRING(name FROM '\d+') AS BIGINT)) AS max_n FROM x_process_definition WHERE id = $1 AND name SIMILAR TO $2 || '\d+'",
            &[&process_id, &_name],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let next = max_val
        .and_then(|r| r.try_get::<_, Option<i64>>("max_n").ok().flatten())
        .unwrap_or(0)
        + 1;
    let serial = format!("{}_{}", _name, next);
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("serial".to_string(), Value::String(serial))]),
    ))))
}

#[allow(non_snake_case)]
pub async fn work_manual_after_processing(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 第五十三批：人工流转后置落 x_record，按 work 发起人校归属。
    u4_require_work_owner(&pool.0, session, &id).await?;
    let mut client = shared::db::acquire(&pool).await?;
    let tx = client.transaction().await?;
    let row = tx
        .query_opt(
            "SELECT id, title, process, application, work_status, creator FROM x_work WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    tx.execute(
            "INSERT INTO x_record (id, work_id, record_type, content, creator, create_time) VALUES ($1, $2, $3, $4, $5, NOW())",
            &[&Uuid::new_v4().to_string(), &id, &"manual", &"manual processing completed", &"system"],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    tx.commit().await?;
    Ok(Json(ActionResult::success(row_to_json(&row))))
}

// ──────────────────────────────────────────────────────────────────────────────
// Task operations
// ──────────────────────────────────────────────────────────────────────────────

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn task_list(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, title, work, activity, person, task_status, start_time::text AS start_time, end_time::text AS end_time \
             FROM x_task ORDER BY start_time DESC NULLS LAST LIMIT 200",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "title".to_string(),
                    Value::String(row.get::<_, Option<String>>("title").unwrap_or_default()),
                ),
                (
                    "work".to_string(),
                    Value::String(row.get::<_, Option<String>>("work").unwrap_or_default()),
                ),
                (
                    "activity".to_string(),
                    Value::String(row.get::<_, Option<String>>("activity").unwrap_or_default()),
                ),
                (
                    "person".to_string(),
                    Value::String(row.get::<_, Option<String>>("person").unwrap_or_default()),
                ),
                (
                    "taskStatus".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("task_status")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "startTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("start_time")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "endTime".to_string(),
                    Value::String(row.get::<_, Option<String>>("end_time").unwrap_or_default()),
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
pub async fn task_id_processing(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 第五十三批：推进待办按 task 负责人 / work 发起人两列 OR 校归属。
    let session = u4_session(session)?;
    u4_require_actors(&pool.0, &session, U4ActorKey::Task, &id).await?;
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, title, work, activity, activity_token, person, task_status, start_time FROM x_task WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    client
        .execute(
            "UPDATE x_task SET task_status = $1 WHERE id = $2",
            &[&"processing", &id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(row_to_json(&row))))
}

#[allow(non_snake_case)]
pub async fn task_id_urge(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_session(session)?;
    u4_require_actors(&pool.0, &session, U4ActorKey::Task, &id).await?;
    let mut client = shared::db::acquire(&pool).await?;
    let tx = client.transaction().await?;
    let row = tx
        .query_opt(
            "SELECT id, title, work, activity, activity_token, person, task_status FROM x_task WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    // t157：催办只留痕，绝不改任务状态。
    // 原实现在事务里 UPDATE x_task SET task_status='urged'，而待办谓词是
    // task_status IN ('active','pending','processing') → 一催办待办就消失，
    // 详情页也因「已催办」不可办理。催办的语义只是「通知办理人尽快处理」，
    // 不得改变任务可办理性；状态痕迹由下面的 x_record 承担。
    // 已结束的任务没有可催办的办理人，显式拒绝且不写 x_record。
    let task_status: String = row
        .get::<_, Option<String>>("task_status")
        .unwrap_or_default();
    let finished_label = match task_status.as_str() {
        "completed" => Some("已完成"),
        "rejected" => Some("已拒绝"),
        "expired" => Some("已过期"),
        "cancelled" | "canceled" => Some("已取消"),
        _ => None,
    };
    if let Some(label) = finished_label {
        tx.commit().await?;
        return Err(AppError::BadRequest(format!(
            "该任务已结束（当前状态：{label}），无需催办"
        )));
    }
    // t148：催办必须能按 work 维度读到 —— 原先只落 task_id、work_id 留 NULL，而审批详情
    // 的「流转记录/工作日志」按 work_id 读 x_record（t140 口径），于是催办永不出现。
    // work 取本任务所属 x_work（上面 SELECT 已取出该列）；work 为空（历史脏行）时允许
    // NULL，不伪造 UUID。creator 记触发催办的会话人，不再硬编码 "system" —— 伪人员在
    // 流转记录里无法归属到任何人，也无法按人过滤。content 文案保持不变。
    let work_id: Option<String> = row
        .get::<_, Option<String>>("work")
        .map(|w| w.trim().to_string())
        .filter(|w| !w.is_empty());
    let id2 = Uuid::new_v4().to_string();
    tx.execute(
            "INSERT INTO x_record (id, work_id, task_id, record_type, content, creator, create_time) VALUES ($1, $2, $3, $4, $5, $6, NOW())",
            &[&id2, &work_id, &id, &"urge", &"task urged", &session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    tx.commit().await?;
    Ok(Json(ActionResult::success(row_to_json(&row))))
}

#[allow(non_snake_case)]
pub async fn task_id_replace(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_session(session)?;
    u4_require_actors(&pool.0, &session, U4ActorKey::Task, &id).await?;
    let mut client = shared::db::acquire(&pool).await?;
    let tx = client.transaction().await?;
    let row = tx
        .query_opt(
            "SELECT id, work, activity, activity_token, person, task_status FROM x_task WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    let work: String = row.get("work");
    // t144：新任务负责人原样继承旧任务 person；旧任务 person 为空（历史脏行 / 引擎早期写空的
    // 任务）时若继续照抄空串，替换后新待办同样谁都看不到 → 回退 work 发起人，再退到会话人。
    let mut person: String = row
        .get::<_, Option<String>>("person")
        .map(|p| p.trim().to_string())
        .filter(|p| !p.is_empty())
        .unwrap_or_default();
    if person.is_empty() {
        person = tx
            .query_opt("SELECT creator FROM x_work WHERE id = $1", &[&work])
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
            .and_then(|r| r.get::<_, Option<String>>("creator"))
            .map(|c| c.trim().to_string())
            .filter(|c| !c.is_empty())
            .unwrap_or_else(|| session.person_unique.clone());
    }
    tx.execute(
        "UPDATE x_task SET task_status = $1 WHERE id = $2",
        &[&"replaced", &id],
    )
    .await
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let new_id = Uuid::new_v4().to_string();
    let app_name = resolve_application_name(&tx, &work).await?;
    tx.execute(
            "INSERT INTO x_task (id, title, work, activity, activity_token, person, application_name, task_status, start_time) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, NOW())",
            &[&new_id, &"Replaced Task", &work, &row.get::<_, String>("activity"), &row.get::<_, String>("activity_token"), &person, &app_name, &"pending"],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    tx.commit().await?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("newId".to_string(), Value::String(new_id)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn task_id_press(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_session(session)?;
    u4_require_actors(&pool.0, &session, U4ActorKey::Task, &id).await?;
    let client = shared::db::acquire(&pool).await?;
    client
        .execute(
            "UPDATE x_task SET task_status = $1 WHERE id = $2",
            &[&"pressed", &id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let row = client
        .query_opt(
            "SELECT id, title, work, activity, activity_token, person, task_status, start_time, end_time FROM x_task WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    Ok(Json(ActionResult::success(row_to_json(&row))))
}

#[allow(non_snake_case)]
pub async fn task_id_pass_expired(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_session(session)?;
    u4_require_actors(&pool.0, &session, U4ActorKey::Task, &id).await?;
    let client = shared::db::acquire(&pool).await?;
    client
        .execute(
            "UPDATE x_task SET task_status = $1 WHERE id = $2",
            &[&"pending", &id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let row = client
        .query_opt(
            "SELECT id, title, work, activity, activity_token, person, task_status, start_time, end_time FROM x_task WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    Ok(Json(ActionResult::success(row_to_json(&row))))
}

#[allow(non_snake_case)]
pub async fn task_id_will(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let row = match u4_task_read_row(&client, &id, &session.person_unique).await? {
        Some(row) => row,
        None => return Err(u4_row_exists_error(&client, "x_task", &id).await),
    };
    Ok(Json(ActionResult::success(row_to_json(&row))))
}

#[allow(non_snake_case)]
pub async fn task_v2_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_session(session)?;
    u4_require_actors(&pool.0, &session, U4ActorKey::Task, &id).await?;
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, title, work, activity, activity_token, person, task_status, start_time, end_time FROM x_task WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    Ok(Json(ActionResult::success(row_to_json(&row))))
}

#[allow(non_snake_case)]
pub async fn task_v2_id_pause(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_session(session)?;
    u4_require_actors(&pool.0, &session, U4ActorKey::Task, &id).await?;
    let client = shared::db::acquire(&pool).await?;
    client
        .execute(
            "UPDATE x_task SET task_status = $1 WHERE id = $2",
            &[&"paused", &id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let row = client
        .query_opt(
            "SELECT id, title, work, activity, activity_token, person, task_status, start_time, end_time FROM x_task WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    Ok(Json(ActionResult::success(row_to_json(&row))))
}

#[allow(non_snake_case)]
pub async fn task_v2_id_reset(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 第五十三批：重置待办按 task 负责人 / work 发起人两列 OR 校归属。
    let session = u4_session(session)?;
    u4_require_actors(&pool.0, &session, U4ActorKey::Task, &id).await?;
    let client = shared::db::acquire(&pool).await?;
    client
        .execute(
            "UPDATE x_task SET task_status = $1, start_time = NULL, end_time = NULL WHERE id = $2",
            &[&"pending", &id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let row = client
        .query_opt(
            "SELECT id, title, work, activity, activity_token, person, task_status, start_time, end_time FROM x_task WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    Ok(Json(ActionResult::success(row_to_json(&row))))
}

#[allow(non_snake_case)]
pub async fn task_v2_id_resume(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_session(session)?;
    u4_require_actors(&pool.0, &session, U4ActorKey::Task, &id).await?;
    let client = shared::db::acquire(&pool).await?;
    client
        .execute(
            "UPDATE x_task SET task_status = $1, start_time = NOW() WHERE id = $2",
            &[&"active", &id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let row = client
        .query_opt(
            "SELECT id, title, work, activity, activity_token, person, task_status, start_time, end_time FROM x_task WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    Ok(Json(ActionResult::success(row_to_json(&row))))
}

#[allow(non_snake_case)]
pub async fn task_v3_id_add(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 第五十三批：给 work 追加任务，按 work 发起人校归属。
    // t144：会话既用于归属判定，也用于 person 兜底，故先取出再 clone 传入（Session: Clone）。
    let session = u4_session(session)?;
    u4_require_work_owner(&pool.0, Some(Extension(session.clone())), &id).await?;
    let mut client = shared::db::acquire(&pool).await?;
    let tx = client.transaction().await?;
    let row = tx
        .query_opt(
            "SELECT id, title, process, application, work_status, creator FROM x_work WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    let new_task_id = Uuid::new_v4().to_string();
    let app_name = resolve_application_name(&tx, &id).await?;
    // t144：追加任务的负责人原写空串（person='' 行只增不减），落 work 发起人，空则会话人。
    let task_person: String = row
        .get::<_, Option<String>>("creator")
        .map(|c| c.trim().to_string())
        .filter(|c| !c.is_empty())
        .unwrap_or_else(|| session.person_unique.clone());
    tx.execute(
            "INSERT INTO x_task (id, title, work, activity, activity_token, person, application_name, task_status, start_time) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, NOW())",
            &[&new_task_id, &row.get::<_, String>("title"), &id, &"default", &"", &task_person, &app_name, &"pending"],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    tx.commit().await?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("workId".to_string(), Value::String(id)),
            ("taskId".to_string(), Value::String(new_task_id)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn task_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_session(session)?;
    u4_require_actors(&pool.0, &session, U4ActorKey::Task, &id).await?;
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, title, work, activity, activity_token, person, task_status, start_time, end_time, due_time FROM x_task WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    // t165：既有 9 键（activity / activity_token / end_time / id / person /
    // start_time / task_status / title / work）的键名与取值逐字保留，另补一个
    // `formData` 键：该任务发起时填写的表单值，来源 `x_data`（scope='work'，
    // bundle = 本任务行的 work 列）。缺行、work 取不到、data 为 NULL、解析失败
    // 或解析结果不是 JSON 对象时一律给空对象 `{}` —— 前端 ApprovalTaskDetail.vue
    // 的 formFields 只认对象，给 null / 字符串都会让「结构化表单」区恒空。
    let mut payload = row_to_json(&row);
    let work = row
        .get::<_, Option<String>>("work")
        .map(|w| w.trim().to_string())
        .filter(|w| !w.is_empty());
    let form_data: Value = match &work {
        Some(bundle) => {
            let raw: Option<String> = client
                .query_opt(
                    "SELECT data::text AS data FROM x_data WHERE scope = 'work' AND bundle = $1 ORDER BY create_time DESC LIMIT 1",
                    &[bundle],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
                .and_then(|r| r.get::<_, Option<String>>("data"));
            match raw.map(|t| serde_json::from_str::<Value>(&t)) {
                Some(Ok(Value::Object(map))) => Value::Object(map),
                // 解析失败 / 非对象（数组、标量）/ 无行 / data 为 NULL → 空对象。
                _ => Value::Object(serde_json::Map::new()),
            }
        }
        // work 为空串或 NULL：不查库，也避免把空串当 bundle 拼进 SQL。
        None => Value::Object(serde_json::Map::new()),
    };
    if let Value::Object(map) = &mut payload {
        // t177：row_to_json 对 NULL 列不插键，而 due_time 键必须恒存在（前端要靠它
        // 区分截止时间与完成时间）：NULL 时补空串。有值时已在 SELECT 里由 row_to_json
        // 按 TIMESTAMP 口径字符串化，不另起第二种格式。
        map.entry("due_time".to_string())
            .or_insert_with(|| Value::String(String::new()));
        map.insert("formData".to_string(), form_data);
    }
    Ok(Json(ActionResult::success(payload)))
}

#[allow(non_snake_case)]
pub async fn taskcompleted_next_task_identity(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, work, activity_token FROM x_task WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    let work: String = row.get("work");
    let activity_token: String = row
        .get::<_, Option<String>>("activity_token")
        .unwrap_or_default();
    let next_row = client
        .query_opt(
            "SELECT id, title, activity, activity_token, person, task_status FROM x_task WHERE work = $1 AND activity_token = $2 AND task_status = $3 LIMIT 1",
            &[&work, &activity_token, &"pending"],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match next_row {
        Some(r) => Ok(Json(ActionResult::success(row_to_json(&r)))),
        None => Err(AppError::NotFound),
    }
}

#[allow(non_snake_case)]
pub async fn taskcompleted_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_session(session)?;
    u4_require_actors(&pool.0, &session, U4ActorKey::WorkCompleted, &id).await?;
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, work_id, completed_time, creator, create_time FROM x_workcompleted WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    Ok(Json(ActionResult::success(row_to_json(&row))))
}

#[allow(non_snake_case)]
pub async fn taskcompleted_id_press_work_work(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((completed_id, work_id, _s2)): axum::extract::Path<(
        String,
        String,
        String,
    )>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 第五十三批：改写完成记录的 work 归属，按 x_workcompleted 发起人 / work 发起人校归属。
    let session = u4_session(session)?;
    u4_require_actors(&pool.0, &session, U4ActorKey::WorkCompleted, &completed_id).await?;
    let mut client = shared::db::acquire(&pool).await?;
    let tx = client.transaction().await?;
    tx.execute(
        "UPDATE x_workcompleted SET work_id = $1 WHERE id = $2",
        &[&work_id, &completed_id],
    )
    .await
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let row = tx
        .query_opt(
            "SELECT id, work_id, completed_time, creator FROM x_workcompleted WHERE id = $1",
            &[&completed_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    tx.commit().await?;
    Ok(Json(ActionResult::success(row_to_json(&row))))
}

// ──────────────────────────────────────────────────────────────────────────────
// Helper operations
// ──────────────────────────────────────────────────────────────────────────────

#[allow(non_snake_case)]
pub async fn snap_upload(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Json(req): Json<serde_json::Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let work_id: String = req
        .get("workId")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    // 第五十三批：上传快照写 x_snap，按 work 发起人校归属。
    u4_require_work_owner(&pool.0, session, &work_id).await?;
    let client = shared::db::acquire(&pool).await?;
    let id = Uuid::new_v4().to_string();
    let snap_type: String = req
        .get("snapType")
        .and_then(|v| v.as_str())
        .unwrap_or("snap")
        .to_string();
    let snap_data = req.get("data").cloned().unwrap_or(serde_json::json!({}));
    client
        .execute(
            "INSERT INTO x_snap (id, work_id, snap_type, snap_data, create_time) VALUES ($1, $2, $3, ($4::text)::jsonb, NOW())",
            &[&id, &work_id, &snap_type, &snap_data.to_string()],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("id".to_string(), Value::String(id))]),
    ))))
}

#[allow(non_snake_case)]
pub async fn snap_work_workId_type_abandoned(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((_s0, work_id, _s2)): axum::extract::Path<(String, String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u4_require_work_owner(&pool.0, session, &work_id).await?;
    let client = shared::db::acquire(&pool).await?;
    let id = Uuid::new_v4().to_string();
    client
        .execute(
            "INSERT INTO x_snap (id, work_id, snap_type, snap_data, create_time) VALUES ($1, $2, $3, ($4::text)::jsonb, NOW())",
            &[&id, &work_id, &"abandoned", &"null"],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("id".to_string(), Value::String(id))]),
    ))))
}

#[allow(non_snake_case)]
pub async fn snap_work_workId_type_snap(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((_s0, work_id, _type)): axum::extract::Path<(String, String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t629（修 t625-1）：snap_data 是 work 内容快照，读口与写口同口径
    // 取会话并按 x_work.creator 校归属；无会话 401 先于任何 SQL。
    u4_require_work_owner(&pool.0, session, &work_id).await?;
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, work_id, snap_type, snap_data, create_time FROM x_snap WHERE work_id = $1 AND snap_type = $2 ORDER BY create_time DESC LIMIT 1",
            &[&work_id, &_type],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(r) => Ok(Json(ActionResult::success(row_to_json(&r)))),
        None => Err(AppError::NotFound),
    }
}

#[allow(non_snake_case)]
pub async fn snap_work_workId_type_suspend(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((_s0, work_id, _s2)): axum::extract::Path<(String, String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u4_require_work_owner(&pool.0, session, &work_id).await?;
    let client = shared::db::acquire(&pool).await?;
    let id = Uuid::new_v4().to_string();
    client
        .execute(
            "INSERT INTO x_snap (id, work_id, snap_type, snap_data, create_time) VALUES ($1, $2, $3, ($4::text)::jsonb, NOW())",
            &[&id, &work_id, &"suspend", &"null"],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("id".to_string(), Value::String(id))]),
    ))))
}

#[allow(non_snake_case)]
pub async fn snap_workcompleted_workCompletedId_type_abandonedworkcompleted(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((work_completed_id, _type)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_session(session)?;
    u4_require_actors(
        &pool.0,
        &session,
        U4ActorKey::WorkCompleted,
        &work_completed_id,
    )
    .await?;
    let mut client = shared::db::acquire(&pool).await?;
    let tx = client.transaction().await?;
    let id = Uuid::new_v4().to_string();
    let work_id_row = tx
        .query_opt(
            "SELECT work_id FROM x_workcompleted WHERE id = $1",
            &[&work_completed_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    let work_id: String = work_id_row.get("work_id");
    tx.execute(
            "INSERT INTO x_snap (id, work_id, snap_type, snap_data, create_time) VALUES ($1, $2, $3, ($4::text)::jsonb, NOW())",
            &[&id, &work_id, &"abandonedworkcompleted", &"null"],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    tx.commit().await?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("id".to_string(), Value::String(id))]),
    ))))
}

#[allow(non_snake_case)]
pub async fn snap_workcompleted_workCompletedId_type_snapworkcompleted(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((work_completed_id, _type)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, work_id, completed_time, creator FROM x_workcompleted WHERE id = $1",
            &[&work_completed_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    let work_id: String = row.get("work_id");
    // t629（修 t625-1）：x_workcompleted 本身只是引用，快照内容归属父 work；
    // 先解析 work_id 再按 x_work.creator 校归属（admin 放行）。
    u4_require_work_owner(&pool.0, session, &work_id).await?;
    let snap_rows = client
        .query(
            "SELECT id, work_id, snap_type, snap_data, create_time FROM x_snap WHERE work_id = $1 AND snap_type = $2 ORDER BY create_time DESC",
            &[&work_id, &_type],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let snaps: Vec<Value> = snap_rows.iter().map(row_to_json).collect();
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("workCompleted".to_string(), row_to_json(&row)),
            ("snaps".to_string(), Value::Array(snaps)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn snap_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_session(session)?;
    u4_require_actors(&pool.0, &session, U4ActorKey::Snap, &id).await?;
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, work_id, snap_type, snap_data, create_time FROM x_snap WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    Ok(Json(ActionResult::success(row_to_json(&row))))
}

#[allow(non_snake_case)]
pub async fn snap_id_restore(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_session(session)?;
    u4_require_actors(&pool.0, &session, U4ActorKey::Snap, &id).await?;
    let mut client = shared::db::acquire(&pool).await?;
    let tx = client.transaction().await?;
    let snap_row = tx
        .query_opt(
            "SELECT id, work_id, snap_type, snap_data::text AS snap_data FROM x_snap WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    let work_id: String = snap_row.get("work_id");
    // snap_data 可空 JSONB（::text 不改变 NULL）：NULL 按空对象降级。
    let snap_data_raw: Option<String> = snap_row.get("snap_data");
    let snap_data: Value = snap_data_raw
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or(serde_json::json!({}));
    tx.execute(
        "UPDATE x_work SET work_status = $1 WHERE id = $2",
        &[&"restored", &work_id],
    )
    .await
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let id2 = Uuid::new_v4().to_string();
    tx.execute(
            "INSERT INTO x_record (id, work_id, record_type, content, creator, create_time) VALUES ($1, $2, $3, $4, $5, NOW())",
            &[&id2, &work_id, &"restore", &format!("restored from snap {}", id), &"system"],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    tx.commit().await?;
    Ok(Json(ActionResult::success(snap_data)))
}

#[allow(non_snake_case)]
pub async fn touch_cleanevent(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let result = client
        .execute("DELETE FROM x_record WHERE record_type = $1 AND create_time < NOW() - INTERVAL '30 days'", &[&"event"])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([(
            "cleaned".to_string(),
            Value::Number(serde_json::Number::from(result as i64)),
        )]),
    ))))
}

#[allow(non_snake_case)]
pub async fn touch_deletedraft(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    client
        .execute(
            "UPDATE x_draft SET deleted_at = NOW() WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let row = client
        .query_opt(
            "SELECT id, work_id, content, creator, create_time FROM x_draft WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    Ok(Json(ActionResult::success(row_to_json(&row))))
}

#[allow(non_snake_case)]
pub async fn touch_handoverjob(
    pool: Extension<Pool>,
    axum::extract::Path((work_id, person)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let id = Uuid::new_v4().to_string();
    client
        .execute(
            "INSERT INTO x_job (id, work_id, person, activity_token, job_status, create_time) VALUES ($1, $2, $3, $4, $5, NOW())",
            &[&id, &work_id, &person, &"handover", &"pending"],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("workId".to_string(), Value::String(work_id)),
            ("person".to_string(), Value::String(person)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn touch_loglongdetained(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT t.id, t.work, t.person, t.task_status, t.start_time FROM x_task t JOIN x_work w ON t.work = w.id WHERE t.task_status = $1 AND t.start_time < NOW() - INTERVAL '24 hours' AND t.end_time IS NULL",
            &[&"active"],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let list: Vec<Value> = rows.iter().map(row_to_json).collect();
    let total_list = list.len();
    Ok(Json(ActionResult::legacy_success(
        Value::Array(list),
        total_list as i64,
        0,
    )))
}

#[allow(non_snake_case)]
pub async fn touch_merge(
    pool: Extension<Pool>,
    axum::extract::Path((id1, id2)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let mut client = shared::db::acquire(&pool).await?;
    let tx = client.transaction().await?;
    let row1 = tx
        .query_opt(
            "SELECT id, title, process, application, work_status FROM x_work WHERE id = $1",
            &[&id1],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    let _row2 = tx
        .query_opt(
            "SELECT id, title, process, application, work_status FROM x_work WHERE id = $2",
            &[&id2],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    tx.execute(
        "UPDATE x_work SET work_status = $1 WHERE id = $2",
        &[&"merged", &id2],
    )
    .await
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let id3 = Uuid::new_v4().to_string();
    tx.execute(
            "INSERT INTO x_workcompleted (id, work_id, completed_time, creator, create_time) VALUES ($1, $2, NOW(), $3, NOW())",
            &[&id3, &id1, &row1.get::<_, String>("creator")],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    tx.commit().await?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("mergedFrom".to_string(), Value::String(id2)),
            ("result".to_string(), row_to_json(&row1)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn touch_mergeitem(
    pool: Extension<Pool>,
    axum::extract::Path((work_id, item_id)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, title, work, activity, activity_token, person FROM x_task WHERE id = $1",
            &[&item_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    client
        .execute(
            "UPDATE x_task SET work = $1 WHERE id = $2",
            &[&work_id, &item_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(row_to_json(&row))))
}

#[allow(non_snake_case)]
pub async fn touch_touchdelay(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let mut client = shared::db::acquire(&pool).await?;
    let tx = client.transaction().await?;
    let row = tx
        .query_opt(
            "SELECT id, title, work, activity, activity_token, person, task_status FROM x_task WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    let work_id: String = row.get("work");
    let id2 = Uuid::new_v4().to_string();
    tx.execute(
            "INSERT INTO x_record (id, work_id, task_id, record_type, content, creator, create_time) VALUES ($1, $2, $3, $4, $5, $6, NOW())",
            &[&id2, &work_id, &id, &"delay", &"task delayed", &"system"],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    tx.commit().await?;
    Ok(Json(ActionResult::success(row_to_json(&row))))
}

#[allow(non_snake_case)]
pub async fn review_create_work(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Json(req): Json<serde_json::Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t227 F1：审批链写是系统级数据，与 u2 的同名活路由同档收 admin
    // （无会话 401、非 admin 403，门在任何 SQL 之前）。此前的死实现在 lib.rs
    // 里不取会话、reviewer 直取请求体，一旦被挂载就是伪造审批人的活口。
    crate::u2::require_admin_opt(&pool.0, session.as_ref().map(|e| &e.0)).await?;
    let client = shared::db::acquire(&pool).await?;
    let id = Uuid::new_v4().to_string();
    let work_id: String = req
        .get("workId")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let reviewer: String = req
        .get("reviewer")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let comment: String = req
        .get("comment")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    client
        .execute(
            "INSERT INTO x_review (id, work_id, reviewer, comment, status, create_time) VALUES ($1, $2, $3, $4, $5, NOW())",
            &[&id, &work_id, &reviewer, &comment, &"pending"],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("workId".to_string(), Value::String(work_id)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn review_create_workcompleted(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Json(req): Json<serde_json::Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    crate::u2::require_admin_opt(&pool.0, session.as_ref().map(|e| &e.0)).await?;
    let client = shared::db::acquire(&pool).await?;
    let id = Uuid::new_v4().to_string();
    let work_completed_id: String = req
        .get("workCompletedId")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let reviewer: String = req
        .get("reviewer")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    client
        .execute(
            "INSERT INTO x_review (id, work_id, reviewer, comment, status, create_time) VALUES ($1, $2, $3, $4, $5, NOW())",
            &[&id, &work_completed_id, &reviewer, &"work completed review", &"pending"],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            (
                "workCompletedId".to_string(),
                Value::String(work_completed_id),
            ),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn review_init_review(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 四轮审计 N-01 收口：review 状态写此前无会话/归属门，任一登录用户可把任意
    // review 置为 initiated（审批链篡改面）。复用 R4-1 的 u4_session/u4_require_actor：
    // 无会话 401；reviewer 非空时须本人或 admin，空的历史行保留仅会话语义。
    let session = u4_session(session)?;
    let mut client = shared::db::acquire(&pool).await?;
    let tx = client.transaction().await?;
    let row = tx
        .query_opt(
            "SELECT id, work_id, reviewer, comment, status, create_time FROM x_review WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    let reviewer = row.get::<_, Option<String>>("reviewer").unwrap_or_default();
    u4_require_actor(&pool.0, &session, &reviewer).await?;
    tx.execute(
        "UPDATE x_review SET status = $1 WHERE id = $2",
        &[&"initiated", &id],
    )
    .await
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    tx.commit().await?;
    Ok(Json(ActionResult::success(row_to_json(&row))))
}

#[allow(non_snake_case)]
pub async fn review_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let row = match u4_owner_read_row(
        &client,
        "SELECT id, work_id, reviewer, comment, status, create_time FROM x_review",
        "reviewer",
        &id,
        &session.person_unique,
    )
    .await?
    {
        Some(row) => row,
        None => return Err(u4_row_exists_error(&client, "x_review", &id).await),
    };
    Ok(Json(ActionResult::success(row_to_json(&row))))
}

#[allow(non_snake_case)]
pub async fn data_job_job(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(params): axum::extract::Path<Vec<String>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let job_id = params.into_iter().next().unwrap_or_default();
    let session = u4_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, work_id, person, activity_token, job_status, create_time FROM x_job WHERE id = $1",
            &[&job_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    let work_id: String = row.get("work_id");
    u4_require_work_read_access(&pool.0, &session, &work_id).await?;
    Ok(Json(ActionResult::success(row_to_json(&row))))
}

#[allow(non_snake_case)]
pub async fn data_job_job_path(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((job_id, _path)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, work_id, person, activity_token, job_status FROM x_job WHERE id = $1",
            &[&job_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    let work_id: String = row.get("work_id");
    u4_require_work_read_access(&pool.0, &session, &work_id).await?;
    let data_row = client
        .query_opt(
            "SELECT id, title, process, application, work_status FROM x_work WHERE id = $1",
            &[&work_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match data_row {
        Some(r) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                ("job".to_string(), row_to_json(&row)),
                ("workData".to_string(), row_to_json(&r)),
            ]),
        )))),
        None => Ok(Json(ActionResult::success(row_to_json(&row)))),
    }
}

#[allow(non_snake_case)]
pub async fn data_work_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_session(session)?;
    u4_require_work_read_access(&pool.0, &session, &id).await?;
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, title, process, application, work_status, creator, create_time, start_time, end_time FROM x_work WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    Ok(Json(ActionResult::success(row_to_json(&row))))
}

#[allow(non_snake_case)]
pub async fn data_work_id_delete(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u4_require_work_owner(&pool.0, session, &id).await?;
    let client = shared::db::acquire(&pool).await?;
    client
        .execute(
            "UPDATE x_work SET deleted_at = NOW() WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let row = client
        .query_opt(
            "SELECT id, title, process, application, work_status, creator, create_time, start_time, end_time FROM x_work WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    Ok(Json(ActionResult::success(row_to_json(&row))))
}

/// `data/delete/{work}/{id}` 双段路由的处理器：owner gate 与软删都取第一段 `work`，
/// `id` 段当前仅保留路由形状（与 surface 的 `data/work/{id}` 单段共用 owner 语义）。
#[allow(non_snake_case)]
pub async fn data_delete_work_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((work, _id)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u4_require_work_owner(&pool.0, session, &work).await?;
    let client = shared::db::acquire(&pool).await?;
    client
        .execute(
            "UPDATE x_work SET deleted_at = NOW() WHERE id = $1 AND deleted_at IS NULL",
            &[&work],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let row = client
        .query_opt(
            "SELECT id, title, process, application, work_status, creator, create_time, start_time, end_time FROM x_work WHERE id = $1",
            &[&work],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    Ok(Json(ActionResult::success(row_to_json(&row))))
}

#[allow(non_snake_case)]
pub async fn data_work_id_path(
    pool: Extension<Pool>,
    axum::extract::Path((id, _path)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    match _path.as_str() {
        "tasks" => {
            let rows = client
                .query(
                    "SELECT id, title, activity, activity_token, person, task_status, start_time, end_time FROM x_task WHERE work = $1",
                    &[&id],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            let list: Vec<Value> = rows.iter().map(row_to_json).collect();
            let total_list = list.len();
            Ok(Json(ActionResult::legacy_success(
                Value::Array(list),
                total_list as i64,
                0,
            )))
        }
        "reviews" => {
            let rows = client
                .query(
                    "SELECT id, work_id, reviewer, comment, status, create_time FROM x_review WHERE work_id = $1 LIMIT 100",
                    &[&id],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            let list: Vec<Value> = rows.iter().map(row_to_json).collect();
            let total_list = list.len();
            Ok(Json(ActionResult::legacy_success(
                Value::Array(list),
                total_list as i64,
                0,
            )))
        }
        "snapshots" => {
            let rows = client
                .query(
                    "SELECT id, work_id, snap_type, snap_data, create_time FROM x_snap WHERE work_id = $1 ORDER BY create_time DESC LIMIT 100",
                    &[&id],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            let list: Vec<Value> = rows.iter().map(row_to_json).collect();
            let total_list = list.len();
            Ok(Json(ActionResult::legacy_success(
                Value::Array(list),
                total_list as i64,
                0,
            )))
        }
        _ => {
            let row = client
                .query_opt(
                    "SELECT id, title, process, application, work_status, creator FROM x_work WHERE id = $1",
                    &[&id],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
                .ok_or(AppError::NotFound)?;
            Ok(Json(ActionResult::success(row_to_json(&row))))
        }
    }
}

#[allow(non_snake_case)]
pub async fn work_list(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Query(params): axum::extract::Query<HashMap<String, String>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_session(session)?;
    let scope_person = if shared::middleware::is_admin(&pool.0, &session.person_unique).await {
        String::new()
    } else {
        session.person_unique.clone()
    };
    let application = params.get("application").map(|s| s.as_str()).unwrap_or("");
    let page: u64 = params.get("page").and_then(|s| s.parse().ok()).unwrap_or(1);
    let size: u64 = params
        .get("size")
        .and_then(|s| s.parse().ok())
        .unwrap_or(20);
    let (size, offset) = shared::response::page_window(page as i64, size as i64)?;

    let client = shared::db::acquire(&pool).await?;
    let count_row = client
        .query_one(
            "SELECT COUNT(*) FROM x_work WHERE deleted_at IS NULL AND ($1 = '' OR application = $1) AND ($2 = '' OR LOWER(TRIM(creator)) = LOWER(TRIM($2)) OR EXISTS(SELECT 1 FROM x_task t WHERE t.work = x_work.id AND t.deleted_at IS NULL AND LOWER(TRIM(t.person)) = LOWER(TRIM($2))))",
            &[&application, &scope_person],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let total: i64 = count_row.get("count");

    let rows = client
        .query(
            "SELECT id, title, process, COALESCE(application, '') as application, work_status, creator, to_char(create_time, 'YYYY-MM-DD HH24:MI:SS') as create_time FROM x_work WHERE deleted_at IS NULL AND ($1 = '' OR application = $1) AND ($4 = '' OR LOWER(TRIM(creator)) = LOWER(TRIM($4)) OR EXISTS(SELECT 1 FROM x_task t WHERE t.work = x_work.id AND t.deleted_at IS NULL AND LOWER(TRIM(t.person)) = LOWER(TRIM($4)))) ORDER BY create_time DESC LIMIT $2 OFFSET $3",
            &[&application, &size, &offset, &scope_person],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("title".to_string(), Value::String(row.get("title"))),
                ("process".to_string(), Value::String(row.get("process"))),
                (
                    "application".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("application")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "workStatus".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("work_status")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "creator".to_string(),
                    Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default()),
                ),
                (
                    "createTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]))
        })
        .collect();

    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        total,
        0,
    )))
}

#[allow(non_snake_case)]
pub async fn process_id_complex(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_session(session)?;
    u4_require_work_read_access(&pool.0, &session, &id).await?;
    let client = shared::db::acquire(&pool).await?;

    let work_row = client
        .query_opt(
            "SELECT id, title, process, application, work_status, creator, create_time FROM x_work WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let work = match work_row {
        Some(r) => r,
        // 资源不存在 → 404（O10：曾手写成 Internal，与同 crate 其他分支口径一致为 NotFound）
        None => return Err(AppError::NotFound),
    };

    let tasks = client
        .query(
            "SELECT id, title, activity, activity_token, person, start_time::text AS start_time, end_time::text AS end_time FROM x_task WHERE work = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let task_list: Vec<Value> = tasks
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "title".to_string(),
                    Value::String(row.get::<_, Option<String>>("title").unwrap_or_default()),
                ),
                (
                    "activity".to_string(),
                    Value::String(row.get::<_, Option<String>>("activity").unwrap_or_default()),
                ),
                (
                    "activityToken".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("activity_token")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "person".to_string(),
                    Value::String(row.get::<_, Option<String>>("person").unwrap_or_default()),
                ),
                (
                    "startTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("start_time")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "endTime".to_string(),
                    Value::String(row.get::<_, Option<String>>("end_time").unwrap_or_default()),
                ),
            ]))
        })
        .collect();

    let reviews = client
        .query(
            "SELECT id, work_id, reviewer, comment, status, create_time FROM x_review WHERE work_id = $1 LIMIT 100",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let review_list: Vec<Value> = reviews.iter().map(row_to_json).collect();

    let snaps = client
        .query(
            "SELECT id, work_id, snap_type, snap_data, create_time FROM x_snap WHERE work_id = $1 ORDER BY create_time DESC LIMIT 100",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let snap_list: Vec<Value> = snaps.iter().map(row_to_json).collect();

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("work".to_string(), row_to_json(&work)),
            ("tasks".to_string(), Value::Array(task_list)),
            ("reviews".to_string(), Value::Array(review_list)),
            ("snaps".to_string(), Value::Array(snap_list)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn data_work_id_path_delete(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((id, _path)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u4_require_work_owner(&pool.0, session, &id).await?;
    let client = shared::db::acquire(&pool).await?;
    match _path.as_str() {
        "tasks" => {
            client
                .execute(
                    "UPDATE x_task SET task_status = $1 WHERE work = $2",
                    &[&"deleted", &id],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
        }
        "reviews" => {
            client
                .execute(
                    "UPDATE x_review SET deleted_at = NOW() WHERE work_id = $1",
                    &[&id],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
        }
        _ => {}
    }
    let row = client
        .query_opt(
            "SELECT id, title, process, application, work_status, creator FROM x_work WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    Ok(Json(ActionResult::success(row_to_json(&row))))
}

#[allow(non_snake_case)]
pub async fn data_workcompleted_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_session(session)?;
    u4_require_actors(&pool.0, &session, U4ActorKey::WorkCompleted, &id).await?;
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, work_id, completed_time, creator, create_time FROM x_workcompleted WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    Ok(Json(ActionResult::success(row_to_json(&row))))
}

#[allow(non_snake_case)]
pub async fn data_workcompleted_id_path(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_session(session)?;
    u4_require_actors(&pool.0, &session, U4ActorKey::WorkCompleted, &id).await?;
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, work_id, completed_time, creator FROM x_workcompleted WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    Ok(Json(ActionResult::success(row_to_json(&row))))
}

#[allow(non_snake_case)]
pub async fn documentversion_work_work(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((work_id, _s1)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t629（修 t625-1）：x_document_version.content 是 work 文档全文；
    // 写口 documentversion_create 已校归属，读口补同口径门（无会话 401）。
    u4_require_work_owner(&pool.0, session, &work_id).await?;
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, work_id, version, content, creator, create_time FROM x_document_version WHERE work_id = $1 ORDER BY version DESC",
            &[&work_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let list: Vec<Value> = rows.iter().map(row_to_json).collect();
    let total_list = list.len();
    Ok(Json(ActionResult::legacy_success(
        Value::Array(list),
        total_list as i64,
        0,
    )))
}

#[allow(non_snake_case)]
pub async fn event_add_update_table(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Json(req): Json<serde_json::Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let record_id: String = req
        .get("recordId")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    // 第五十三批：事件表更新落 x_record（work_id 取 body.recordId），按 work 发起人校归属。
    u4_require_work_owner(&pool.0, session, &record_id).await?;
    let client = shared::db::acquire(&pool).await?;
    let id = Uuid::new_v4().to_string();
    let table: String = req
        .get("table")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let content = req.get("content").cloned().unwrap_or(serde_json::json!({}));
    let type_val: String = req
        .get("type")
        .and_then(|v| v.as_str())
        .unwrap_or("update")
        .to_string();
    client
        .execute(
            "INSERT INTO x_record (id, work_id, record_type, content, creator, create_time) VALUES ($1, $2, $3, $4, $5, NOW())",
            &[&id, &record_id, &type_val, &content.to_string(), &"system"],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("table".to_string(), Value::String(table)),
            ("recordId".to_string(), Value::String(record_id)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn form_suitable_activity_activityId(
    pool: Extension<Pool>,
    axum::extract::Path(activity_id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, title, activity, activity_token, person, task_status FROM x_task WHERE activity = $1 AND task_status != $2",
            &[&activity_id, &"completed"],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let list: Vec<Value> = rows.iter().map(row_to_json).collect();
    let total_list = list.len();
    Ok(Json(ActionResult::legacy_success(
        Value::Array(list),
        total_list as i64,
        0,
    )))
}

#[allow(non_snake_case)]
pub async fn job_v2_job_person_person_view(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((job_id, _s1, person, _s3, _s4)): axum::extract::Path<(
        String,
        String,
        String,
        String,
        String,
    )>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, work_id, person, activity_token, job_status, create_time FROM x_job WHERE id = $1 AND person = $2",
            &[&job_id, &person],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    let work_id: String = row.get("work_id");
    u4_require_work_read_access(&pool.0, &session, &work_id).await?;
    Ok(Json(ActionResult::success(row_to_json(&row))))
}

async fn job_v2_job_projection_core(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    job_id: String,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, work_id, person, activity_token, job_status FROM x_job WHERE id = $1",
            &[&job_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    let work_id: String = row.get("work_id");
    u4_require_work_read_access(&pool.0, &session, &work_id).await?;
    let tasks = client
        .query(
            "SELECT id, title, activity, activity_token, person, task_status FROM x_task WHERE work = $1 AND task_status = $2",
            &[&work_id, &"active"],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let task_list: Vec<Value> = tasks.iter().map(row_to_json).collect();
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("job".to_string(), row_to_json(&row)),
            ("tasks".to_string(), Value::Array(task_list)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn job_v2_job_projection(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(job_id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    job_v2_job_projection_core(pool, session, job_id).await
}

#[allow(non_snake_case)]
pub async fn job_v2_job_projection_p2(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((_job, job_id)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    job_v2_job_projection_core(pool, session, job_id).await
}

#[allow(non_snake_case)]
pub async fn job_job(
    pool: Extension<Pool>,
    axum::extract::Path((_s0, person)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT j.id, j.work_id, j.person, j.activity_token, j.job_status, j.create_time, w.title FROM x_job j JOIN x_work w ON j.work_id = w.id WHERE j.person = $1 AND j.job_status = $2 ORDER BY j.create_time DESC",
            &[&person, &"pending"],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let list: Vec<Value> = rows.iter().map(row_to_json).collect();
    let total_list = list.len();
    Ok(Json(ActionResult::legacy_success(
        Value::Array(list),
        total_list as i64,
        0,
    )))
}

#[allow(non_snake_case)]
pub async fn readcompleted_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let row = match u4_owner_read_row(
        &client,
        "SELECT id, work_id, person, completed_time FROM x_readcompleted",
        "person",
        &id,
        &session.person_unique,
    )
    .await?
    {
        Some(row) => row,
        None => return Err(u4_row_exists_error(&client, "x_readcompleted", &id).await),
    };
    Ok(Json(ActionResult::success(row_to_json(&row))))
}

/// 流转记录（`GET record/{job}/{job}`，PSP-R7 无门读族）。
///
/// **语义判断（不改现状）**：路径里的 `job_id` 在本端点被当作 **`x_record.record_type`**
/// 的过滤值使用（`WHERE record_type = $1`），不是实体 ID，也不是 `x_job` 的主键。
/// 这与 `record/job/{job}/manage` 等按 job 实体取数的端点不同；是否应当改为按 work /
/// 实体 job 取数属行为对齐问题，超出本次「补门」范围，故保留原谓词。
/// 因为它没有可跳转的属主，本端点只能按 `x_record.creator` 这一行级归属收窄：
/// 无会话 401（先于任何 SQL，可离线证）；有会话时本人记录或 admin
/// （与同文件 `record_id` 同口径：`creator` 为空/空白的历史脏行只留给 admin，
/// 不把数据缺陷洗成「人人可读」）。
#[allow(non_snake_case)]
pub async fn record_job_job(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((job_id, _s1)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            &format!(
                "SELECT id, work_id, task_id, record_type, content, creator, create_time FROM x_record \
                  WHERE record_type = $1 \
                    AND (NULLIF(BTRIM(creator), '') = $2 OR {})",
                u4_admin_exists("$2")
            ),
            &[&job_id, &session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let list: Vec<Value> = rows.iter().map(row_to_json).collect();
    let total_list = list.len();
    Ok(Json(ActionResult::legacy_success(
        Value::Array(list),
        total_list as i64,
        0,
    )))
}

/// 流转记录（`POST record/task/processing`）：body 里只有 `taskId`，没有 work。
///
/// 归属：先按 task 取「流程双方」——`x_task.person`（负责人）或 `x_work.creator`
/// （发起人），admin 兜底；复用第十六批的 `u4_task_read_row`，与 task 族 GET 面同口径。
/// 有 task 归属后才查 `x_record`：任一登录用户凭 taskId 就能读到他人审批记录正文
/// （真机 `record/complete/complete` 曾一次返回 718 行）的路径到此为止。
/// 空 `taskId` 无可判归属，维持旧的空列表成功信封（不引入 404 噪点）。
#[allow(non_snake_case)]
pub async fn record_task_processing(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Json(body): axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let task_id = body
        .get("taskId")
        .or_else(|| body.get("id"))
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    if task_id.trim().is_empty() {
        return Ok(Json(ActionResult::legacy_success(
            Value::Array(Vec::new()),
            0,
            0,
        )));
    }
    if u4_task_read_row(&client, &task_id, &session.person_unique)
        .await?
        .is_none()
    {
        return Err(u4_row_exists_error(&client, "x_task", &task_id).await);
    }
    let rows = client
        .query(
            "SELECT id, work_id, task_id, record_type, content, creator, create_time FROM x_record WHERE task_id = $1 AND record_type = $2 ORDER BY create_time DESC",
            &[&task_id, &"processing"],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let list: Vec<Value> = rows.iter().map(row_to_json).collect();
    let total_list = list.len();
    Ok(Json(ActionResult::legacy_success(
        Value::Array(list),
        total_list as i64,
        0,
    )))
}

/// 流转记录（`POST record/processing/{work}`）。
///
/// 归属：work 键沿用 `u4_require_work_owner`（严格校 `x_work.creator`，admin 旁路，
/// 空发起人/无 work 行只允许 admin）——先判 work 归属再读 `x_record`，无会话 401。
/// 不再额外叠 `x_record.creator = 本人`：work 下的 processing 记录本来就由流程双方
/// 各自写入（handler 写、发起人看），按 creator 过滤会把发起人自己的审批轨迹滤掉，
/// 属语义倒退；这里收的是「谁能读这个 work 的记录」，不是「谁写的记录」。
#[allow(non_snake_case)]
pub async fn record_work_processing(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(work_id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u4_require_work_owner(&pool.0, session, &work_id).await?;
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, work_id, task_id, record_type, content, creator, create_time FROM x_record WHERE work_id = $1 AND record_type = $2 ORDER BY create_time DESC",
            &[&work_id, &"processing"],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let list: Vec<Value> = rows.iter().map(row_to_json).collect();
    let total_list = list.len();
    Ok(Json(ActionResult::legacy_success(
        Value::Array(list),
        total_list as i64,
        0,
    )))
}

/// 流转记录（`GET record/terminate/{work}`，GET 上挂的只读族）。
///
/// 归属口径同 `record_work_processing`：`u4_require_work_owner` 校 `x_work.creator`，
/// admin 旁路，无 work 行/空发起人只允许 admin；无会话 401（先于任何 SQL）。
#[allow(non_snake_case)]
pub async fn record_work_terminate(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(work_id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u4_require_work_owner(&pool.0, session, &work_id).await?;
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, work_id, record_type, content, creator, create_time FROM x_record WHERE work_id = $1 AND record_type = $2 ORDER BY create_time DESC",
            &[&work_id, &"terminate"],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let list: Vec<Value> = rows.iter().map(row_to_json).collect();
    let total_list = list.len();
    Ok(Json(ActionResult::legacy_success(
        Value::Array(list),
        total_list as i64,
        0,
    )))
}

#[allow(non_snake_case)]
pub async fn record_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let row = match u4_owner_read_row(
        &client,
        "SELECT id, work_id, task_id, record_type, content, creator, create_time FROM x_record",
        "creator",
        &id,
        &session.person_unique,
    )
    .await?
    {
        Some(row) => row,
        None => return Err(u4_row_exists_error(&client, "x_record", &id).await),
    };
    Ok(Json(ActionResult::success(row_to_json(&row))))
}

async fn service_work_id_touch_core(
    pool: Extension<Pool>,
    id: String,
    session: &shared::session::Session,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, title, process, application, work_status, creator, create_time FROM x_work WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    // 四轮 R4-2 追加：两把 touch 注册在 PUT/POST 上但原先不取会话，
    // 任一有效会话按 work ID 就能往别人的 work 插 x_record 留痕（审计流水污染），
    // 且留痕 creator 硬写 "system"。按 work 发起人校归属，留痕写真实操作人。
    let creator: String = row.get::<_, Option<String>>("creator").unwrap_or_default();
    u4_require_actor(&pool.0, session, &creator).await?;
    let id2 = Uuid::new_v4().to_string();
    client
        .execute(
            "INSERT INTO x_record (id, work_id, record_type, content, creator, create_time) VALUES ($1, $2, $3, $4, $5, NOW())",
            &[&id2, &id, &"touch", &"work touched", &session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(row_to_json(&row))))
}

#[allow(non_snake_case)]
pub async fn service_work_id_touch(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_session(session)?;
    service_work_id_touch_core(pool, id, &session).await
}

#[allow(non_snake_case)]
pub async fn service_work_id_touch_p2(
    pool: Extension<Pool>,
    axum::extract::Path((_work, id)): axum::extract::Path<(String, String)>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_session(session)?;
    service_work_id_touch_core(pool, id, &session).await
}

#[allow(non_snake_case)]
pub async fn attachment_copy_work_workId(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((source_id, work_id)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 第五十三批：复制是往目标 work 写，按目标 work 发起人校归属。
    u4_require_work_owner(&pool.0, session, &work_id).await?;
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, work_id, name, content, creator FROM x_attachment WHERE id = $1",
            &[&source_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    let new_id = Uuid::new_v4().to_string();
    let name: String = row.get::<_, Option<String>>("name").unwrap_or_default();
    let content: String = row.get::<_, Option<String>>("content").unwrap_or_default();
    let creator: String = row.get::<_, Option<String>>("creator").unwrap_or_default();
    client
        .execute(
            "INSERT INTO x_attachment (id, work_id, workcompleted_id, name, content, creator, create_time) VALUES ($1, $2, NULL, $3, $4, $5, NOW())",
            &[&new_id, &work_id, &name, &content, &creator],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(new_id)),
            ("workId".to_string(), Value::String(work_id)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn attachment_copy_workcompleted_workCompletedId(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(work_completed_id): axum::extract::Path<String>,
    axum::extract::Json(body): axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 第五十三批：复制是往目标 workcompleted 写，按完成记录发起人 / work 发起人校归属。
    let session = u4_session(session)?;
    u4_require_actors(
        &pool.0,
        &session,
        U4ActorKey::WorkCompleted,
        &work_completed_id,
    )
    .await?;
    let client = shared::db::acquire(&pool).await?;
    let source_id = body
        .get("id")
        .or_else(|| body.get("attachmentId"))
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    let row = client
        .query_opt(
            "SELECT id, name, content, creator FROM x_attachment WHERE id = $1",
            &[&source_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let row = match row {
        Some(r) => r,
        None => return Ok(Json(ActionResult::error("source attachment not found"))),
    };
    let new_id = Uuid::new_v4().to_string();
    let name: String = row.get::<_, Option<String>>("name").unwrap_or_default();
    let content: String = row.get::<_, Option<String>>("content").unwrap_or_default();
    let creator: String = row.get::<_, Option<String>>("creator").unwrap_or_default();
    client
        .execute(
            "INSERT INTO x_attachment (id, work_id, workcompleted_id, name, content, creator, create_time) VALUES ($1, NULL, $2, $3, $4, $5, NOW())",
            &[&new_id, &work_completed_id, &name, &content, &creator],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(new_id)),
            (
                "workCompletedId".to_string(),
                Value::String(work_completed_id),
            ),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn attachment_edit_id_text(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let row = match u4_attachment_read_row(&client, &id, &session.person_unique).await? {
        Some(row) => row,
        None => return Err(u4_row_exists_error(&client, "x_attachment", &id).await),
    };
    Ok(Json(ActionResult::success(row_to_json(&row))))
}

#[allow(non_snake_case)]
pub async fn attachment_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let row = match u4_attachment_read_row(&client, &id, &session.person_unique).await? {
        Some(row) => row,
        None => return Err(u4_row_exists_error(&client, "x_attachment", &id).await),
    };
    Ok(Json(ActionResult::success(row_to_json(&row))))
}

#[allow(non_snake_case)]
pub async fn attachment_id_work_workId(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((_s0, _s1, work_id)): axum::extract::Path<(String, String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t352 IDOR-07：附件内容（含 content）按 work 归属门，匿名 401、非发起人 403。
    u4_require_work_owner(&pool, session, &work_id).await?;
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, work_id, name, content, creator, create_time FROM x_attachment WHERE work_id = $1 LIMIT 100",
            &[&work_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let list: Vec<Value> = rows.iter().map(row_to_json).collect();
    let total_list = list.len();
    Ok(Json(ActionResult::legacy_success(
        Value::Array(list),
        total_list as i64,
        0,
    )))
}

#[allow(non_snake_case)]
pub async fn attachment_id_workcompleted_workCompletedId(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((_id, work_completed_id)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t352 IDOR-08：附件内容按所属 work 归属门，匿名 401、非发起人 403。
    u4_require_workcompleted_read(&pool, session, &work_completed_id).await?;
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, workcompleted_id, name, content, creator, create_time FROM x_attachment WHERE workcompleted_id = $1 LIMIT 100",
            &[&work_completed_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let list: Vec<Value> = rows.iter().map(row_to_json).collect();
    let total_list = list.len();
    Ok(Json(ActionResult::legacy_success(
        Value::Array(list),
        total_list as i64,
        0,
    )))
}

#[allow(non_snake_case)]
pub async fn applicationdict_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let row = match u4_owner_read_row(
        &client,
        "SELECT id, name, category, version, status, creator, create_time FROM x_process_definition",
        "creator",
        &id,
        &session.person_unique,
    )
    .await?
    {
        Some(row) => row,
        None => return Err(u4_row_exists_error(&client, "x_process_definition", &id).await),
    };
    Ok(Json(ActionResult::success(row_to_json(&row))))
}

#[allow(non_snake_case)]
pub async fn applicationdict_id_path0_data(
    pool: Extension<Pool>,
    axum::extract::Path((id, _path)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, name, category, version, status FROM x_process_definition WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    match _path.as_str() {
        "activities" => {
            let rows = client
                .query(
                    "SELECT id, title, activity, activity_token, person, task_status FROM x_task WHERE work = $1",
                    &[&id],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            let list: Vec<Value> = rows.iter().map(row_to_json).collect();
            Ok(Json(ActionResult::success(Value::Object(
                serde_json::Map::from_iter([
                    ("activity".to_string(), row_to_json(&row)),
                    ("tasks".to_string(), Value::Array(list)),
                ]),
            ))))
        }
        _ => Ok(Json(ActionResult::success(row_to_json(&row)))),
    }
}

#[allow(non_snake_case)]
pub async fn applicationdict_id_path0_path1_data(
    pool: Extension<Pool>,
    axum::extract::Path((id, _p1, _p2)): axum::extract::Path<(String, String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_one(
            "SELECT id, title, work, activity, activity_token, person, task_status FROM x_task WHERE work = $1 AND activity = $2",
            &[&id, &_p1],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(row_to_json(&row))))
}

#[allow(non_snake_case)]
pub async fn applicationdict_id_path0_path1_path2_data(
    pool: Extension<Pool>,
    axum::extract::Path((_id, _p1, _p2, _p3)): axum::extract::Path<(
        String,
        String,
        String,
        String,
    )>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, title, activity, activity_token, person, task_status FROM x_task WHERE activity = $1 AND task_status = $2",
            &[&_p1, &_p2],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let list: Vec<Value> = rows.iter().map(row_to_json).collect();
    let total_list = list.len();
    Ok(Json(ActionResult::legacy_success(
        Value::Array(list),
        total_list as i64,
        0,
    )))
}

#[allow(non_snake_case)]
pub async fn applicationdict_id_path0_path1_path2_path3_data(
    pool: Extension<Pool>,
    axum::extract::Path((id, _p1, _p2, _p3, _p4)): axum::extract::Path<(
        String,
        String,
        String,
        String,
        String,
    )>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, work, activity, activity_token, person, task_status FROM x_task WHERE work = $1 AND activity = $2 AND task_status = $3",
            &[&id, &_p1, &_p2],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let list: Vec<Value> = rows.iter().map(row_to_json).collect();
    let total_list = list.len();
    Ok(Json(ActionResult::legacy_success(
        Value::Array(list),
        total_list as i64,
        0,
    )))
}

#[allow(non_snake_case)]
pub async fn applicationdict_id_path0_path1_path2_path3_path4_data(
    pool: Extension<Pool>,
    axum::extract::Path((id, _p1, _p2, _p3, _p4, _p5)): axum::extract::Path<(
        String,
        String,
        String,
        String,
        String,
        String,
    )>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_one(
            "SELECT id, work, activity, activity_token, person, task_status FROM x_task WHERE work = $1 AND activity = $2 AND activity_token = $3",
            &[&id, &_p1, &_p2],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(row_to_json(&row))))
}

#[allow(non_snake_case)]
pub async fn applicationdict_id_path0_path1_path2_path3_path4_path5_data(
    pool: Extension<Pool>,
    axum::extract::Path((_id, _p1, _p2, _p3, _p4, _p5, _p6)): axum::extract::Path<(
        String,
        String,
        String,
        String,
        String,
        String,
        String,
    )>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, title, process, application, work_status FROM x_work WHERE application = $1 AND work_status = $2 ORDER BY create_time DESC LIMIT 10",
            &[&_p1, &_p2],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let list: Vec<Value> = rows.iter().map(row_to_json).collect();
    let total_list = list.len();
    Ok(Json(ActionResult::legacy_success(
        Value::Array(list),
        total_list as i64,
        0,
    )))
}

#[allow(non_snake_case)]
pub async fn applicationdict_id_path0_path1_path2_path3_path4_path5_path6_data(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, title, process, application, work_status FROM x_work WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    Ok(Json(ActionResult::success(row_to_json(&row))))
}

#[allow(non_snake_case)]
pub async fn applicationdict_id_path0_path1_path2_path3_path4_path5_path6_path7_data(
    pool: Extension<Pool>,
    axum::extract::Path((_id, _p1, _p2, _p3, _p4, _p5, _p6, _p7, _p8)): axum::extract::Path<(
        String,
        String,
        String,
        String,
        String,
        String,
        String,
        String,
        String,
    )>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, title, process, application, work_status FROM x_work WHERE work_status = $1 ORDER BY create_time DESC",
            &[&_p1],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let list: Vec<Value> = rows.iter().map(row_to_json).collect();
    let total_list = list.len();
    Ok(Json(ActionResult::legacy_success(
        Value::Array(list),
        total_list as i64,
        0,
    )))
}

#[allow(non_snake_case)]
pub async fn workcompleted_process_processFlag(
    pool: Extension<Pool>,
    axum::extract::Path(process_id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT wc.id, wc.work_id, wc.completed_time, wc.creator, w.title, w.process FROM x_workcompleted wc JOIN x_work w ON wc.work_id = w.id WHERE w.process = $1 ORDER BY wc.completed_time DESC",
            &[&process_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let list: Vec<Value> = rows.iter().map(row_to_json).collect();
    let total_list = list.len();
    Ok(Json(ActionResult::legacy_success(
        Value::Array(list),
        total_list as i64,
        0,
    )))
}

#[allow(non_snake_case)]
pub async fn workcompleted_shift_time(
    pool: Extension<Pool>,
    axum::extract::Path((id, _time)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    client
        .execute(
            "UPDATE x_workcompleted SET completed_time = $1 WHERE id = $2",
            &[&_time, &id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let row = client
        .query_opt(
            "SELECT id, work_id, completed_time, creator FROM x_workcompleted WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    Ok(Json(ActionResult::success(row_to_json(&row))))
}

#[allow(non_snake_case)]
pub async fn workcompleted_flag_merge(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id1): axum::extract::Path<String>,
    axum::extract::Json(body): axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 第五十三批：合并会 UPDATE 源 + DELETE 目标（破坏性），两侧完成记录都要校归属。
    let session = u4_session(session)?;
    let id2 = body
        .get("targetId")
        .or_else(|| body.get("id"))
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    u4_require_actors(&pool.0, &session, U4ActorKey::WorkCompleted, &id1).await?;
    if !id2.is_empty() {
        u4_require_actors(&pool.0, &session, U4ActorKey::WorkCompleted, &id2).await?;
    }
    // t625：UPDATE + DELETE 必须同事务，否则取消/第二步失败会留下「已合并但未删除」的重复已办行。
    let mut client = shared::db::acquire(&pool).await?;
    let tx = client.transaction().await?;
    let row1 = match tx
        .query_opt(
            "SELECT id, work_id, completed_time, creator FROM x_workcompleted WHERE id = $1",
            &[&id1],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
    {
        Some(r) => r,
        None => return Ok(Json(ActionResult::error("workcompleted not found"))),
    };
    if id2.is_empty() {
        return Ok(Json(ActionResult::error(
            "target workcompleted id required",
        )));
    }
    tx.execute(
        "UPDATE x_workcompleted SET work_id = $1 WHERE id = $2",
        &[&row1.get::<_, String>("work_id"), &id2],
    )
    .await
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    tx.execute("DELETE FROM x_workcompleted WHERE id = $1", &[&id2])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    tx.commit().await?;
    Ok(Json(ActionResult::success(row_to_json(&row1))))
}

#[allow(non_snake_case)]
pub async fn workcompleted_flag_rollback(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_session(session)?;
    u4_require_actors(&pool.0, &session, U4ActorKey::WorkCompleted, &id).await?;
    let mut client = shared::db::acquire(&pool).await?;
    // 回滚=原子地「x_work 恢复 pending」+「删除完成记录」，二写须同事务：否则中途失败
    // 会留下 work 既 pending 又仍存在完成记录的自相矛盾态（孪生 wc_rollback_flag 已事务化）。
    let tx = client.transaction().await?;
    let row = tx
        .query_opt(
            "SELECT id, work_id, completed_time, creator FROM x_workcompleted WHERE id = $1 FOR UPDATE",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    let work_id: String = row.get("work_id");
    tx.execute(
        "UPDATE x_work SET work_status = $1 WHERE id = $2",
        &[&"pending", &work_id],
    )
    .await
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    tx.execute("DELETE FROM x_workcompleted WHERE id = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    tx.commit().await?;

    // 回滚提交后再读快照（复用同一 client，无需再取连接）。
    let snap_row = client
        .query_opt(
            "SELECT id, snap_data::text AS snap_data FROM x_snap WHERE work_id = $1 ORDER BY create_time DESC LIMIT 1",
            &[&work_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match snap_row {
        Some(s) => {
            // snap_data 可空 JSONB（::text 不改变 NULL）：NULL 按空对象降级。
            let raw: Option<String> = s.get("snap_data");
            let v: Value = raw
                .and_then(|raw| serde_json::from_str(&raw).ok())
                .unwrap_or(serde_json::json!({}));
            Ok(Json(ActionResult::success(v)))
        }
        None => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([("workId".to_string(), Value::String(work_id))]),
        )))),
    }
}

#[allow(non_snake_case)]
pub async fn work_v3_retract(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_session(session)?;
    let mut client = shared::db::acquire(&pool).await?;
    let tx = client.transaction().await?;
    let row = tx
        .query_opt(
            "SELECT id, title, process, application, work_status, creator FROM x_work WHERE id = $1 FOR UPDATE",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    u4_require_actor(
        &pool.0,
        &session,
        &row.get::<_, Option<String>>("creator").unwrap_or_default(),
    )
    .await?;
    let work_status: String = row
        .get::<_, Option<String>>("work_status")
        .unwrap_or_default();
    // 同 work_v2_id_retract：终态守卫 + 状态对写原子化，防「已撤销但任务仍 active」。
    work_actions::validate_work_action(work_actions::WorkAction::Retract, &work_status)?;
    tx.execute(
        "UPDATE x_work SET work_status = $1, end_time = NOW() WHERE id = $2",
        &[&"retracted", &id],
    )
    .await
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    tx.execute(
        "UPDATE x_task SET task_status = $1, end_time = NOW() \
         WHERE work = $2 AND task_status IN ('active','pending','processing')",
        &[&"cancelled", &id],
    )
    .await
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    tx.execute(
        "INSERT INTO x_record (id, work_id, record_type, content, creator, create_time) \
         VALUES ($1, $2, $3, $4, $5, NOW())",
        &[
            &Uuid::new_v4().to_string(),
            &id,
            &"retract",
            &"workflow retracted",
            &session.person_unique,
        ],
    )
    .await
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    tx.commit().await?;
    Ok(Json(ActionResult::success(row_to_json(&row))))
}

// ──────────────────────────────────────────────────────────────────────────────
// Workflow execution semantics
// ──────────────────────────────────────────────────────────────────────────────

#[allow(non_snake_case)]
pub async fn work_start(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_session(session)?;
    let mut client = shared::db::acquire(&pool).await?;
    let tx = client.transaction().await?;
    let row = tx
        .query_opt(
            "SELECT id, title, process, application, work_status, creator FROM x_work WHERE id = $1 FOR UPDATE",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    u4_require_actor(
        &pool.0,
        &session,
        &row.get::<_, Option<String>>("creator").unwrap_or_default(),
    )
    .await?;
    let status: String = row
        .get::<_, Option<String>>("work_status")
        .unwrap_or_default();
    if status != "pending" {
        tx.commit().await?;
        return Err(AppError::BadRequest(format!(
            "work status is {}，无法启动",
            status
        )));
    }
    tx.execute(
        "UPDATE x_work SET work_status = $1, start_time = NOW() WHERE id = $2",
        &[&"processing", &id],
    )
    .await
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let task_id = Uuid::new_v4().to_string();
    let app_name = resolve_application_name(&tx, &id).await?;
    tx.execute(
            "INSERT INTO x_task (id, title, work, activity, activity_token, person, application_name, task_status, start_time) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, NOW())",
            &[&task_id, &"Start Event", &id, &"start", &"", &"system", &app_name, &"active"],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    tx.commit().await?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("taskId".to_string(), Value::String(task_id)),
            (
                "status".to_string(),
                Value::String("processing".to_string()),
            ),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn work_complete(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_session(session)?;
    let mut client = shared::db::acquire(&pool).await?;
    let tx = client.transaction().await?;
    let row = tx
        .query_opt(
            "SELECT id, title, process, application, work_status, creator FROM x_work WHERE id = $1 FOR UPDATE",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    u4_require_actor(
        &pool.0,
        &session,
        &row.get::<_, Option<String>>("creator").unwrap_or_default(),
    )
    .await?;
    let status: String = row
        .get::<_, Option<String>>("work_status")
        .unwrap_or_default();
    if status != "processing" {
        tx.commit().await?;
        return Err(AppError::BadRequest(format!(
            "work status is {}，无法完成归档",
            status
        )));
    }
    tx.execute(
        "UPDATE x_work SET work_status = $1, end_time = NOW() WHERE id = $2",
        &[&"completed", &id],
    )
    .await
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    // t113：归档前先取「仍未完成」的任务 id（判据与下面那条批量 UPDATE 完全一致：
    // `task_status != 'completed'`），逐条在同一事务内补写已办投影，最后才批量置完成。
    // 顺序不能反：先 UPDATE 再查会查不到任何行 —— 「已办」仍为空；反过来先查后改，
    // 重复调用时第二次查不到未完成任务，也不会给同一任务插第二行。
    // t140 ②：FOR UPDATE。此前这里不加锁，work_complete 与同 work 的 task_complete
    // 并发时，后者已插入同一任务的已办投影但尚未提交，前者仍把它当「未完成」再插一行。
    // 行锁让后者先完成，EvalPlanQual 重估后该任务被排除，不会重复投影。
    let pending_task_ids: Vec<String> = tx
        .query(
            "SELECT id FROM x_task WHERE work = $1 AND task_status IN ('active','pending','processing') AND deleted_at IS NULL FOR UPDATE",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .iter()
        .map(|r| r.get::<_, String>("id"))
        .collect();
    let completed_time = completed_time_now();
    for pending_id in &pending_task_ids {
        insert_taskcompleted_projection(
            &tx,
            pending_id,
            &session.person_unique,
            &completed_time,
            "completed",
        )
        .await?;
    }
    tx.execute(
        "UPDATE x_task SET task_status = 'completed', end_time = NOW() WHERE id = ANY($1)",
        &[&pending_task_ids],
    )
    .await
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let completed_id = Uuid::new_v4().to_string();
    tx.execute(
            "INSERT INTO x_workcompleted (id, work_id, completed_time, creator, create_time) VALUES ($1, $2, NOW(), $3, NOW())",
            &[&completed_id, &id, &row.get::<_, String>("creator")],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    tx.commit().await?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("workCompletedId".to_string(), Value::String(completed_id)),
            ("status".to_string(), Value::String("completed".to_string())),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn task_claim(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_session(session)?;
    let mut client = shared::db::acquire(&pool).await?;
    let tx = client.transaction().await?;
    let row = tx
        .query_opt(
            "SELECT id, title, work, activity, activity_token, person, task_status FROM x_task WHERE id = $1 FOR UPDATE",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    u4_require_actor(
        &pool.0,
        &session,
        &row.get::<_, Option<String>>("person").unwrap_or_default(),
    )
    .await?;
    let task_status: String = row
        .get::<_, Option<String>>("task_status")
        .unwrap_or_default();
    if task_status != "pending" {
        tx.commit().await?;
        return Err(AppError::BadRequest(format!(
            "task status is {}，无法认领",
            task_status
        )));
    }
    tx.execute(
        "UPDATE x_task SET task_status = $1, start_time = NOW() WHERE id = $2",
        &[&"active", &id],
    )
    .await
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let id2 = Uuid::new_v4().to_string();
    let work_id: String = row.get("work");
    tx.execute(
            "INSERT INTO x_record (id, work_id, task_id, record_type, content, creator, create_time) VALUES ($1, $2, $3, $4, $5, $6, NOW())",
            &[&id2, &work_id, &id, &"claim", &"task claimed", &session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    tx.commit().await?;
    let row = client
        .query_opt(
            "SELECT id, title, work, activity, activity_token, person, task_status, start_time, end_time FROM x_task WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    Ok(Json(ActionResult::success(row_to_json(&row))))
}

/// 从「任务办理」请求体中提取处理意见，并确定流程记录的操作人。
///
/// - `content`：`body.opinion` 非空时用它；否则回退到 `fallback`
///   （保证"无 body"的既有调用方文案不变）。
/// - `creator`：取任务负责人（服务端事实，**不信任客户端传值**）；为空时回退 `"system"`。
fn completion_record_fields(
    body: Option<&Value>,
    task_person: &str,
    fallback: &str,
) -> (String, String) {
    let opinion = body
        .and_then(|v| v.get("opinion"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim();
    let content = if opinion.is_empty() {
        fallback.to_string()
    } else {
        opinion.to_string()
    };
    let creator = if task_person.trim().is_empty() {
        "system".to_string()
    } else {
        task_person.to_string()
    };
    (content, creator)
}

async fn lock_open_work(
    tx: &deadpool_postgres::Transaction<'_>,
    task_id: &str,
) -> Result<(), AppError> {
    let work = tx
        .query_opt(
            "SELECT work_status FROM x_work WHERE deleted_at IS NULL AND id = \
         (SELECT work FROM x_task WHERE id = $1 AND deleted_at IS NULL) FOR UPDATE",
            &[&task_id],
        )
        .await?
        .ok_or(AppError::NotFound)?;
    let status = work
        .get::<_, Option<String>>("work_status")
        .unwrap_or_default();
    if work_actions::is_terminal_work_status(&status) {
        return Err(AppError::BadRequest("流程已结束，不能继续办理".into()));
    }
    Ok(())
}

async fn apply_form_patch(
    tx: &deadpool_postgres::Transaction<'_>,
    work: &str,
    body: Option<&Value>,
) -> Result<(), AppError> {
    let Some(patch) = body.and_then(|body| body.get("formPatch")) else {
        return Ok(());
    };
    if !patch.is_object() {
        return Err(AppError::BadRequest("表单修改必须是对象".into()));
    }
    let written = tx
        .execute(
            "UPDATE x_data SET data = data || $2::jsonb, update_time = NOW() \
         WHERE scope = 'work' AND bundle = $1 AND jsonb_typeof(data) = 'object'",
            &[&work, &patch],
        )
        .await?;
    if written != 1 {
        return Err(AppError::BadRequest("原表单不可用，未提交审批".into()));
    }
    Ok(())
}

#[allow(non_snake_case)]
pub async fn task_complete(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
    body: Option<Json<Value>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_session(session)?;
    let mut client = shared::db::acquire(&pool).await?;
    let tx = client.transaction().await?;
    lock_open_work(&tx, &id).await?;
    let row = tx
        .query_opt(
            "SELECT id, title, work, activity, activity_token, person, task_status, next_task_identity FROM x_task WHERE id = $1 AND deleted_at IS NULL FOR UPDATE",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    u4_require_actor(
        &pool.0,
        &session,
        &row.get::<_, Option<String>>("person").unwrap_or_default(),
    )
    .await?;
    let task_status: String = row
        .get::<_, Option<String>>("task_status")
        .unwrap_or_default();
    if task_status != "active" && task_status != "processing" {
        tx.commit().await?;
        return Err(AppError::BadRequest(format!(
            "task status is {}，无法完成",
            task_status
        )));
    }
    tx.execute(
        "UPDATE x_task SET task_status = $1, end_time = NOW() WHERE id = $2",
        &[&"completed", &id],
    )
    .await
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let work_id: String = row.get("work");
    // activity_token 可空 VARCHAR：非 Option 解码遇 NULL 会 panic，NULL 按空串。
    let activity_token: String = row
        .get::<_, Option<String>>("activity_token")
        .unwrap_or_default();
    // 处理意见与操作人：此前本 handler 完全忽略请求体，导致桌面端/移动端填写的
    // 处理意见从未落库、creator 恒为 "system"（见 docs/plans/2026-09-20-001 §6.3 A 类）。
    // 现按 body 可选读取：无 body 时保持原有默认文案，不破坏既有调用方。
    let task_person = row.get::<_, Option<String>>("person").unwrap_or_default();
    let payload = body.as_ref().map(|Json(v)| v);
    apply_form_patch(&tx, &work_id, payload).await?;
    let revised = activity_token == "oa-revise";
    let (content, creator) = completion_record_fields(
        payload,
        &session.person_unique,
        if revised { "已补正" } else { "同意" },
    );
    let id2 = Uuid::new_v4().to_string();
    tx.execute(
            "INSERT INTO x_record (id, work_id, task_id, record_type, content, creator, create_time) VALUES ($1, $2, $3, $4, $5, $6, NOW())",
            &[&id2, &work_id, &id, &if revised { "resubmit" } else { "complete" }, &content, &creator],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    // R314 D1 + t113：已办投影统一走 insert_taskcompleted_projection（同一事务内补写），
    // 三条完成路径共用一份列映射；xapplicationName / xprocessName 由 helper 解析成可读名，
    // xperson 存任务负责人，xcreatorPerson 用会话操作人（真实审批人，与 x_record.creator 同口径）。
    let completed_time = completed_time_now();
    insert_taskcompleted_projection(
        &tx,
        &id,
        &session.person_unique,
        &completed_time,
        "completed",
    )
    .await?;
    if revised {
        let reviewer = row
            .get::<_, Option<String>>("next_task_identity")
            .filter(|person| !person.trim().is_empty())
            .ok_or_else(|| AppError::BadRequest("原审批人缺失".into()))?;
        tx.execute(
            "INSERT INTO x_task (id, title, work, activity, activity_token, person, application_name, activity_name, task_status, start_time, process) \
             SELECT $1, title, work, '审批', 'oa-approval', $2, application_name, '审批', 'active', NOW(), process FROM x_task WHERE id = $3",
            &[&Uuid::new_v4().to_string(), &reviewer, &id],
        ).await?;
    }
    let next_row = tx
        .query_opt(
            "SELECT id FROM x_task WHERE work = $1 AND deleted_at IS NULL AND task_status = 'pending' \
             ORDER BY (activity_token = $2) DESC NULLS LAST, create_time, id LIMIT 1 FOR UPDATE",
            &[&work_id, &activity_token],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if let Some(next) = next_row {
        let next_id: String = next.get("id");
        tx.execute(
            "UPDATE x_task SET task_status = $1, start_time = NOW() WHERE id = $2",
            &[&"active", &next_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
        let id3 = Uuid::new_v4().to_string();
        tx.execute(
                "INSERT INTO x_record (id, work_id, task_id, record_type, content, creator, create_time) VALUES ($1, $2, $3, $4, $5, $6, NOW())",
                &[&id3, &work_id, &next_id, &"auto_claim", &"next task auto claimed", &"system"],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    } else if tx.query_opt("SELECT 1 FROM x_task WHERE work = $1 AND deleted_at IS NULL AND task_status IN ('active','processing') LIMIT 1", &[&work_id]).await?.is_none() {
        tx.execute(
            "UPDATE x_work SET work_status = $1, end_time = NOW() WHERE id = $2",
            &[&"completed", &work_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
        tx.execute(
            "INSERT INTO x_workcompleted (id, work_id, completed_time, creator, create_time) \
             SELECT $1, id, NOW(), creator, NOW() FROM x_work WHERE id = $2",
            &[&Uuid::new_v4().to_string(), &work_id],
        ).await?;
    }
    // 审批自动化（t974/t978/t25）：事件 → 规则匹配 → 幂等入队，与业务同事务。
    // payload 带 person（任务负责人），message 动作据此投递站内信。
    // 入队失败只回滚到 savepoint 并记日志：事务不会被打成 aborted，业务照样 commit。
    if let Err(err) = crate::automation_outbox::enqueue_with_savepoint(
        &tx,
        crate::automation_outbox::EVENT_TASK_COMPLETED,
        &id,
        &serde_json::json!({ "task_id": id, "work": work_id, "person": task_person }),
    )
    .await
    {
        tracing::warn!(error = %err, "automation enqueue failed (rolled back to savepoint)");
    }
    tx.commit().await?;
    let row = client
        .query_opt(
            "SELECT id, title, work, activity, activity_token, person, task_status, start_time, end_time FROM x_task WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    // 触发 B（t771）：动作已提交，立即跑一次超时提醒 tick（幂等键保证不重复）。
    // TODO(产品口径)：SLA 仍是占位默认值，与 ticker 用同一环境变量。
    let sla_secs = std::env::var("APPROVAL_TIMEOUT_SLA_SECONDS")
        .ok()
        .and_then(|v| v.parse::<i64>().ok())
        .filter(|v| *v > 0)
        .unwrap_or(24 * 60 * 60);
    if let Err(err) = crate::approval_automation::run_timeout_tick(
        &client,
        chrono::Utc::now(),
        chrono::Duration::seconds(sla_secs),
    )
    .await
    {
        tracing::warn!(error = %err, "approval timeout tick after action failed");
    }
    let mut result = row_to_json(&row);
    result["formSaved"] =
        Value::Bool(payload.is_some_and(|value| value.get("formPatch").is_some()));
    Ok(Json(ActionResult::success(result)))
}

#[allow(non_snake_case)]
pub async fn task_reject(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
    body: Option<Json<Value>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_session(session)?;
    let mut client = shared::db::acquire(&pool).await?;
    let tx = client.transaction().await?;
    lock_open_work(&tx, &id).await?;
    let row = tx
        .query_opt(
            "SELECT id, title, work, activity, activity_token, person, task_status FROM x_task WHERE id = $1 AND deleted_at IS NULL FOR UPDATE",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    u4_require_actor(
        &pool.0,
        &session,
        &row.get::<_, Option<String>>("person").unwrap_or_default(),
    )
    .await?;
    let task_status: String = row
        .get::<_, Option<String>>("task_status")
        .unwrap_or_default();
    if task_status != "active" && task_status != "processing" {
        tx.rollback().await?;
        return Err(AppError::BadRequest(format!(
            "task status is {}，无法退回",
            task_status
        )));
    }
    tx.execute(
        "UPDATE x_task SET task_status = $1, end_time = NOW() WHERE id = $2",
        &[&"rejected", &id],
    )
    .await
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let work_id: String = row.get("work");
    // activity_token 可空 VARCHAR：非 Option 解码遇 NULL 会 panic，NULL 按空串。
    let activity_token: String = row
        .get::<_, Option<String>>("activity_token")
        .unwrap_or_default();
    // 同 task_complete：接收处理意见并记录真实操作人（此前恒为 "system"）。
    if activity_token == "oa-revise" {
        return Err(AppError::BadRequest("补正任务不能驳回，请撤回申请".into()));
    }
    let payload = body.as_ref().map(|Json(v)| v);
    apply_form_patch(&tx, &work_id, payload).await?;
    let (reason, creator) = completion_record_fields(payload, &session.person_unique, "不同意");
    let id2 = Uuid::new_v4().to_string();
    tx.execute(
            "INSERT INTO x_record (id, work_id, task_id, record_type, content, creator, create_time) VALUES ($1, $2, $3, $4, $5, $6, NOW())",
            &[&id2, &work_id, &id, &"reject", &reason, &creator],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    // 驳回同样是一次办理结果：写 rejected 已办投影（前端已办列表映射为「退回」），
    // 否则办理人刚驳回的任务在「我已办理」里消失，产出与消费不对称。
    let completed_time = completed_time_now();
    insert_taskcompleted_projection(
        &tx,
        &id,
        &session.person_unique,
        &completed_time,
        "rejected",
    )
    .await?;
    let prev_row = tx
        .query_opt(
            // 同 task_complete：FOR UPDATE 防两并发 reject 抢同一 completed 任务。
            // t140 ③：多条已完成任务同属一个 activity_token 时（退回重办），LIMIT 1 无
            // ORDER BY 取哪条不确定；按最近完成时间取唯一一条，退回对象可预期。
            "SELECT id FROM x_task WHERE work = $1 AND activity_token = $2 AND task_status = $3 \
             AND deleted_at IS NULL AND activity_token NOT IN ('oa-approval','oa-revise') \
             ORDER BY end_time DESC NULLS LAST, id DESC LIMIT 1 FOR UPDATE",
            &[&work_id, &activity_token, &"completed"],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if let Some(prev) = prev_row {
        let prev_id: String = prev.get("id");
        tx.execute(
            "UPDATE x_task SET task_status = $1, end_time = NULL WHERE id = $2",
            &[&"pending", &prev_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
        // 上一任务已重新打开为待办，旧已办投影必须同步移除；否则同一任务会同时
        // 出现在「待我处理」和「我已办理」。历史仍保留在 x_task / x_record。
        tx.execute("DELETE FROM pp_c_taskcompleted WHERE xid = $1", &[&prev_id])
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    } else {
        tx.execute(
            "UPDATE x_work SET work_status='rejected', end_time=NOW() WHERE id=$1",
            &[&work_id],
        )
        .await?;
        tx.execute("UPDATE x_task SET task_status='cancelled', end_time=NOW() WHERE work=$1 AND task_status IN ('active','processing','pending') AND deleted_at IS NULL", &[&work_id]).await?;
    }
    tx.commit().await?;
    let row = client
        .query_opt(
            "SELECT id, title, work, activity, activity_token, person, task_status, start_time, end_time FROM x_task WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    // 触发 B（t771）：动作已提交，立即跑一次超时提醒 tick（幂等键保证不重复）。
    // TODO(产品口径)：SLA 仍是占位默认值，与 ticker 用同一环境变量。
    let sla_secs = std::env::var("APPROVAL_TIMEOUT_SLA_SECONDS")
        .ok()
        .and_then(|v| v.parse::<i64>().ok())
        .filter(|v| *v > 0)
        .unwrap_or(24 * 60 * 60);
    if let Err(err) = crate::approval_automation::run_timeout_tick(
        &client,
        chrono::Utc::now(),
        chrono::Duration::seconds(sla_secs),
    )
    .await
    {
        tracing::warn!(error = %err, "approval timeout tick after action failed");
    }
    let mut result = row_to_json(&row);
    result["formSaved"] =
        Value::Bool(payload.is_some_and(|value| value.get("formPatch").is_some()));
    Ok(Json(ActionResult::success(result)))
}

#[allow(non_snake_case)]
pub async fn task_transfer(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((id, new_person)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_session(session)?;
    let mut client = shared::db::acquire(&pool).await?;
    let tx = client.transaction().await?;
    let row = tx
        .query_opt(
            "SELECT id, title, work, activity, activity_token, person, task_status FROM x_task WHERE id = $1 FOR UPDATE",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    let task_person: String = row.get::<_, Option<String>>("person").unwrap_or_default();
    let work_id: String = row.get("work");
    // t441（选项 C）：指派/转办的授权面 = 当前办理人 ∪ 发起人 ∪ 上游办理人 ∪ admin。
    // - 发起人：x_work.creator；
    // - 上游办理人：本 work 的 x_workcompleted 里有以本人为 creator 的已办记录
    //   （即本人处理过该流程的更早环节）；
    // - admin 走既有 is_admin（auth 角色），不放宽成任何登录用户。
    let work_creator: Option<String> = tx
        .query_opt("SELECT creator FROM x_work WHERE id = $1", &[&work_id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .and_then(|r| r.get::<_, Option<String>>("creator"))
        .map(|c| c.trim().to_string())
        .filter(|c| !c.is_empty());
    let is_upstream = tx
        .query_opt(
            "SELECT 1 FROM x_workcompleted WHERE work_id = $1 AND creator = $2 LIMIT 1",
            &[&work_id, &session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .is_some();
    let is_admin = shared::middleware::is_admin(&pool.0, &session.person_unique).await;
    let authorized = is_admin
        || session.person_unique == task_person
        || work_creator.as_deref() == Some(session.person_unique.as_str())
        || is_upstream;
    if !authorized {
        tx.rollback().await?;
        return Err(AppError::Forbidden);
    }
    let task_status: String = row
        .get::<_, Option<String>>("task_status")
        .unwrap_or_default();
    if task_status != "active" && task_status != "pending" && task_status != "processing" {
        tx.commit().await?;
        return Err(AppError::BadRequest(format!(
            "task status is {}，无法指派/转办",
            task_status
        )));
    }
    let old_person: String = row.get::<_, Option<String>>("person").unwrap_or_default();
    let token = row
        .get::<_, Option<String>>("activity_token")
        .unwrap_or_default();
    if token == "oa-revise" {
        return Err(AppError::BadRequest("补正任务须由发起人办理".into()));
    }
    if token == "oa-approval"
        && (work_creator.as_deref() == Some(new_person.as_str())
            || old_person == new_person
            || tx
                .query_opt(
                    "SELECT 1 FROM auth_person WHERE unique_id=$1 AND locked IS NOT TRUE",
                    &[&new_person],
                )
                .await?
                .is_none())
    {
        return Err(AppError::BadRequest(
            "请选择发起人和当前审批人以外的可用账号".into(),
        ));
    }
    tx.execute(
        "UPDATE x_task SET person = $1 WHERE id = $2",
        &[&new_person, &id],
    )
    .await
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let id2 = Uuid::new_v4().to_string();
    // 审计内容带结构化四元组，creator 记真实操作人（不再写 'system'）。
    let content = serde_json::json!({
        "action": "assign",
        "fromPerson": old_person,
        "toPerson": new_person,
        "operator": session.person_unique,
    })
    .to_string();
    tx.execute(
            "INSERT INTO x_record (id, work_id, task_id, record_type, content, creator, create_time) VALUES ($1, $2, $3, $4, $5, $6, NOW())",
            &[&id2, &work_id, &id, &"transfer", &content, &session.person_unique],
        )
    .await
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    tx.commit().await?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("fromPerson".to_string(), Value::String(old_person)),
            ("toPerson".to_string(), Value::String(new_person.clone())),
            ("person".to_string(), Value::String(new_person.clone())),
            // 兼容既有调用方（t418 面板不读响应，但保留旧键）。
            ("newPerson".to_string(), Value::String(new_person)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn gateway_join(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((work_id, activity_token)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_session(session)?;
    let mut client = shared::db::acquire(&pool).await?;
    let tx = client.transaction().await?;
    let creator: Option<String> = tx
        .query_opt(
            "SELECT creator FROM x_work WHERE id = $1 FOR UPDATE",
            &[&work_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .and_then(|row| row.get::<_, Option<String>>("creator"));
    u4_require_actor(&pool.0, &session, creator.as_deref().unwrap_or("")).await?;
    let rows = tx
        .query(
            "SELECT id, task_status FROM x_task WHERE work = $1 AND activity_token = $2",
            &[&work_id, &activity_token],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if rows.is_empty() {
        tx.commit().await?;
        return Err(AppError::NotFound);
    }
    let all_completed = rows.iter().all(|r| {
        let status: String = r
            .get::<_, Option<String>>("task_status")
            .unwrap_or_default();
        status == "completed"
    });
    if !all_completed {
        tx.commit().await?;
        return Err(AppError::BadRequest(
            "not all tasks completed for this gateway".to_string(),
        ));
    }
    let id2 = Uuid::new_v4().to_string();
    tx.execute(
            "INSERT INTO x_record (id, work_id, record_type, content, creator, create_time) VALUES ($1, $2, $3, $4, $5, NOW())",
            &[&id2, &work_id, &"gateway_join", &format!("gateway {} joined", activity_token), &session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    tx.commit().await?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("workId".to_string(), Value::String(work_id)),
            ("activityToken".to_string(), Value::String(activity_token)),
            ("joined".to_string(), Value::String("joined".to_string())),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn gateway_fork(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(gateway_instance_id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_session(session)?;
    // 并行网关 fork 一次按 gateway 实例批量插任务，跨多个 work、无单一属主可校，
    // 且业务上不该由前端直接触发（现仅运维自检面板调用）→ 比照二轮 S5 收 admin。
    if !shared::middleware::is_admin(&pool.0, &session.person_unique).await {
        return Err(AppError::Forbidden);
    }
    let client = shared::db::acquire(&pool).await?;
    let transitions = client
        .query(
            "SELECT id, work_id, to_activity, condition FROM x_process_transition \
             WHERE gateway_instance = $1 AND deleted_at IS NULL",
            &[&gateway_instance_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let mut created_tasks = Vec::new();
    for row in &transitions {
        // work_id/to_activity 可空 TEXT：非 Option 解码遇 NULL 会 panic，NULL 按空串。
        let work_id: String = row.get::<_, Option<String>>("work_id").unwrap_or_default();
        let to_activity: String = row
            .get::<_, Option<String>>("to_activity")
            .unwrap_or_default();
        let task_id = Uuid::new_v4().to_string();
        let token_id = Uuid::new_v4().to_string();
        let title = format!("Fork Task: {}", to_activity);
        let app_name = resolve_application_name(&client, &work_id).await?;
        let activity_name = resolve_activity_name(&client, &work_id, &to_activity).await?;
        // t144：fork 出的任务负责人原写空串 → 与 work_start_impl 同口径落 work 发起人，
        // 发起人为空（脏行）时退到触发 fork 的 admin 会话人，不写伪人员。
        let fork_person: String = client
            .query_opt("SELECT creator FROM x_work WHERE id = $1", &[&work_id])
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
            .and_then(|r| r.get::<_, Option<String>>("creator"))
            .map(|c| c.trim().to_string())
            .filter(|c| !c.is_empty())
            .unwrap_or_else(|| session.person_unique.clone());
        client
            .execute(
                "INSERT INTO x_task (id, title, work, activity, activity_token, person, application_name, activity_name, task_status) \
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
                &[&task_id, &title, &work_id, &to_activity, &token_id.to_string(), &fork_person, &app_name, &activity_name, &"pending"],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
        created_tasks.push(Value::String(task_id));
    }

    let total_created_tasks = created_tasks.len();
    Ok(Json(ActionResult::legacy_success(
        Value::Array(created_tasks),
        total_created_tasks as i64,
        0,
    )))
}

// ──────────────────────────────────────────────────────────────────────────────
// Timer (DB-persisted, with cancel / restore / cron support)
// ──────────────────────────────────────────────────────────────────────────────

pub mod timer {
    use super::*;
    use std::sync::Arc;
    use tokio::sync::RwLock;
    use tokio::time::{Duration, interval};

    #[derive(Clone)]
    pub struct TimerRegistry {
        pub jobs: Arc<RwLock<HashMap<String, TimerJob>>>,
        pool: Option<Pool>,
    }

    impl Default for TimerRegistry {
        fn default() -> Self {
            Self {
                jobs: Arc::new(RwLock::new(HashMap::new())),
                pool: None,
            }
        }
    }

    #[derive(Clone, Serialize, Deserialize)]
    pub struct TimerJob {
        pub id: String,
        pub work_id: String,
        pub task_id: Option<String>,
        pub fire_at: NaiveDateTime,
        pub cron: Option<String>,
        pub created_at: NaiveDateTime,
        pub kind: String,
    }

    impl TimerRegistry {
        pub fn new() -> Self {
            Self::default()
        }

        pub fn with_pool(pool: Pool) -> Self {
            Self {
                jobs: Arc::new(RwLock::new(HashMap::new())),
                pool: Some(pool),
            }
        }

        pub fn start_background(&self) {
            self.start_background_with_interval(Self::tick_interval());
        }

        /// 默认 30s 一个 tick；`TIMER_TICK_SECONDS` 只用于集成测试压缩等待窗口，
        /// 生产不设置即为 30。
        fn tick_interval() -> Duration {
            let secs = std::env::var("TIMER_TICK_SECONDS")
                .ok()
                .and_then(|v| v.parse::<u64>().ok())
                .filter(|v| *v > 0)
                .unwrap_or(30);
            Duration::from_secs(secs)
        }

        pub fn start_background_with_interval(&self, tick: Duration) {
            if self.pool.is_none() {
                return;
            }
            let pool = self.pool.as_ref().unwrap().clone();
            let registry = self.clone();
            tokio::spawn(async move {
                let mut ticker = interval(tick);
                loop {
                    ticker.tick().await;
                    registry.tick(&pool).await;
                    // 审批超时提醒（t765/t769）：同一个 ticker，时钟在此注入；
                    // 幂等由 x_message_instant 主键 + ON CONFLICT DO NOTHING 保证。
                    //
                    // TODO(产品口径)：SLA 默认 24h 只是占位，可用
                    // APPROVAL_TIMEOUT_SLA_SECONDS 覆盖；最终值应由 approval_sla 的配置决定。
                    let sla_secs = std::env::var("APPROVAL_TIMEOUT_SLA_SECONDS")
                        .ok()
                        .and_then(|v| v.parse::<i64>().ok())
                        .filter(|v| *v > 0)
                        .unwrap_or(24 * 60 * 60);
                    if let Ok(client) = pool.get().await {
                        if let Err(err) = crate::approval_automation::run_timeout_tick(
                            &client,
                            chrono::Utc::now(),
                            chrono::Duration::seconds(sla_secs),
                        )
                        .await
                        {
                            tracing::warn!(error = %err, "approval timeout tick failed");
                        }
                    }
                }
            });
        }

        /// 一次 tick：只处理到期的 once job。执行权由 DB 条件更新原子认领
        /// （`fired_at IS NULL AND cancelled_at IS NULL`），认领成功才写 fired_at；
        /// 无论认领成功与否都从内存待执行集合移除，保证同一 job 不会被下一个
        /// tick 再执行一次（此前每 30s 重复 fire、fired_at 被反复覆盖）。
        pub async fn tick(&self, pool: &Pool) {
            let now = chrono::Utc::now().naive_utc();
            let due: Vec<TimerJob> = {
                let jobs = self.jobs.read().await;
                jobs.values()
                    .filter(|job| job.kind == "once" && job.cron.is_none() && job.fire_at <= now)
                    .cloned()
                    .collect()
            };
            for job in due {
                match Self::fire(pool, &job).await {
                    Ok(_) => {
                        self.jobs.write().await.remove(&job.id);
                    }
                    Err(e) => {
                        // 保留在集合里，下个 tick 重试（DB 暂时不可用等）。
                        tracing::warn!(
                            job = %job.id,
                            error = %e,
                            "timer fire failed; retry next tick"
                        );
                    }
                }
            }
        }

        /// 返回 `true` 表示本次 tick 认领并执行了该 job；`false` 表示它已被
        /// 其他 tick/实例 fire 过或已取消（读到非空的 fired_at/cancelled_at）。
        async fn fire(pool: &Pool, job: &TimerJob) -> Result<bool, AppError> {
            let client = shared::db::acquire(pool).await?;
            let claimed = client
                .execute(
                    "UPDATE x_timer_job SET fired_at = NOW() \
                     WHERE id = $1 AND fired_at IS NULL AND cancelled_at IS NULL",
                    &[&job.id],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
                == 1;
            Ok(claimed)
        }

        pub async fn start(
            &self,
            work_id: String,
            task_id: Option<String>,
            fire_at: NaiveDateTime,
            cron: Option<String>,
        ) -> Result<String, AppError> {
            // 无任何书面承诺（parity corpus、文档、前端都没有 cron 输入）：
            // 明确拒收，而不是落一条永不触发的 job。
            if cron.is_some() {
                return Err(AppError::BadRequest(
                    "cron 定时任务暂不支持，仅支持一次性 fireAt".to_string(),
                ));
            }
            let id = Uuid::new_v4().to_string();
            let now = chrono::Utc::now().naive_utc();
            let kind = "once";

            let job = TimerJob {
                id: id.clone(),
                work_id: work_id.clone(),
                task_id: task_id.clone(),
                fire_at,
                cron: cron.clone(),
                created_at: now,
                kind: kind.to_string(),
            };

            if let Some(ref pool) = self.pool {
                let client = shared::db::acquire(pool).await?;
                client
                .execute(
                    "INSERT INTO x_timer_job (id, work_id, task_id, fire_at, cron, created_at, kind) \
                     VALUES ($1, $2, $3, $4, $5, $6, $7)",
                    // fire_at / created_at 是 TIMESTAMP：必须按 NaiveDateTime 绑定。
                    // 此前按 String 绑定会得到 ToSql(3) WrongType（postgres: Timestamp vs
                    // rust: String），写入口 500；与 restore 的读口径一致才是同一类型。
                    &[&id, &work_id, &task_id, &fire_at, &cron, &now, &kind],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            }

            let mut jobs = self.jobs.write().await;
            jobs.insert(id.clone(), job);

            Ok(id)
        }

        pub async fn cancel(&self, job_id: &str) -> Result<(), AppError> {
            if let Some(ref pool) = self.pool {
                let client = shared::db::acquire(pool).await?;
                client
                    .execute(
                        "UPDATE x_timer_job SET cancelled_at = NOW() WHERE id = $1",
                        &[&job_id],
                    )
                    .await
                    .map_err(|e| {
                        AppError::internal_with_source(concat!(file!(), ":", line!()), e)
                    })?;
            }

            let mut jobs = self.jobs.write().await;
            jobs.remove(job_id);

            Ok(())
        }

        pub async fn restore(&self, pool: &Pool) -> Result<(), AppError> {
            let client = shared::db::acquire(pool).await?;
            let rows = client
                .query(
                    "SELECT id, work_id, task_id, fire_at, cron, created_at, kind \
                     FROM x_timer_job \
                     WHERE fired_at IS NULL AND cancelled_at IS NULL",
                    &[],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

            let mut jobs = self.jobs.write().await;
            for row in rows.iter() {
                // fire_at / created_at 是 TIMESTAMP，直接按 NaiveDateTime 读取；
                // 不再走 String + parse（FromSql 早在 get 时就失败）。
                let fire_at: NaiveDateTime = row.get("fire_at");
                let created_at: NaiveDateTime = row.get("created_at");
                let job = TimerJob {
                    id: row.get("id"),
                    work_id: row.get("work_id"),
                    task_id: row.get("task_id"),
                    fire_at,
                    cron: row.get("cron"),
                    created_at,
                    kind: row.get("kind"),
                };
                jobs.insert(job.id.clone(), job);
            }

            Ok(())
        }

        pub async fn register(&self, job: TimerJob) {
            let mut jobs = self.jobs.write().await;
            jobs.insert(job.id.clone(), job);
        }
    }
}

#[allow(non_snake_case)]
pub async fn start_timer(
    pool: Extension<Pool>,
    timer: Extension<timer::TimerRegistry>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Json(req): axum::extract::Json<serde_json::Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let work_id: String = req
        .get("workId")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    // 第五十三批：定时任务写 x_timer_job，按 work 发起人校归属。
    u4_require_work_owner(&pool.0, session, &work_id).await?;
    let task_id: Option<String> = req
        .get("taskId")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    // 无书面承诺的 cron 在入口直接 400 拒收（不落永不触发的 job）。
    if req.get("cron").and_then(|v| v.as_str()).is_some() {
        return Err(AppError::BadRequest(
            "cron 定时任务暂不支持，仅支持一次性 fireAt".to_string(),
        ));
    }
    let fire_at_str: String = req
        .get("fireAt")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    let fire_at =
        NaiveDateTime::parse_from_str(&fire_at_str, "%Y-%m-%d %H:%M:%S").map_err(|_| {
            AppError::BadRequest("invalid fireAt format, expected YYYY-MM-DD HH:MM:SS".to_string())
        })?;

    let job_id = timer.start(work_id.clone(), task_id, fire_at, None).await?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("jobId".to_string(), Value::String(job_id)),
            ("workId".to_string(), Value::String(work_id)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn cancel_timer(
    pool: Extension<Pool>,
    timer: Extension<timer::TimerRegistry>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(job_id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 第五十三批：取消定时任务按该 job 所属 work 的发起人校归属（job 不存在则保留幂等语义）。
    let session = u4_session(session)?;
    // t950：归属校验的取连接/查询失败必须向上传播。此前 `if let Ok(..)` 在 DB
    // 故障时静默跳过校验、照常取消他人的定时任务（错误即鉴权旁路）。
    let client = shared::db::acquire(&pool).await?;
    if let Some(row) = client
        .query_opt(
            "SELECT w.creator AS creator FROM x_timer_job j \
             LEFT JOIN x_work w ON w.id = j.work_id WHERE j.id = $1",
            &[&job_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
    {
        let creator: String = row.get::<_, Option<String>>("creator").unwrap_or_default();
        u4_require_actor(&pool.0, &session, &creator).await?;
    }
    timer.cancel(&job_id).await?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("jobId".to_string(), Value::String(job_id)),
            (
                "cancelled".to_string(),
                Value::String("cancelled".to_string()),
            ),
        ]),
    ))))
}

#[cfg(test)]
mod cancel_timer_error_tests;
#[cfg(test)]
mod security_gate_tests;
#[cfg(test)]
mod security_gate_tests_idor_b6;
#[cfg(test)]
#[cfg(test)]
#[allow(clippy::module_inception)]
mod tests;
#[cfg(test)]
mod tests_generated;
#[cfg(test)]
mod tests_manual;
#[cfg(test)]
mod tests_projection_backfill;
#[cfg(test)]
mod tests_u2;

#[cfg(test)]
mod t210_null_row_tests;

#[cfg(test)]
mod t140_concurrency_tests;

#[cfg(test)]
mod completed_time_tests;
#[cfg(test)]
mod tests_t7_pp;
