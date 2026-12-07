// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use axum::{
    routing::{delete, get, post, put},
    Router,
};
use deadpool_postgres::Pool;

use shared::session::SessionManager;

use crate::avatar;
use crate::personal;

/// 构建 personal_extend 模块路由
///
/// 注册个人信息详情查询/更新与头像契约路径（o2server PersonAction 契约）。
/// 头像契约路径：
/// - `PUT /person/icon`        上传当前用户头像（formData）
/// - `GET /person/icon`        获取当前用户头像
/// - `GET /icon/{person}`      获取指定用户头像（flag: unique_id/name/id）
///
/// 已移除自造路径：/password/change|reset|verify、/personal/avatar/*。
///
/// # 参数
/// - `pool`: 数据库连接池
/// - `session_manager`: 会话管理器（由 main.rs 注入单一实例）
///
/// # 返回
/// - `Router`: Axum 路由实例
pub fn personal_extend_router(pool: Pool, session_manager: SessionManager) -> Router {
    Router::new()
        // 个人信息接口
        .route("/personal/info", get(personal::get_info))
        .route(
            "/personal/update",
            axum::routing::put(personal::update_info),
        )
        .route("/personal/detail/{id}", get(personal::get_detail))
        // 头像接口（契约路径）
        .route("/person/icon", axum::routing::put(avatar::upload))
        .route("/person/icon", get(avatar::get_current_icon))
        .route("/icon/{person}", get(avatar::get_icon))
        // ── 签名 / 人脸 斜杠路径家族（补齐 KNOWN_BACKEND_GAPS）──
        .route(
            "/person/signature/save",
            axum::routing::post(personal::save_signature),
        )
        .route("/personal/face/list", get(personal::face_list))
        .route("/personal/face/create", post(personal::face_create))
        .route("/personal/face/save/{id}", put(personal::face_save))
        .route("/personal/face/save/{id}", post(personal::face_save))
        .route(
            "/personal/face/delete/{id}",
            delete(personal::face_delete),
        )
        .route(
            "/personal/face/delete/{id}",
            post(personal::face_delete),
        )
        // ── o2server 契约路径别名（2026-10-24 R1，OA-P0-1 收口）────────────
        // 契约（scripts/all_java_handlers.json 的 x_organization_assemble_personal，
        // 76 条）以 /organization/assemble/personal/ 为基路径；Rust 前端一直调
        // /person/* 与 /reset/*。此处把契约路径**原样委托同一 handler**，
        // 旧路径行为零变化（前提是 shared 中间件四张表——豁免/限流/权限/admin——
        // 已按别名形态补齐且 parity 为 0，见 tests 的契约别名守卫）。
        // 每条注释 <- 后是该别名委托的旧路由；handler 相同则行为逐位相同。
        .route(
            "/organization/assemble/personal/person/icon",
            get(avatar::get_current_icon),
        ) // <- GET /person/icon [avatar::get_current_icon]
        .route(
            "/organization/assemble/personal/person/icon",
            put(avatar::upload),
        ) // <- PUT /person/icon [avatar::upload]
        .layer(axum::extract::Extension(pool))
        .layer(axum::extract::Extension(session_manager))
}
