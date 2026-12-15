// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::*;

// ── 第四轮 R4-7：匿名可达的 GET 写 ──────────────────────────────────────────
//
// 本 crate 的一批状态写注册在 GET 上（A3-N12 / mockdeletetoget 族）。GET 既不过
// csrf_middleware 也不过 requires_admin，路径又落在 AUTH_EXEMPT_PREFIXES 里，
// 于是「中间件层完全没有门禁」：handler 自己是唯一一道门。
// 门按两档取：无会话 401（不触库，可离线证），非 admin 403（is_admin 无库 fail-closed）。
pub(crate) async fn require_admin_opt(
    pool: &Pool,
    session: Option<&shared::session::Session>,
) -> Result<(), AppError> {
    let session = session.ok_or(AppError::Unauthorized)?;
    if shared::middleware::is_admin(pool, &session.person_unique).await {
        Ok(())
    } else {
        Err(AppError::Forbidden)
    }
}

/// 无会话先 401（在任何 `pool.get()` 之前，离线可证）。
pub(crate) fn u4_require_session(
    session: Option<Extension<shared::session::Session>>,
) -> Result<shared::session::Session, AppError> {
    session.map(|ext| ext.0).ok_or(AppError::Unauthorized)
}

/// 归属档：行上归属非空 → 本人或 admin（`require_owner`，无库 fail-closed）；
/// 归属为空或行不存在 → **只允许 admin**。后者是四轮定下的严格口径：
/// 不用「空归属 = 人人可写」把数据缺陷洗成权限放行。
pub(crate) async fn require_actor_opt(
    pool: &Pool,
    session: &shared::session::Session,
    actor: Option<&str>,
) -> Result<(), AppError> {
    match actor.map(str::trim).filter(|a| !a.is_empty()) {
        Some(a) => shared::middleware::require_owner(pool, session, a).await,
        None => {
            if shared::middleware::is_admin(pool, &session.person_unique).await {
                Ok(())
            } else {
                Err(AppError::Forbidden)
            }
        }
    }
}

/// 第四轮 R4-10/R4-11：契约形状别名写族（`data/work`、`data/workcompleted`、
/// `data/job` 的 mock* 档）在**无会话**条件下 touch / 物理删除流程实例行。
/// 口径与正式路由同锁（§五 统一修法）：
/// 无会话在任何 SQL 之前 401（离线可证）；有会话先按 xid 读发起人再校归属——
/// 归属非空 → 本人或 admin，归属为空或行不存在 → 只允许 admin。
/// `table` 取 `&'static str`：SQL 表名不能参数绑定，只允许内部字面量调用点。
pub(crate) async fn u4_require_ppc_actor(
    pool: &Pool,
    session: Option<Extension<shared::session::Session>>,
    table: &'static str,
    id: &str,
) -> Result<(), AppError> {
    let session = u4_require_session(session)?;
    let client = shared::db::acquire(pool).await?;
    let owner = client
        .query_opt(
            format!("SELECT \"xcreatorPerson\" FROM {table} WHERE xid = $1").as_str(),
            &[&id.to_string()],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .map(|r| {
            r.get::<_, Option<String>>("xcreatorPerson")
                .unwrap_or_default()
        });
    require_actor_opt(pool, &session, owner.as_deref()).await
}

pub(crate) async fn u4_require_work_actor(
    pool: &Pool,
    session: Option<Extension<shared::session::Session>>,
    id: &str,
) -> Result<(), AppError> {
    u4_require_ppc_actor(pool, session, "PP_C_WORK", id).await
}

/// R4 第十五批：本 crate 里「一行属于某个人」的条目表（待阅 / 已阅 / 待办 / 已办 /
/// 草稿 / 流水号 / 签核 / 圈阅）没有 `xcreatorPerson`，行上属主列是 `xperson`——本 crate 的
/// 待办待阅列表本来就是按 `WHERE xperson = <person_unique>` 过滤的（lib.rs:592 / :631 为证），
/// 所以归属判据取 xperson，语义与「谁的和谁删」一致。口径与 `u4_require_ppc_actor` 同锁：
/// 无会话先 401（不触库，离线可证）；归属非空 → 本人或 admin；归属为空或行不存在 → 只允许 admin。
pub(crate) async fn u4_require_ppc_person(
    pool: &Pool,
    session: Option<Extension<shared::session::Session>>,
    table: &'static str,
    id: &str,
) -> Result<(), AppError> {
    let session = u4_require_session(session)?;
    let client = shared::db::acquire(pool).await?;
    let owner = client
        .query_opt(
            format!("SELECT xperson FROM {table} WHERE xid = $1").as_str(),
            &[&id.to_string()],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .map(|r| r.get::<_, Option<String>>("xperson").unwrap_or_default());
    require_actor_opt(pool, &session, owner.as_deref()).await
}

/// t136：pp_c_* 快照表「workorworkcompleted / xid」族读端点的归属门。
///
/// 这批表（PP_C_READ / PP_C_READCOMPLETED / PP_C_DATA_RECORD / PP_C_RECORD /
/// PP_C_WORKLOG / PP_C_TASKCOMPLETED）只有 `xwork` / `xjob` / `xid`，**没有人员列**，
/// 所以归属只能间接判定，两条任一成立即放行：
///   1. work 归属：`x_work.creator = actor`（本仓既有口径：t102 的 /work/list/my 与
///      work 计数都用 x_work.creator 作 work 归属列，见 :20836 注释与 :20841）；
///   2. 参与归属：`x_task.work = workId AND x_task.person = actor`（承办/办理过该 work 的人）。
///
/// admin 走 `shared::middleware::is_admin` 全量旁路 —— 与同 crate 的
/// `require_owner`（rbac.rs:588，内部先 is_admin 旁路再比 person_unique）同口径。
///
/// 非归属统一 403，**不做 404 存在性泄露**：与 t107 定下的
/// `u4_owner_read_row` / `u4_row_exists_error` 口径一致。
///
/// 无会话的 401 由调用方在**任何 db 调用之前**用 `u4_require_session` 取（离线可证）；
/// 本函数只管归属档，因此直接收 `&Session`，并复用调用方已 acquire 的 client，
/// 不多取一次连接。
pub(crate) async fn u4_work_read_access<C: deadpool_postgres::GenericClient>(
    pool: &Pool,
    client: &C,
    session: &shared::session::Session,
    work_id: &str,
) -> Result<(), AppError> {
    if shared::middleware::is_admin(pool, &session.person_unique).await {
        return Ok(());
    }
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

/// t136：`taskcompleted/list/prev/manual/{flag}` 的归属基准 work 解析。
///
/// 该端点的 Path 变量名为 `flag`，实际按 `xid` 查 PP_C_TASKCOMPLETED，行上没有可直接
/// 用的「人」，只有 work 维度列。`xwork` 是 101 迁移补的列，历史行未必填；t113 的已办
/// 投影把 work id 落在 `xjob` / `job_id`，故按 `xwork → job_id → xjob` 的优先级取第一个
/// 非空值作 work 基准。行不存在返回 `None`，由调用方按「非 admin 统一 403、不做 404
/// 存在性泄露」处理。
pub(crate) async fn u4_resolve_work_for_taskcompleted<C: deadpool_postgres::GenericClient>(
    client: &C,
    xid: &str,
) -> Result<Option<String>, AppError> {
    let row = client
        .query_opt(
            "SELECT COALESCE(NULLIF(TRIM(xwork), ''), NULLIF(TRIM(job_id), ''), NULLIF(TRIM(xjob), '')) AS work_id FROM PP_C_TASKCOMPLETED WHERE xid = $1",
            &[&xid.to_string()],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(row
        .map(|r| r.get::<_, Option<String>>("work_id").unwrap_or_default())
        .filter(|w| !w.trim().is_empty()))
}

/// t136：`worklog/list/job/{job}` 的归属基准 work 解析。
///
/// PP_C_WORKLOG 用 `xjob` 过滤，而 `xjob` 在本仓的语义是 **work id**：119 迁移注释明写
/// 「xjob 为 work id，非 job id」，t113 的已办投影也写 `xjob = work_id`。为兼容历史上按真
/// job id 落库的行，先按 `x_job.id` 反查 `x_job.work_id`；查不到就把 job 本身当 work id
/// 判定 —— 两种落库口径都被同一道归属门覆盖。
pub(crate) async fn u4_resolve_work_for_job<C: deadpool_postgres::GenericClient>(
    client: &C,
    job: &str,
) -> Result<String, AppError> {
    let work_id = client
        .query_opt(
            "SELECT work_id FROM x_job WHERE id = $1",
            &[&job.to_string()],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .map(|r| r.get::<_, Option<String>>("work_id").unwrap_or_default())
        .filter(|w| !w.trim().is_empty());
    Ok(work_id.unwrap_or_else(|| job.to_string()))
}
#[allow(non_snake_case)]
/// o2 filterAttribute：对指定表某维度列做 DISTINCT 聚合，返回 [{value,name,count}] 可筛选选项集。
/// table/列名均为代码内常量（非用户输入），故 format! 拼接无注入风险。
pub(crate) async fn filter_attr_options(
    client: &deadpool_postgres::Client,
    table: &'static str,
    value_col: &'static str,
    name_col: &'static str,
) -> Result<Value, AppError> {
    // 列名统一在此以 PostgreSQL 标识符引用包裹（camelCase 列如 xprocessName 必须加引号，
    // 否则被折叠为小写导致「列不存在」→ 500）。调用点传裸列名即可，不再手写转义引号字面量。
    // 表名/列名都会拼进 SQL，类型上钉成 &'static str：只允许内部字面量调用点。
    let value_ident = format!("\"{value_col}\"");
    let name_ident = format!("\"{name_col}\"");
    let sql = format!(
        "SELECT {value_ident} AS v, MAX({name_ident}) AS n, COUNT(*) AS c FROM {table} \
         WHERE {value_ident} IS NOT NULL AND {value_ident} <> '' \
         GROUP BY {value_ident} ORDER BY c DESC, v ASC"
    );
    let rows = client
        .query(&sql, &[])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Value::Array(
        rows.iter()
            .map(|r| {
                let v: String = r.get::<_, Option<String>>("v").unwrap_or_default();
                let n: String = r.get::<_, Option<String>>("n").unwrap_or_default();
                let c: i64 = r.get("c");
                Value::Object(serde_json::Map::from_iter([
                    ("value".to_string(), Value::String(v.clone())),
                    (
                        "name".to_string(),
                        Value::String(if n.is_empty() { v } else { n }),
                    ),
                    (
                        "count".to_string(),
                        Value::Number(serde_json::Number::from(c)),
                    ),
                ]))
            })
            .collect(),
    ))
}

/// o2 前端以 URL 编码提交 content（ActionDocToWord 里 URLDecoder.decode）。
pub(crate) fn percent_decode(s: &str) -> String {
    urlencoding::decode(s)
        .map(|c| c.to_string())
        .unwrap_or_else(|_| s.to_string())
}

pub(crate) fn chrono_now_str() -> String {
    chrono::Utc::now().to_rfc3339()
}
