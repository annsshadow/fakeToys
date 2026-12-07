// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! R4 领域门面（只读 canonical 别名层）。
//!
//! 设计约束（见路线图第 4 节 / 第三方审计边界 C1-C7）：
//! - 只新增 canonical 路径别名，转发到既有只读 handler，**不改动词、不改响应形状、
//!   不改字段大小写**；operation_type / create_time 等真字段由原 handler 保持不变。
//! - 门面建在后端**根 crate**（oa4rust），不在 crates/ 下新建 crate：
//!   * gen_mcp_tools.py / gen_openapi_paths.py 只扫描 crates/ 目录，根 crate 的
//!     路由不进 OpenAPI / MCP 生成物 → tool_name→path 映射零漂移（基线 4739/32）。
//!   * mount_coverage_guard 只扫描 crates/* 下的公开 router()，根 crate 模块不受其约束。
//! - 绝不新增任何写端点；绝不新增 x_cms_log 写入路径；/api/log/list 六变体与
//!   /api/log/{id}、/api/console/logs/{type} 字面全部保留不动。
//! - 旧端点零删除：本层只做加法。
//! - 每个 canonical 路由复用既有 pub handler 且其提取器与 GET 语义兼容，避免
//!   把需要 Path/Json 的 handler 错挂到无参 GET 上导致运行时 400/500。

use axum::{routing::get, Router};
use shared::Pool;

/// 仅含只读 canonical 路径的领域门面 Router。
///
/// 各 handler 从既有 crate 直接复用，函数签名与响应信封（ActionResult<T> 双信封）
/// 完全沿用，门面不使用 utoipa 注解，确保生成物稳定。
pub fn router(pool: Pool) -> Router {
    Router::new()
        // 工作台：我的待办分页。沿用 processplatform 只读 handler，保留原 page/size
        // 路径参数以匹配其 Path<(i64,i64)> 提取器（GET，双信封不变）。
        .route(
            "/api/workbench/todos/{page}/{size}",
            get(processplatform_assemble_surface::task_list_my_paging_page_size_size),
        )
        // 组织人员：通讯录/组织单元。沿用 auth 只读 unit_list（仅 Extension<Pool>）。
        .route("/api/org/directory", get(auth::unit_list))
        // 内容审核：文档分页。沿用 cms 只读 document_filter_paging_u3，其 body 为
        // Option<Json<Value>>，GET 无 body 时为 None，不会提取失败（双信封不变）。
        .route(
            "/api/content/reviews",
            get(cms_assemble_control::document_filter_paging_u3),
        )
        // 日志审计：只读门面（沿用 cms 的 x_cms_log 只读 log_list handler；
        // 字段真名 operation_type/create_time 原样保留，绝不新增写端点）。
        .route("/api/audit/logs", get(cms_assemble_control::log_list))
        // 系统运维：运行概览（沿用 console 的只读 get_status handler）。
        .route("/api/admin/operations", get(console::get_status))
        // 统一注入 Pool，与原 handler 期望的 Extension<Pool> 对齐。
        .layer(axum::extract::Extension(pool))
}
