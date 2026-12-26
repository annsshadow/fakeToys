// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

#![allow(dead_code, non_snake_case, clippy::type_complexity)]
use axum::{Json, extract::Extension};
use deadpool_postgres::Pool;
use deadpool_postgres::tokio_postgres::types::ToSql;
use serde::Deserialize;
use serde_json::Value;
use shared::{error::AppError, response::ActionResult};
use std::collections::BTreeMap;

pub mod designer_u2;
pub mod routes;
pub mod u2_render;

mod guards;
pub(crate) use guards::*;

mod applicationdict;
mod dto;
mod u2_rows;
mod u2_support;
pub use applicationdict::*;
pub(crate) use u2_rows::*;
pub use u2_support::*;

mod data;
pub use data::*;

mod task;
mod work;
pub use task::*;
pub use work::*;

mod approval_sla;
pub use approval_sla::*;

mod read;
mod readcompleted;
mod taskcompleted;
pub use read::*;
pub use readcompleted::*;
pub use taskcompleted::*;

mod attachment;
mod review;
mod workcompleted;
pub use attachment::*;
pub use review::*;
pub use workcompleted::*;

mod documentversion;
mod draft;
mod handover;
mod keylock;
mod route;
mod serialnumber;
mod sign;
mod snap;
pub use documentversion::*;
pub use draft::*;
pub use handover::*;
pub use keylock::*;
pub use route::*;
pub use serialnumber::*;
pub use sign::*;
pub use snap::*;

mod anonymous;
mod application;
mod control;
mod correlation;
mod datarecord;
mod doc;
mod file;
mod form;
mod job;
mod mode;
mod openapi;
mod process;
mod readrecord;
mod record;
mod script;
mod service;
mod surface;
mod touch;
mod worklog;
pub use anonymous::*;
pub use application::*;
pub use control::*;
pub use correlation::*;
pub use datarecord::*;
pub(crate) use doc::*;
pub use file::*;
pub use form::*;
pub use job::*;
pub use mode::*;
pub use openapi::*;
pub use process::*;
pub use readrecord::*;
pub use record::*;
pub use script::*;
pub use service::*;
pub use surface::*;
pub use touch::*;
pub use worklog::*;

pub fn router(pool: deadpool_postgres::Pool) -> axum::Router {
    routes::router(pool)
}

// ═════════ plan002 U2：契约对齐缺口补齐（snap / attachment 域） ═════════
// 表结构见 migrations/065_process_surface_u2_tables.sql（pp_c_snap / pp_c_attachment）。
// 写操作执行资源级 IDOR 门禁（owner 或 admin），模式与 cms_assemble_control U2 先例一致。
// 列名访问使用裸输出列名（SELECT "xCol" 的结果列名为 xCol，不带引号字符）。

// ════════════ plan002 U2 批量第二注册：缺失端点补齐（snap / attachment 域） ════════════
// 契约对齐缺口：GET /snap/{id}/mockdeletetoget、snap 列表族（application/process 过滤）、
// attachment 元数据读取与删除族。复用 U2 门禁与列映射基建（u2_check_owner/u2_snap_json/u2_att_json）。
// 分页约定与既有 sibling handler 一致：page 为 1 基，LIMIT=size，OFFSET=(page-1)*size。

// ════════════ plan002 U2-b：attachment 二进制族（BlobStorage 接入） ════════════
// 解锁前提：crates/shared/src/storage.rs 提供 BlobStorage 抽象（FS 后端 +
// storage_from_env()，STORAGE_BACKEND=fs / STORAGE_ROOT）。
//
// 语义红线（无假成功壳）：
//   - 上传 = storage.put + 回读校验。DbBlobStorage.put 是 no-op 占位（内容不会
//     持久化），回读必然失败 → 明确 501 NotImplemented + tracing::warn（fail loud，
//     不写"看起来成功但内容丢失"的元数据行）。
//   - 下载 = 查附件行取 xstorage(blob key) → storage.get → 字节流响应；
//     get 失败（DB 占位后端 / FS 缺文件）→ 明确 501 + warn。
//   - 转换/预览/发票解析/HTML 渲染/URL 拉取/批量打包：本 crate 无对应引擎，
//     注册为真实语义端点返回 501 NotImplemented + warn（语义明确，非静默 success）。
//   - 元数据管理（改名/复制/批删/排序等）：真实 SQL + IDOR 门禁（owner 或 admin）。
//
// 已知不可表达（保留跳过并记录）：axum/matchit 不支持段内多参数捕获，以下 4 条
// 契约端点无法注册路由 —— download/{id}/work/{workId}/{name}.{ext} 及其
// /stream/、workcompleted 变体（共 4 条）。其余 attachment 族缺口全部落地。

// ── 下载族 ──────────────────────────────────────────────────────────────────

// ── 上传族（multipart / base64 → BlobStorage + 元数据行，session 门禁） ─────

// ── 转换 / 预览 / 发票 / URL 拉取 / 批量打包：无引擎，501 + warn（真实语义） ──

// ── 元数据管理族（真实 SQL + IDOR 门禁） ────────────────────────────────────

// ═════════ plan002 U2-c：POST filter 族真缺失闭合（28 条） ═════════
// 对照 docs/audits/2026-08-23-001-alignment-reconciliation.md §2.4 真缺失清单（28 条 = 32 exact
// − 2 casefold(invoice) − 2 literal_shift(task/list date|person exclude/draft)）：
//   snap manage 过滤族×4、filter attribute POST 变体×5、review v2 search×1、
//   draft/keylock/serialnumber 写族×6、snap upload/download×2、attachment 扩展名下载×4、
//   handover/openapi/work v3 retract/workcompleted shift time×5。
//
// 实现契约：
//   - 全部真实参数化 SQL（无字符串拼接用户输入）；分页过滤族 LIMIT/OFFSET +
//     ILIKE（LIKE 通配符转义防注入）+ total 计数（写入 ActionResult.count）；
//   - 资源级 IDOR 门禁：owner 或 admin（u2_check_owner / u2_require_admin /
//     会话 person 作用域强制），模式与 U2 snap/attachment 先例一致；
//   - 表结构依赖 migrations/075_process_surface_u2_keylock_serialnumber.sql。
//
// 已知形状残差（如实记录，非静默降级）：
// `/attachment/download/{id}/work/{workId}/(stream/){fileName}.{ext}` 为"单段双参数"，
// matchit(axum 0.8) 强制每段仅允许一个参数，故以 `{fileName}` 单段注册并在 handler 内
// 解析 name.ext —— 行为等价（下载 + 命名），严格归一化口径下与既有形状存在 4 条无法
// 精确闭合的残差。

// ── snap manage 过滤族（admin 门禁 + FilterWi + LIMIT/OFFSET + total） ────────

// ── filter attribute POST 变体：会话作用域分组计数（非 admin 强制仅看本人数据） ──

// ── review v2 search：ILIKE(title/serial) + 会话作用域 + 分页 total ───────────

// ── draft 保存（PUT /draft 及 mockputtopost 别名）：INSERT + 归属记录 ─────────

// ── keylock 加锁：他人持锁则拒绝，空闲则插入持锁行 ───────────────────────────

// ── serialnumber 创建 / 流水号生成 ────────────────────────────────────────────

// ── handover 创建（admin 门禁 + 必填校验 + INSERT） ───────────────────────────

// ── openapi 描述符：从 routes.rs 实际注册扫描生成（真实 API surface，非静态壳） ──

// ── work v3 retract（召回）：校验任务同 job + 本人持有该 job 已办 + 事务删除下游待办 ──

// ── workcompleted shift time（调整完成时间）：owner/admin 门禁 + 真实 UPDATE ──

// ── snap upload / download ───────────────────────────────────────────────────

// ── attachment 扩展名流式下载 ×4（matchit 单段单参限制：{fileName} 内含 name.ext） ──

// ── invoice 文档信息/下载 ×2（StorageObject on x_general_invoice）──
// 对齐 ActionGetInvoiceInfo / ActionDownloadInvoice（原 u2_capability_unavailable 桩已替换）。
// 权限：owner(xperson 或 creator) —— JobControlBuilder allowVisit 边缘情况记为语义留档。
// 依赖迁移 087_add_invoice_storage_columns.sql 为 x_general_invoice 补齐 xname/xstorage/xextension/xperson 等列。

// ── review filter/create/entry：person+creatorPerson 双作用域可建阅评入口清单 ──

// ── route/list POST 别名（Wi.valueList → 按 id 批量取路由） ─────────────

#[cfg(test)]
mod designer_u2_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_generated;

#[cfg(test)]
mod tests_u2;

#[cfg(test)]
mod security_gate_tests;

// ── t44：抄送「我的待阅」读真源 x_read，并按登录人过滤 ─────────────────────
#[cfg(test)]
mod read_my_xread_tests {
    use super::*;
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use serde_json::json;
    use tower::ServiceExt;

    const BASE: &str = "/processplatform/assemble/surface/read/list/my";
    const OWNER: &str = "t44-owner@u2@P";
    const OTHER: &str = "t44-other@u2@P";

    async fn call(
        pool: deadpool_postgres::Pool,
        method: &str,
        uri: &str,
        session: Option<shared::session::Session>,
    ) -> (StatusCode, Value) {
        let mut req = Request::builder().uri(uri).method(method);
        if let Some(s) = session {
            req = req.extension(s);
        }
        let res = router(pool)
            .oneshot(req.body(Body::empty()).unwrap())
            .await
            .unwrap();
        let status = res.status();
        let bytes = axum::body::to_bytes(res.into_body(), usize::MAX)
            .await
            .unwrap();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    async fn seed(pool: &deadpool_postgres::Pool) {
        let client = pool.get().await.unwrap();
        client
            .execute(
                "INSERT INTO x_work (id, title, process, application, creator) VALUES ($1, $2, $3, $4, $5) \
                 ON CONFLICT (id) DO UPDATE SET title = EXCLUDED.title, process = EXCLUDED.process, application = EXCLUDED.application",
                &[&"t44-work-1", &"t44 work one", &"t44-process", &"t44-app", &OWNER],
            )
            .await
            .unwrap();
        for (id, work, person) in [
            ("t44-read-1", "t44-work-1", OWNER),
            ("t44-read-2", "t44-work-1", OWNER),
            ("t44-read-other", "t44-work-1", OTHER),
            ("t44-read-orphan", "t44-missing-work", OWNER),
        ] {
            client
                .execute(
                    "INSERT INTO x_read (id, work_id, person, scope) VALUES ($1, $2, $3, 'work') \
                     ON CONFLICT (id) DO NOTHING",
                    &[&id, &work, &person],
                )
                .await
                .unwrap();
        }
        // 固定 read_time：同秒插入时 ORDER BY read_time DESC, id 才确定，翻页断言才稳定。
        client
            .execute(
                "UPDATE x_read SET read_time = CASE id \
                   WHEN 't44-read-1' THEN TIMESTAMP '2026-01-02 03:04:05' \
                   WHEN 't44-read-2' THEN TIMESTAMP '2026-01-01 03:04:05' \
                   ELSE TIMESTAMP '2025-12-31 03:04:05' END WHERE id LIKE 't44-%'",
                &[],
            )
            .await
            .unwrap();
    }

    async fn cleanup(pool: &deadpool_postgres::Pool) {
        let client = pool.get().await.unwrap();
        let _ = client
            .execute("DELETE FROM x_read WHERE id LIKE 't44-%'", &[])
            .await;
        let _ = client
            .execute("DELETE FROM x_work WHERE id LIKE 't44-%'", &[])
            .await;
    }

    #[tokio::test]
    async fn read_my_reads_x_read_with_person_filter_and_stable_count_real_db() {
        if !shared::testing::is_db_available().await {
            return;
        }
        let pool = shared::testing::test_pool();
        seed(&pool).await;

        // 1) 本人可见：只列本人 3 条（含 JOIN 不到 x_work 的孤儿行），展示字段来自 x_work。
        let (status, body) = call(
            pool.clone(),
            "GET",
            &format!("{BASE}/paging/1/size/20"),
            Some(shared::testing::test_session(OWNER)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["type"], json!("success"));
        let rows = body["data"].as_array().unwrap();
        assert_eq!(rows.len(), 3, "{body}");
        assert_eq!(body["count"], json!(3));
        let row = |id: &str| {
            rows.iter()
                .find(|r| r.get("id").and_then(|v| v.as_str()) == Some(id))
                .cloned()
        };
        let r1 = row("t44-read-1").unwrap();
        assert_eq!(r1["title"], json!("t44 work one"));
        assert_eq!(r1["applicationName"], json!("t44-app"));
        assert_eq!(r1["process"], json!("t44-process"));
        assert_eq!(r1["person"], json!(OWNER));
        assert_eq!(r1["createTime"], json!("2026-01-02 03:04:05"));
        // 孤儿 x_read：JOIN 不到 x_work 时字段回退空串，不能 500。
        let orphan = row("t44-read-orphan").unwrap();
        assert_eq!(orphan["title"], json!(""));
        assert_eq!(orphan["applicationName"], json!(""));

        // 2) 他人不可见：同一批数据，OTHER 只看到自己那条（人员过滤真的生效）。
        let (status, body) = call(
            pool.clone(),
            "GET",
            &format!("{BASE}/paging/1/size/20"),
            Some(shared::testing::test_session(OTHER)),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let rows = body["data"].as_array().unwrap();
        assert_eq!(rows.len(), 1, "{body}");
        assert_eq!(rows[0]["id"], json!("t44-read-other"));
        assert_eq!(body["count"], json!(1));

        // 3) 匿名 401：paging 与 filter 都先过会话门。
        let (status, _) = call(
            pool.clone(),
            "GET",
            &format!("{BASE}/paging/1/size/20"),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        let (status, _) = call(
            pool.clone(),
            "POST",
            &format!("{BASE}/filter/0/size/20"),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);

        // 4) count 恒为总数（独立 COUNT(*)，不是本页 data.len()）。
        let (_, page1) = call(
            pool.clone(),
            "GET",
            &format!("{BASE}/paging/1/size/1"),
            Some(shared::testing::test_session(OWNER)),
        )
        .await;
        let (_, page2) = call(
            pool.clone(),
            "GET",
            &format!("{BASE}/paging/2/size/1"),
            Some(shared::testing::test_session(OWNER)),
        )
        .await;
        assert_eq!(page1["count"], json!(3));
        assert_eq!(page2["count"], json!(3));
        assert_eq!(page1["data"].as_array().unwrap().len(), 1);
        assert_eq!(page2["data"].as_array().unwrap().len(), 1);
        assert_ne!(page1["data"][0]["id"], page2["data"][0]["id"]);

        // 5) filter 路由同样读 x_read。
        let (status, body) = call(
            pool.clone(),
            "POST",
            &format!("{BASE}/filter/0/size/20"),
            Some(shared::testing::test_session(OWNER)),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["data"].as_array().unwrap().len(), 3);
        assert_eq!(body["count"], json!(3));

        cleanup(&pool).await;
    }
}

#[cfg(test)]
mod tests_r445_serialnumber_legacy_get;
