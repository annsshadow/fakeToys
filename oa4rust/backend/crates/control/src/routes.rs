// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use axum::{
    extract::Extension,
    routing::{delete, get, post, put},
    Router,
};
use deadpool_postgres::Pool;

use crate::{group, person, role, unit};

/// 构建 control 模块路由
///
/// 路径对齐 o2server Action 契约（PersonAction/GroupAction/RoleAction/UnitAction）：
/// - 创建: POST /{entity}
/// - 单条: GET/PUT/DELETE /{entity}/{flag}
/// - 游标分页: GET /{entity}/list/{flag}/next|prev/{count}
///
/// 增删改接口（POST/PUT/DELETE）需配合权限中间件使用。
///
/// # 参数
/// - `pool`: 数据库连接池
///
/// # 返回
/// - `Router`: Axum 路由实例
pub fn control_router(pool: Pool) -> Router {
    Router::new()
        // 人员管理
        .route("/person", post(person::create))
        .route("/person/{flag}", get(person::get))
        .route("/person/{flag}", put(person::update))
        // 管理员重置他人登录密码：/person 写操作由全局 rbac 要求 admin，
        // 仅 /person/password 精确自服务前缀豁免（见 shared::middleware::security）。
        .route("/person/{flag}/password", put(person::reset_password))
        .route("/person/{flag}", delete(person::delete))
        .route(
            "/person/list/{flag}/next/{count}",
            get(person::list_next),
        )
        .route(
            "/person/list/{flag}/prev/{count}",
            get(person::list_prev),
        )
        // 用户组管理
        .route("/group", post(group::create))
        .route("/group/{flag}", get(group::get))
        .route("/group/{flag}", put(group::update))
        .route("/group/{flag}", delete(group::delete))
        .route("/group/list/{flag}/next/{count}", get(group::list_next))
        .route("/group/list/{flag}/prev/{count}", get(group::list_prev))
        // 角色管理
        .route("/role", post(role::create))
        .route("/role/{flag}", get(role::get))
        .route("/role/{flag}", put(role::update))
        .route("/role/{flag}", delete(role::delete))
        .route("/role/list/{flag}/next/{count}", get(role::list_next))
        .route("/role/list/{flag}/prev/{count}", get(role::list_prev))
        // 单位管理
        .route("/unit", post(unit::create))
        .route("/unit/list", get(unit::list))
        .route("/unit/{flag}", get(unit::get))
        .route("/unit/{flag}", put(unit::update))
        .route("/unit/{flag}", delete(unit::delete))
        .route("/unit/list/{flag}/next/{count}", get(unit::list_next))
        .route("/unit/list/{flag}/prev/{count}", get(unit::list_prev))
        .layer(Extension(pool))
}
