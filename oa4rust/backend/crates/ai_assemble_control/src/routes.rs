// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use axum::{
    extract::Extension,
    routing::{delete, get, post, put},
    Router,
};

use crate::{
    ann_create,
    ann_delete,
    ann_list,
    ann_save,
    // chat（o2server ChatAction，5 端点 + 流式扩展）
    chat_completion,
    chat_completion_stream,
    chat_delete_clue_id,
    chat_list_completion_clue_id_paging_page_size_size,
    chat_list_paging_page_size_size,
    chat_write_completion_extra,
    config_base_config,
    config_create_mcp,
    config_create_model,
    config_delete_mcp_flag,
    config_delete_model_flag,
    // config（o2server ConfigAction，15 端点）
    config_get,
    config_get_mcp_ext_flag,
    config_get_mcp_flag,
    config_get_model_flag,
    config_list_enable_model,
    config_list_mcp_paging_page_size_size,
    config_list_model_paging_page_size_size,
    config_save,
    config_update_mcp_flag,
    config_update_model_flag,
    file_copy_file,
    file_delete_flag,
    // file（o2server FileAction，8 端点）
    file_flag,
    file_id_download,
    file_id_download_scale,
    file_list_paging_page_size_size,
    file_list_with_ids,
    file_upload,
    // 既有扩展端点（非 o2server 对应，保留向后兼容）
    get_ai_control_config,
    get_usage_stats,
    // index（o2server IndexAction，5 端点）
    index_cms_doc_docId,
    index_cms_doc_with_app_appId,
    index_delete_flag,
    index_list_paging_page_size_size,
    index_sync_to_knowledge,
    list_ai_models,
    update_ai_control_config,
};

/// o2server x_ai_assemble_control o2server 全量端点对齐表。
///
/// 类级 路径拼接方法级 路径注解 后的 33 个唯一端点全部注册，
/// 动词与路径段与 o2server 注解一一对应：
///   - o2server {flag}/{id}/{docId}/{appId}/{clueId} → 同名参数段
///     （file 的 {flag} 与 {id} 在同一位置，统一为 {flag} 以避免参数名冲突）
///   - POST /chat/completion/stream 为本 crate 既有 SSE 扩展端点
///   - /api/ai_assemble_control/{get,list,update}/... 与 get/usage/stats
///     为本 crate 早期扩展端点，保留兼容
pub fn router(pool: deadpool_postgres::Pool) -> axum::Router {
    Router::new()
        // ── chat：o2server ChatAction ────────────────────────────────────────────
        .route(
            "/api/ai_assemble_control/chat/completion",
            post(chat_completion),
        )
        .route(
            "/api/ai_assemble_control/chat/completion/stream",
            post(chat_completion_stream),
        )
        .route(
            "/api/ai_assemble_control/chat/list/paging/{page}/size/{size}",
            get(chat_list_paging_page_size_size),
        )
        .route(
            "/api/ai_assemble_control/chat/list/completion/{clueId}/paging/{page}/size/{size}",
            get(chat_list_completion_clue_id_paging_page_size_size),
        )
        .route(
            "/api/ai_assemble_control/chat/delete/{clueId}",
            get(chat_delete_clue_id).delete(chat_delete_clue_id),
        )
        .route(
            "/api/ai_assemble_control/chat/write/completion/extra",
            post(chat_write_completion_extra),
        )
        // ── config：o2server ConfigAction ────────────────────────────────────────
        .route("/api/ai_assemble_control/config/get", get(config_get))
        .route(
            "/api/ai_assemble_control/config/base/config",
            get(config_base_config),
        )
        .route("/api/ai_assemble_control/config/save", post(config_save))
        .route(
            "/api/ai_assemble_control/config/list/model/paging/{page}/size/{size}",
            get(config_list_model_paging_page_size_size),
        )
        .route(
            "/api/ai_assemble_control/config/create/model",
            post(config_create_model),
        )
        .route(
            "/api/ai_assemble_control/config/update/model/{flag}",
            post(config_update_model_flag),
        )
        .route(
            "/api/ai_assemble_control/config/get/model/{flag}",
            get(config_get_model_flag),
        )
        .route(
            "/api/ai_assemble_control/config/delete/model/{flag}",
            get(config_delete_model_flag),
        )
        .route(
            "/api/ai_assemble_control/config/list/mcp/paging/{page}/size/{size}",
            get(config_list_mcp_paging_page_size_size),
        )
        .route(
            "/api/ai_assemble_control/config/create/mcp",
            post(config_create_mcp),
        )
        .route(
            "/api/ai_assemble_control/config/update/mcp/{flag}",
            post(config_update_mcp_flag),
        )
        .route(
            "/api/ai_assemble_control/config/get/mcp/{flag}",
            get(config_get_mcp_flag),
        )
        .route(
            "/api/ai_assemble_control/config/get/mcp/ext/{flag}",
            get(config_get_mcp_ext_flag),
        )
        .route(
            "/api/ai_assemble_control/config/delete/mcp/{flag}",
            get(config_delete_mcp_flag).delete(config_delete_mcp_flag),
        )
        .route(
            "/api/ai_assemble_control/config/list/enable/model",
            get(config_list_enable_model),
        )
        // ── file：o2server FileAction ────────────────────────────────────────────
        .route("/api/ai_assemble_control/file/{flag}", get(file_flag))
        .route("/api/ai_assemble_control/file/upload", post(file_upload))
        .route(
            "/api/ai_assemble_control/file/copy/file",
            post(file_copy_file),
        )
        .route(
            "/api/ai_assemble_control/file/{flag}/download",
            get(file_id_download),
        )
        .route(
            "/api/ai_assemble_control/file/{flag}/download/scale",
            get(file_id_download_scale),
        )
        .route(
            "/api/ai_assemble_control/file/list/paging/{page}/size/{size}",
            post(file_list_paging_page_size_size),
        )
        .route(
            "/api/ai_assemble_control/file/delete/{flag}",
            get(file_delete_flag),
        )
        .route(
            "/api/ai_assemble_control/file/list",
            post(file_list_with_ids),
        )
        // ── index：o2server IndexAction ──────────────────────────────────────────
        .route(
            "/api/ai_assemble_control/index/cms/doc/{docId}",
            get(index_cms_doc_docId),
        )
        .route(
            "/api/ai_assemble_control/index/cms/doc/with/app/{appId}",
            get(index_cms_doc_with_app_appId),
        )
        .route(
            "/api/ai_assemble_control/index/delete/{flag}",
            get(index_delete_flag),
        )
        .route(
            "/api/ai_assemble_control/index/list/paging/{page}/size/{size}",
            post(index_list_paging_page_size_size),
        )
        .route(
            "/api/ai_assemble_control/index/sync/to/knowledge",
            get(index_sync_to_knowledge),
        )
        // ── 本 crate 既有扩展端点（保留） ───────────────────────────────────
        .route(
            "/api/ai_assemble_control/get/ai/control/config",
            get(get_ai_control_config),
        )
        .route(
            "/api/ai_assemble_control/list/ai/models",
            get(list_ai_models),
        )
        .route(
            "/api/ai_assemble_control/update/ai/control/config",
            // 本 crate 自家扩展端点（非 o2 契约）：写动作必须 POST，GET 带 body 在浏览器不可发
            post(update_ai_control_config),
        )
        .route(
            "/api/ai_assemble_control/get/usage/stats",
            get(get_usage_stats),
        )
        // ── /api/ai/assemble/control 别名前缀（保留） ─────────────────────
        .route(
            "/api/ai/assemble/control/config/list/mcp/paging/{page}/size/{size}",
            get(config_list_mcp_paging_page_size_size),
        )
        .route(
            "/api/ai/assemble/control/config/create/mcp",
            post(config_create_mcp),
        )
        .route(
            "/api/ai/assemble/control/config/get/mcp/{id}",
            get(config_get_mcp_flag),
        )
        .route(
            "/api/ai/assemble/control/config/update/mcp/{id}",
            post(config_update_mcp_flag),
        )
        .route(
            "/api/ai/assemble/control/config/delete/mcp/{id}",
            post(config_delete_mcp_flag),
        )
        // ── /api/ai/config 旧词 → 真实现（O20 接线修复）─────────────────────
        // 前端 AIChatApp.vue:211/596 调用的是这条旧词路径；此前它挂在
        // ai crate 的空桩上（恒空数组 / "mcp not found"）。此处改挂真实现。
        .route(
            "/api/ai/config/list/mcp/paging/{page}/size/{size}",
            get(config_list_mcp_paging_page_size_size),
        )
        .route("/api/ai/config/get/mcp/{flag}", get(config_get_mcp_flag))
        // ── R105 规范前缀 /api/ai/assemble/config（参数名统一为 {id}）──────────
        // 新增简洁规范路径，与上面三前缀 alias 指向同一 handler，零业务逻辑改动。
        .route(
            "/api/ai/assemble/config/get/mcp/{id}",
            get(config_get_mcp_flag),
        )
        .route(
            "/api/ai/assemble/config/list/mcp/paging/{page}/size/{size}",
            get(config_list_mcp_paging_page_size_size),
        )
        // ── ann 斜杠路径家族（补齐 KNOWN_BACKEND_GAPS，查 x_ai_ann 096）──
        .route("/api/ai/assemble/control/ann/list", get(ann_list))
        .route("/api/ai/assemble/control/ann/create", post(ann_create))
        .route("/api/ai/assemble/control/ann/save/{id}", put(ann_save))
        .route("/api/ai/assemble/control/ann/save/{id}", post(ann_save))
        .route(
            "/api/ai/assemble/control/ann/delete/{id}",
            delete(ann_delete),
        )
        .route("/api/ai/assemble/control/ann/delete/{id}", post(ann_delete))
        .layer(Extension(pool))
}
