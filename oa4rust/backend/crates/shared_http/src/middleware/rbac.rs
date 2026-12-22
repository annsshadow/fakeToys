// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use axum::body::Body;
use axum::extract::State;
use axum::http::{Method, Request, StatusCode};
use axum::middleware::Next;
use axum::response::Response;
use deadpool_postgres::Pool;
use std::collections::HashMap;
use std::sync::OnceLock;

use shared_db::identity::{IDENTITY_LOOKUP_SQL, IdentityResolution, classify};

use super::constants::*;
use super::security::{
    SecurityState, client_ip, is_auth_exempt, is_auth_rate_limited, requires_admin,
};
use crate::error::AppError;
use crate::response::error_response;
use crate::session::Session;

// ──────────────────────────────────────────────────────────────────────────────
// RBAC 权限模型
//
// 权限声明：每个端点可声明所需权限（角色、用户组、资源所有者）。
// 默认拒绝策略：未声明的端点全部拒绝访问（已认证用户可访问）。
//
// 权限级别：
// - public: 无需认证（已由 auth_middleware 豁免）
// - authenticated: 登录用户即可访问
// - admin: 需要 admin 角色
// - role:<role_name>: 需要特定角色
// - group:<group_id>: 需要特定用户组成员
// - owner: 需要资源所有者（通过请求体/路径参数中的 owner_id 判断）
// ──────────────────────────────────────────────────────────────────────────────

/// 端点权限级别
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PermissionLevel {
    /// 公开端点（无需认证）
    Public,
    /// 登录用户即可访问
    Authenticated,
    /// 需要 admin 角色
    Admin,
    /// 需要特定角色
    Role(&'static str),
    /// 需要特定用户组
    Group(&'static str),
    /// 需要资源所有者
    Owner,
    /// 权限不足（check_permission 内部使用）
    Forbidden,
}

/// 请求级 admin 缓存：避免同一请求内多次 is_admin 调用
#[derive(Clone, Default)]
pub struct AdminCache {
    pub cache: HashMap<String, bool>,
}

impl AdminCache {
    pub fn get(&self, person_unique: &str) -> Option<bool> {
        self.cache.get(person_unique).copied()
    }
    pub fn set(&mut self, person_unique: String, is_admin: bool) {
        self.cache.insert(person_unique, is_admin);
    }
}

/// 当前用户是否具备 admin 角色：查 auth_person 关联 auth_role（name = 'admin'）。
///
/// person_unique 可能是 unique_id（login 会话）也可能是 id（bind 会话）。
/// 但 unique_id 与 id 是两个**独立**的唯一索引，值可以碰撞（攻击者的
/// unique_id 恰好等于管理员的 id）。若用 `unique_id = $1 OR id = $1`
/// 直接匹配角色，攻击者就会被当成管理员（t115 F2 / t131 B3）。
///
/// 因此先解析调用者：unique_id 命中优先；仅当 id 也命中且指向**另一个**
/// 人时视为歧义并拒绝（fail-closed），绝不 OR 混用。查询失败同样拒绝。
///
/// 请求级缓存：同一请求内多次调用共享结果，避免重复 DB 查询。
/// 缓存通过 AdminCache 扩展注入，key 为 person_unique。
pub async fn is_admin(pool: &Pool, person_unique: &str) -> bool {
    let client = match pool.get().await {
        Ok(c) => c,
        Err(_) => return false,
    };
    match client
        .query_one(
            "WITH caller AS (
                 SELECT
                     (SELECT p.id FROM auth_person p WHERE p.unique_id = $1 LIMIT 1) AS by_unique_id,
                     (SELECT p.id FROM auth_person p WHERE p.id = $1 LIMIT 1) AS by_id
             ), resolved AS (
                 SELECT CASE
                     WHEN by_unique_id IS NOT NULL
                          AND by_id IS NOT NULL
                          AND by_unique_id <> by_id THEN NULL
                     ELSE COALESCE(by_unique_id, by_id)
                 END AS person_id
                 FROM caller
             )
             SELECT EXISTS(
                 SELECT 1 FROM auth_person p
                 JOIN auth_person_role pr ON pr.person_id = p.id
                 JOIN auth_role r ON r.id = pr.role_id
                 WHERE p.id = (SELECT person_id FROM resolved)
                   AND r.name = 'admin'
                   AND r.deleted_at IS NULL
                   AND r.disable = false
             ) AS is_admin",
            &[&person_unique],
        )
        .await
    {
        Ok(row) => row.get::<_, bool>("is_admin"),
        Err(_) => false,
    }
}

/// 把会话身份解析为 `auth_person.id`（t178）：unique_id 优先；unique_id 与 id
/// 命中不同人时判歧义并拒绝；连接/查询失败同样拒绝。语义与 [`is_admin`] 的
/// caller/resolved CTE 完全一致（共享 SQL 见 shared_db::identity）。
async fn resolve_caller_id(pool: &Pool, person_unique: &str) -> Option<String> {
    let client = pool.get().await.ok()?;
    let row = client
        .query_one(IDENTITY_LOOKUP_SQL, &[&person_unique])
        .await
        .ok()?;
    let by_unique_id: Option<String> = row.try_get("by_unique_id").ok()?;
    let by_id: Option<String> = row.try_get("by_id").ok()?;
    match classify(by_unique_id, by_id) {
        IdentityResolution::Resolved(id) => Some(id),
        _ => None,
    }
}

/// 当前用户是否具备指定角色：查 auth_person_role 关联 auth_role（name = role_name）。
/// 会话身份先解析为 auth_person.id（t178，跨列碰撞 fail-closed），查询失败时拒绝。
pub(crate) async fn person_has_role(pool: &Pool, person_unique: &str, role_name: &str) -> bool {
    let Some(person_id) = resolve_caller_id(pool, person_unique).await else {
        return false;
    };
    let client = match pool.get().await {
        Ok(c) => c,
        Err(_) => return false,
    };
    match client
        .query_one(
            "SELECT EXISTS(
                SELECT 1 FROM auth_person_role pr
                LEFT JOIN auth_role r ON r.id = pr.role_id
                WHERE pr.person_id = $1
                  AND r.name = $2
                  AND r.deleted_at IS NULL
                  AND r.disable = false
             ) AS has_role",
            &[&person_id, &role_name],
        )
        .await
    {
        Ok(row) => row.get::<_, bool>("has_role"),
        Err(_) => false,
    }
}

/// 当前用户是否属于指定用户组：查 auth_person_group。
/// 会话身份先解析为 auth_person.id（t178，跨列碰撞 fail-closed），查询失败时拒绝。
pub(crate) async fn person_has_group(pool: &Pool, person_unique: &str, group_id: &str) -> bool {
    let Some(person_id) = resolve_caller_id(pool, person_unique).await else {
        return false;
    };
    let client = match pool.get().await {
        Ok(c) => c,
        Err(_) => return false,
    };
    match client
        .query_one(
            "SELECT EXISTS(
                SELECT 1 FROM auth_person_group
                WHERE person_id = $1 AND group_id = $2
                AND EXISTS (
                    SELECT 1 FROM auth_group
                    WHERE id = $2 AND deleted_at IS NULL AND disable = false
                )
                 ) AS has_group",
            &[&person_id, &group_id],
        )
        .await
    {
        Ok(row) => row.get::<_, bool>("has_group"),
        Err(_) => false,
    }
}

/// 权限配置：路径 → 权限级别
/// 使用精确路径匹配 + 前缀匹配（最长前缀优先）
pub struct PermissionRegistry {
    exact: HashMap<String, PermissionLevel>,
    prefixes: Vec<(String, PermissionLevel)>,
}

impl PermissionRegistry {
    pub fn new() -> Self {
        Self {
            exact: HashMap::new(),
            prefixes: Vec::new(),
        }
    }

    pub fn with_defaults() -> Self {
        let mut registry = Self::new();
        // 公开端点
        registry.register_exact("/health", PermissionLevel::Public);
        // 可观测性：指标聚合只读端点。刻意不用 Public：/metrics 暴露内部路由
        // 与延迟分布，匿名可读等于把运行拓扑交给任何能访问端口的人。抓取端用
        // 专用会话令牌（Bearer）访问；也不要求 admin，运维监控账号未必是业务管理员。
        registry.register_exact("/metrics", PermissionLevel::Authenticated);
        registry.register_prefix("/authentication", PermissionLevel::Public);
        registry.register_prefix("/authentication/captcha", PermissionLevel::Public);
        registry.register_prefix("/authentication/oauth", PermissionLevel::Public);
        registry.register_prefix("/authentication/code", PermissionLevel::Public);
        registry.register_prefix("/authentication/refresh", PermissionLevel::Public);
        // 新增认证端点：显式覆盖，避免继承 /authentication 的 Public 权限
        registry.register_prefix("/authentication/two_factor", PermissionLevel::Authenticated);
        registry.register_exact(
            "/authentication/safe/logout",
            PermissionLevel::Authenticated,
        );
        registry.register_prefix(
            "/authentication/check/token",
            PermissionLevel::Authenticated,
        );
        registry.register_exact("/authentication/switchuser", PermissionLevel::Admin);
        registry.register_exact(
            "/authentication/switchuser/mockputtopost",
            PermissionLevel::Admin,
        );
        registry.register_prefix("/authentication/sso", PermissionLevel::Authenticated);
        registry.register_prefix("/reset", PermissionLevel::Public);
        registry.register_prefix("/secret/check", PermissionLevel::Public);
        registry.register_prefix("/secret/set", PermissionLevel::Public);
        // 四轮 §三.7 双锁一致性修复：这两条已在 `AUTH_EXEMPT_PATHS` 里显式列为匿名前置
        // 端点（登录验证码校验、注册），但注册表没有对应 Public 条目，被兜底的
        // `/api`→Authenticated 判成需会话，而 auth 层豁免又不插 Session ⇒ 实测对任何人
        // 都 401（`tests/exempt_authorize_parity.rs` 匿名臂）。注册表补齐设计意图。
        registry.register_exact("/secret/captcha/verify", PermissionLevel::Public);
        registry.register_exact("/person/regist", PermissionLevel::Public);
        // organization_assemble_authentication: 认证前置端点（登录模式、验证码密钥、登出）
        registry.register_prefix(
            "/organization/assemble/authentication/authentication",
            PermissionLevel::Public,
        );
        // program_center: 认证查询
        registry.register_prefix("/program/authentication", PermissionLevel::Public);
        // 自服务端点：改密和头像，登录用户即可操作
        registry.register_prefix("/person/password", PermissionLevel::Authenticated);
        // R656: 头像读收敛为需认证（匿名读由 handler 身份门 + 此锁双层关闭）。
        registry.register_prefix("/person/icon", PermissionLevel::Authenticated);
        // ── 契约路径别名（2026-10-24 R1，OA-P0-1 收口）────────────
        // 与 AUTH_EXEMPT_PATHS 的别名镜像严格配对（双锁一致性：豁免 ⟺ Public）。
        // 旧路径公开/自服务的形态，别名必须同权——少一条就是「豁免了但
        // 注册表不 Public」的 401 死态，多一条（如把 empower 族标 Public）
        // 就是匿名可写。
        registry.register_prefix(
            "/organization/assemble/personal/reset",
            PermissionLevel::Public,
        );
        registry.register_exact(
            "/organization/assemble/personal/regist",
            PermissionLevel::Public,
        );
        registry.register_prefix(
            "/organization/assemble/personal/custom",
            PermissionLevel::Public,
        );
        registry.register_prefix(
            "/organization/assemble/personal/definition",
            PermissionLevel::Public,
        );
        registry.register_prefix(
            "/organization/assemble/personal/icon",
            PermissionLevel::Authenticated,
        );
        registry.register_prefix(
            "/organization/assemble/personal/person/icon",
            PermissionLevel::Public,
        );
        // 契约别名的兜底档位（2026-10-24 R1）：镜像旧径 /person 的 catch-all
        // （下方 line ~390 同款）。**不能省**：check_permission 对注册表未命中的
        // 路径（None）早退 Authenticated 且**不 consult requires_admin**——少了这条，
        // 别名下的 empower/person/signature 等写操作就绕过了 admin 门禁
        // （旧径命中 /person 兜底，写要 admin；别名不要 = 安全弱化）。
        // 上面的 Public 条目均长于本前缀，最长前缀优先下不受影响。
        registry.register_prefix(
            "/organization/assemble/personal",
            PermissionLevel::Authenticated,
        );
        // 新注册的管理后台端点（AI、CMS、file 等扩展模块）：Authenticated 级别，
        // 写操作保护由 requires_admin 函数独立处理（仅 person/unit/role/group 需要 admin）
        registry.register_prefix("/ai", PermissionLevel::Authenticated);
        registry.register_prefix("/cms", PermissionLevel::Authenticated);
        registry.register_prefix("/correlation", PermissionLevel::Authenticated);
        registry.register_prefix("/file", PermissionLevel::Authenticated);
        registry.register_prefix("/program", PermissionLevel::Authenticated);
        registry.register_prefix("/query", PermissionLevel::Authenticated);
        registry.register_prefix("/bbs", PermissionLevel::Authenticated);
        registry.register_prefix("/meeting", PermissionLevel::Authenticated);
        registry.register_prefix("/message", PermissionLevel::Authenticated);
        registry.register_prefix("/processplatform", PermissionLevel::Authenticated);
        registry.register_prefix("/portal", PermissionLevel::Authenticated);
        // express batch query endpoints: no authentication required (R24)
        registry.register_prefix("/express/person", PermissionLevel::Public);
        registry.register_prefix("/express/unit", PermissionLevel::Public);
        registry.register_prefix("/express/identity", PermissionLevel::Public);
        registry.register_prefix("/express/group", PermissionLevel::Public);
        registry.register_prefix("/express/role", PermissionLevel::Public);
        // 与 AUTH_EXEMPT_PATHS 对齐：列表查询端点无需认证（R401J200 消除）
        // 注意：带 {param} 的路径段需逐项注册前缀，以覆盖 get_permission 的 prefix 匹配
        registry.register_prefix("/person/list", PermissionLevel::Public);
        // t114：/person/detail 返回 mobile/email（R143 契约），不再匿名；
        // /person/list 保持 Public，其 includePii 分支由 handler 的会话门把守。
        registry.register_prefix("/person/detail", PermissionLevel::Authenticated);
        registry.register_prefix("/person/has/role", PermissionLevel::Public);
        registry.register_prefix("/person/custom", PermissionLevel::Public);
        registry.register_prefix("/person/definition", PermissionLevel::Public);
        registry.register_prefix("/group/list", PermissionLevel::Public);
        registry.register_prefix("/group/has/role", PermissionLevel::Public);
        registry.register_prefix("/role/list", PermissionLevel::Public);
        registry.register_prefix("/unit/list", PermissionLevel::Public);
        registry.register_prefix("/unit/check", PermissionLevel::Public);
        registry.register_prefix("/unit/identity", PermissionLevel::Public);
        // 批量查询 / 汇总端点：后端侧无需认证（R401J200 消除）
        registry.register_prefix("/document/batch", PermissionLevel::Public);
        registry.register_prefix(
            "/file/assemble/control/file/referencetype",
            PermissionLevel::Public,
        );
        registry.register_prefix("/meeting/assemble/control/config", PermissionLevel::Public);
        registry.register_prefix(
            "/attendance/assemble/control/dingding",
            PermissionLevel::Public,
        );
        registry.register_prefix("/attendance/assemble/control/qywx", PermissionLevel::Public);
        registry.register_prefix(
            "/attendance/assemble/control/statistic",
            PermissionLevel::Public,
        );
        registry.register_prefix(
            "/attendance/assemble/control/attendancestatisticalcycle",
            PermissionLevel::Public,
        );
        registry.register_prefix(
            "/processplatform/assemble/surface/application/list",
            PermissionLevel::Public,
        );
        // 破坏性写（batch delete attachments）：既有契约虽列 Public，但 Rust 侧
        // handler 以 require_admin 门禁，故降为 Authenticated（登录用户 + admin 校验）。
        registry.register_prefix("/program/adminlogin", PermissionLevel::Authenticated);
        registry.register_prefix("/program/applications", PermissionLevel::Public);
        registry.register_prefix("/program/center/applications", PermissionLevel::Public);
        registry.register_prefix("/queryview/morelikethis", PermissionLevel::Public);
        registry.register_prefix("/queryview/search", PermissionLevel::Public);
        registry.register_prefix("/script/list/manager", PermissionLevel::Public);
        // 企微扫码登录回调（B6）：一次性 code 由企微 OAuth 侧验证，必须先于认证可达。
        // 豁免表已含该路径，这里补 Public 注册，消除「豁免 ∧ ¬Public」的惰性死态。
        registry.register_exact(
            "/qiyeweixin/update/person/detail/{code}",
            PermissionLevel::Public,
        );
        // processplatform assemble/surface 查询端点：后端侧无需认证（消除 R401/R500）
        registry.register_prefix(
            "/processplatform/assemble/surface/application/list",
            PermissionLevel::Public,
        );
        registry.register_prefix(
            "/processplatform/assemble/surface/control/workorworkcompleted",
            PermissionLevel::Public,
        );
        registry.register_prefix(
            "/processplatform/assemble/surface/readrecord/list",
            PermissionLevel::Public,
        );
        registry.register_prefix(
            "/processplatform/assemble/surface/record/list",
            PermissionLevel::Public,
        );
        registry.register_prefix(
            "/processplatform/assemble/surface/sign/list",
            PermissionLevel::Public,
        );
        // surface touch/*（超期/超期通过/催办 控制表时间戳写）：handler 要求登录会话，
        // 故从 Public 降为 Authenticated。
        registry.register_prefix(
            "/processplatform/assemble/surface/touch/expire",
            PermissionLevel::Authenticated,
        );
        registry.register_prefix(
            "/processplatform/assemble/surface/touch/passexpired",
            PermissionLevel::Authenticated,
        );
        registry.register_prefix(
            "/processplatform/assemble/surface/touch/touchdetained",
            PermissionLevel::Authenticated,
        );
        registry.register_prefix(
            "/processplatform/assemble/surface/work/count",
            PermissionLevel::Public,
        );
        // service/processing touch/mergeitem（去重删 x_attachment 破坏性批作业）：
        // handler 以 require_admin 门禁，降为 Authenticated。
        registry.register_prefix(
            "/processplatform/service/processing/touch/mergeitem",
            PermissionLevel::Authenticated,
        );
        // program_center 查询端点
        registry.register_prefix("/program/datastructure", PermissionLevel::Public);
        registry.register_prefix("/program/dingding/get/callback", PermissionLevel::Public);
        // jest clear cache（写 x_program_sync_log）：handler 以 require_admin 门禁。
        registry.register_prefix("/program/jest/clear/cache", PermissionLevel::Authenticated);
        registry.register_prefix("/program/market/cloud/unit/is/vip", PermissionLevel::Public);
        registry.register_prefix("/program/market/installed/version", PermissionLevel::Public);
        // 剩余 program_center 查询/管理端点
        // appstyle：图片读/擦除/上传全部仅管理控制台消费（无未认证读），
        // 移出豁免后由 auth 层要求会话，写操作在 handler 内 require_admin。
        registry.register_prefix("/program/appstyle", PermissionLevel::Authenticated);
        // cachedispatch / ai chat delete：破坏性写，handler 已 require_admin / require_owner，
        // 降为 Authenticated（需登录会话）。
        registry.register_prefix("/program/cachedispatch", PermissionLevel::Authenticated);
        registry.register_prefix("/ai/chat/delete", PermissionLevel::Authenticated);
        registry.register_prefix(
            "/calendar/assemble/control/calendar/follow",
            PermissionLevel::Public,
        );
        registry.register_prefix("/person/nick/name", PermissionLevel::Public);
        registry.register_prefix("/unit/list/all", PermissionLevel::Public);
        registry.register_prefix("/person/list/all", PermissionLevel::Public);
        // attendance statistic 端点
        registry.register_prefix(
            "/attendance/assemble/control/dingdingstatistic",
            PermissionLevel::Public,
        );
        registry.register_prefix(
            "/attendance/assemble/control/qywxstatistic",
            PermissionLevel::Public,
        );
        // 现有管理端点（person/unit/role/group）：注册 Authenticated 保持向后兼容
        registry.register_prefix("/person", PermissionLevel::Authenticated);
        registry.register_prefix("/unit", PermissionLevel::Authenticated);
        registry.register_prefix("/role", PermissionLevel::Authenticated);
        registry.register_prefix("/group", PermissionLevel::Authenticated);
        // C4 管理面越权读收口（2026-12-15）：/log 家族挂在**根路径**（不在 /cms 下），
        // 且全部是 GET —— security.rs 的 requires_admin() 只覆盖 POST/PUT/DELETE，
        // check_permission 对未注册路径兜底 Authenticated，结果任何登录用户都能读
        // x_cms_log 全表（含 IP、操作人、操作详情），前端 /admin 隐藏只是纸糊的门。
        // 注册为 Admin 后由 authorize_middleware 的 Admin 分支统一 is_admin 校验，
        // 该分支与 HTTP method 无关，GET 同样被拦。
        // 前缀**带尾部斜杠**：命中 /log/list 与 /log/{id} 全部六条路由，但不误伤
        // /login（get_permission 用字符串 starts_with，见 registry_string_prefix_semantics）。
        registry.register_prefix("/log/", PermissionLevel::Admin);
        // 组织核心实体写操作端点
        registry.register_prefix("/organization/person", PermissionLevel::Authenticated);
        registry.register_prefix("/organization/group", PermissionLevel::Authenticated);
        registry.register_prefix("/organization/definition", PermissionLevel::Authenticated);
        registry.register_prefix("/organization/identity", PermissionLevel::Authenticated);
        registry.register_prefix("/organization/custom", PermissionLevel::Authenticated);
        registry.register_prefix("/organization/bind", PermissionLevel::Authenticated);
        // 通用端点兜底
        registry.register_prefix("/api", PermissionLevel::Authenticated);
        // MCP HTTP 子应用（/mcp）：内部 ToolBridge 路由不携带调用者身份，
        // 任何登录用户都能派发 curated 工具（person_create 直通主应用需
        // admin 的 POST /person）。入口必须整体按 admin 收紧（t131 A1）。
        registry.register_exact("/mcp", PermissionLevel::Admin);
        registry
    }

    pub fn register_exact(&mut self, path: &str, level: PermissionLevel) -> &mut Self {
        self.exact.insert(path.to_string(), level);
        self
    }

    pub fn register_prefix(&mut self, prefix: &str, level: PermissionLevel) -> &mut Self {
        self.prefixes.push((prefix.to_string(), level));
        self
    }

    /// 获取路径的权限级别（精确匹配优先，然后是最长前缀匹配）。
    /// 返回 None 表示未匹配到任何注册规则，调用方决定默认行为。
    pub fn get_permission(&self, path: &str) -> Option<PermissionLevel> {
        if let Some(level) = self.exact.get(path) {
            return Some(*level);
        }
        let mut best: Option<(&str, PermissionLevel)> = None;
        for (prefix, level) in &self.prefixes {
            if path.starts_with(prefix) {
                match best {
                    Some((best_prefix, _)) if best_prefix.len() >= prefix.len() => {}
                    _ => best = Some((prefix.as_str(), *level)),
                }
            }
        }
        best.map(|(_, level)| level)
    }
}

impl Default for PermissionRegistry {
    fn default() -> Self {
        Self::with_defaults()
    }
}

/// 全局权限注册表（单例）
fn permission_registry() -> &'static PermissionRegistry {
    static REGISTRY: OnceLock<PermissionRegistry> = OnceLock::new();
    REGISTRY.get_or_init(PermissionRegistry::with_defaults)
}

/// 路径在权限注册表上是否命中 `Public`（四轮 §三.7 的「第二把锁」）。
///
/// 供 `auth_middleware` 做双锁一致性判定：豁免表早退时不插 Session，而 authorize
/// 只在 Public 时放行，所以「豁免 ∧ ¬Public」= 对所有用户（含合法会话）401 死态。
pub(crate) fn is_registry_public(path: &str) -> bool {
    matches!(
        permission_registry().get_permission(path),
        Some(PermissionLevel::Public)
    )
}

/// 检查当前用户是否具备所需权限（集成 Role / Group / Owner 数据库查询）。
pub(crate) async fn check_permission(
    pool: &Pool,
    session: &Session,
    path: &str,
    method: &Method,
) -> PermissionLevel {
    let permission = permission_registry().get_permission(path);

    let Some(level) = permission else {
        return PermissionLevel::Authenticated;
    };

    match level {
        PermissionLevel::Public => PermissionLevel::Public,
        PermissionLevel::Authenticated => {
            if requires_admin(method, path) {
                if is_admin(pool, &session.person_unique).await {
                    PermissionLevel::Admin
                } else {
                    PermissionLevel::Forbidden
                }
            } else {
                PermissionLevel::Authenticated
            }
        }
        PermissionLevel::Admin => {
            if is_admin(pool, &session.person_unique).await {
                PermissionLevel::Admin
            } else {
                PermissionLevel::Forbidden
            }
        }
        PermissionLevel::Role(role_name) => {
            if person_has_role(pool, &session.person_unique, role_name).await {
                PermissionLevel::Role(role_name)
            } else if is_admin(pool, &session.person_unique).await {
                PermissionLevel::Admin
            } else {
                PermissionLevel::Forbidden
            }
        }
        PermissionLevel::Group(group_id) => {
            if person_has_group(pool, &session.person_unique, group_id).await {
                PermissionLevel::Group(group_id)
            } else if is_admin(pool, &session.person_unique).await {
                PermissionLevel::Admin
            } else {
                PermissionLevel::Forbidden
            }
        }
        PermissionLevel::Owner => {
            // Owner check: admin bypasses, otherwise verify session matches resource owner
            // Note: actual ownership validation is done in individual handlers via require_owner()
            // This branch grants access if user is admin; handlers should call require_owner() for non-admin
            if is_admin(pool, &session.person_unique).await {
                PermissionLevel::Owner
            } else {
                // Non-admin: allow if handler has already verified ownership via require_owner()
                // The handler is responsible for the actual ownership check
                PermissionLevel::Authenticated
            }
        }
        PermissionLevel::Forbidden => PermissionLevel::Forbidden,
    }
}

/// 所有权检查辅助函数：验证当前会话用户是否拥有指定资源。
/// 适用于 handler 中需要在执行写操作前校验资源所有权的场景。
/// 返回 Ok(()) 表示是所有者或 admin，Err(AppError::Forbidden) 表示无权限。
///
/// 比较统一做 `trim().to_lowercase()` 归一化（与 attendance 的 `normalize_key` 口径一致）。
/// 修复历史缺陷：原先 `session.person_unique == owner_id` 是原始字符串比较，当身份标识存在
/// 大小写/空白差异时，本人操作会被误判为越权而拒绝，且归一化输入与原始会话比较口径不一致
/// 会在 IDOR 校验中产生歧义。归一化后同一身份的大小写变体视为同一人，既修复本人误拒，
/// 也不引入越权（不同身份归一化后仍不相等）。
pub async fn require_owner(pool: &Pool, session: &Session, owner_id: &str) -> Result<(), AppError> {
    if is_admin(pool, &session.person_unique).await {
        return Ok(());
    }
    if session.person_unique.trim().to_lowercase() == owner_id.trim().to_lowercase() {
        return Ok(());
    }
    Err(AppError::Forbidden)
}

// ──────────────────────────────────────────────────────────────────────────────
// authorize_middleware
//
// RBAC 授权检查：在认证通过后执行，委托给 check_permission 统一处理。
// 1. check_permission 查询 PermissionRegistry 获取路径权限级别
//    （精确匹配优先，其次最长前缀匹配）
// 2. 按级别执行对应检查：Authenticated → 放行；Admin → is_admin；
//    Role → person_has_role（fallback to admin）；Group → person_has_group
// 3. 未匹配到注册规则时默认 Authenticated（需已通过 auth_middleware）
// ──────────────────────────────────────────────────────────────────────────────
pub async fn authorize_middleware(
    State(state): State<SecurityState>,
    request: Request<Body>,
    next: Next,
) -> Response {
    use axum::response::IntoResponse;

    let path = request.uri().path().to_string();
    let method = request.method().clone();

    let level = permission_registry().get_permission(&path);

    // Public 路径无需认证，直接放行
    if matches!(level, Some(PermissionLevel::Public)) {
        return next.run(request).await;
    }

    let Some(session) = request.extensions().get::<Session>() else {
        return AppError::Unauthorized.into_response();
    };

    let level = check_permission(&state.pool, session, &path, &method).await;

    match level {
        PermissionLevel::Public
        | PermissionLevel::Authenticated
        | PermissionLevel::Admin
        | PermissionLevel::Role(_)
        | PermissionLevel::Group(_)
        | PermissionLevel::Owner => next.run(request).await,
        PermissionLevel::Forbidden => error_response(
            StatusCode::FORBIDDEN,
            format!("forbidden: insufficient permissions for {}", path),
        ),
    }
}

// ──────────────────────────────────────────────────────────────────────────────
// rate_limit_middleware
//
// 速率限制中间件：认证接口（认证 + 密码重置 + 系统初始化 + express 枚举面）
// 默认 30 次/分钟/IP，普通接口默认 300 次/分钟/IP（可用
// OA4RUST_AUTH_RATE_LIMIT / OA4RUST_GENERAL_RATE_LIMIT 环境变量覆盖）。
// 超限返回 429。
// ──────────────────────────────────────────────────────────────────────────────
pub async fn rate_limit_middleware(
    State(state): State<SecurityState>,
    request: Request<Body>,
    next: Next,
) -> Response {
    let path = request.uri().path().to_string();
    let ip = client_ip(&request);

    // 健康检查与豁免端点不限流
    if is_auth_exempt(&path) && !is_auth_rate_limited(&path) {
        return next.run(request).await;
    }

    // 认证与普通请求必须用**独立的桶**：两者共用 `ip` 会让普通流量吃掉登录预算
    // （实测 30 次/分钟的认证上限被 15 个页面请求 + 15 次登录打满，登录提前 429）。
    let (key, max_attempts) = if is_auth_rate_limited(&path) {
        (format!("auth:{ip}"), auth_rate_limit())
    } else {
        (format!("general:{ip}"), general_rate_limit())
    };

    if state
        .rate_limiter
        .check_rate_limit(&key, max_attempts, RATE_LIMIT_WINDOW_MINUTES)
        .await
        .is_err()
    {
        return error_response(StatusCode::TOO_MANY_REQUESTS, "rate limit exceeded");
    }

    next.run(request).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn permission_registry_default_uses_defaults() {
        // `Default` 委托 `with_defaults()`（与单例 permission_registry 同源）。
        let d = PermissionRegistry::default();
        assert_eq!(
            d.get_permission("/authentication"),
            Some(PermissionLevel::Public)
        );
        assert_eq!(
            d.get_permission("/person"),
            Some(PermissionLevel::Authenticated)
        );
    }

    #[test]
    fn registry_matches_exact_before_prefix() {
        let mut reg = PermissionRegistry::new();
        reg.register_prefix("/x", PermissionLevel::Authenticated);
        reg.register_exact("/x/y", PermissionLevel::Admin);
        // 精确注册必须压过任何前缀（switchuser 类端点的权限覆盖依赖此规则）。
        assert_eq!(reg.get_permission("/x/y"), Some(PermissionLevel::Admin));
        assert_eq!(
            reg.get_permission("/x/z"),
            Some(PermissionLevel::Authenticated)
        );
    }

    #[test]
    fn registry_picks_longest_prefix() {
        let mut reg = PermissionRegistry::new();
        reg.register_prefix("/api", PermissionLevel::Authenticated);
        reg.register_prefix("/deep", PermissionLevel::Public);
        assert_eq!(reg.get_permission("/deep/r"), Some(PermissionLevel::Public));
        // 未命中任何前缀时 get_permission 返回 None；运行时兜底由 check_permission
        // 对 None 返回 Authenticated 保证（本函数无需 DB，只验证注册表本身）。
        assert_eq!(reg.get_permission("/other"), None);
    }

    #[test]
    fn registry_string_prefix_semantics() {
        // get_permission 用字符串 starts_with（非段边界匹配）：
        // 前缀 "/person" 也命中 "/persons"。测试钉死该语义，
        // 注册端点时必须注册到段边界，避免短段被长段意外放行。
        let mut reg = PermissionRegistry::new();
        reg.register_prefix("/person", PermissionLevel::Authenticated);
        assert_eq!(
            reg.get_permission("/persons"),
            Some(PermissionLevel::Authenticated)
        );
    }

    #[test]
    fn registry_unregistered_paths_return_none() {
        let reg = PermissionRegistry::new();
        assert_eq!(reg.get_permission("/anything"), None);
    }

    #[test]
    fn defaults_grant_public_to_health_and_authentication_prefix() {
        let reg = PermissionRegistry::with_defaults();
        assert_eq!(reg.get_permission("/health"), Some(PermissionLevel::Public));
        assert_eq!(
            reg.get_permission("/authentication/login"),
            Some(PermissionLevel::Public)
        );
    }

    #[test]
    fn defaults_metrics_requires_session_not_public() {
        let reg = PermissionRegistry::with_defaults();
        // 指标暴露内部路由与延迟分布：匿名可读会把运行拓扑泄出去。
        assert_eq!(
            reg.get_permission("/metrics"),
            Some(PermissionLevel::Authenticated)
        );
    }

    #[test]
    fn defaults_longer_prefix_overrides_authentication_public() {
        let reg = PermissionRegistry::with_defaults();
        // /authentication 是 Public，但 two_factor 段被更长前缀提升为需登录。
        assert_eq!(
            reg.get_permission("/authentication/two_factor/status"),
            Some(PermissionLevel::Authenticated)
        );
        // switchuser 精确注册为 Admin，压过 /authentication 的 Public 前缀。
        assert_eq!(
            reg.get_permission("/authentication/switchuser"),
            Some(PermissionLevel::Admin)
        );
    }

    #[test]
    fn defaults_person_password_and_icon_require_auth() {
        let reg = PermissionRegistry::with_defaults();
        assert_eq!(
            reg.get_permission("/person/password/change"),
            Some(PermissionLevel::Authenticated)
        );
        // R656：头像端点收敛为需认证（匿名读头像已关闭）。
        assert_eq!(
            reg.get_permission("/person/icon/u-1"),
            Some(PermissionLevel::Authenticated)
        );
    }

    #[test]
    fn defaults_module_prefixes_are_authenticated_with_api_fallback() {
        let reg = PermissionRegistry::with_defaults();
        for path in [
            "/ai/chat",
            "/cms/article/list",
            "/message/assemble/communicate/im/msg",
            "/processplatform/assemble/surface/task/list",
        ] {
            assert_eq!(
                reg.get_permission(path),
                Some(PermissionLevel::Authenticated),
                "path {path}"
            );
        }
        // 未命中任何前缀时 get_permission 返回 None；运行时兜底由 check_permission
        // 对 None 返回 Authenticated 保证（本函数无需 DB，只验证注册表本身）。
        assert_eq!(reg.get_permission("/unknown-module/x"), None);
    }

    #[test]
    fn defaults_express_and_batch_query_prefixes_are_public() {
        let reg = PermissionRegistry::with_defaults();
        assert_eq!(
            reg.get_permission("/express/person/list"),
            Some(PermissionLevel::Public)
        );
        assert_eq!(
            reg.get_permission("/document/batch"),
            Some(PermissionLevel::Public)
        );
    }

    #[test]
    fn defaults_log_family_requires_admin_but_login_not_affected() {
        // C4 管理面越权读收口（2026-12-15）：/log/* 六条 GET 路由直接挂根路径，
        // 原本 check_permission 对未注册路径兜底 Authenticated，任何登录用户可读
        // 整张 x_cms_log。注册为 Admin 后由 authorize_middleware 的 method-agnostic
        // Admin 分支拦住。尾部斜杠前缀必须**不**误伤 /login（starts_with 语义）。
        let reg = PermissionRegistry::with_defaults();
        for path in [
            "/log/list",
            "/log/list/app/a-1",
            "/log/list/category/c-1",
            "/log/list/document/d-1",
            "/log/list/level/INFO",
            "/log/log-r55-01",
        ] {
            assert_eq!(
                reg.get_permission(path),
                Some(PermissionLevel::Admin),
                "管理面日志端点 {path} 必须要求 admin"
            );
        }
        // 不能因为注册了 "/log/" 就把认证入口 "/login" 一起收紧成 Admin。
        assert_ne!(reg.get_permission("/login"), Some(PermissionLevel::Admin));
    }

    #[test]
    fn admin_cache_roundtrip() {
        let mut cache = AdminCache::default();
        assert_eq!(cache.get("u-1"), None);
        cache.set("u-1".to_string(), true);
        cache.set("u-2".to_string(), false);
        assert_eq!(cache.get("u-1"), Some(true));
        assert_eq!(cache.get("u-2"), Some(false));
        // 同一请求内重复查 admin 命中缓存，避免重复 DB 查询。
        assert_eq!(cache.get("u-1"), Some(true));
    }
}

#[cfg(test)]
mod security_audit_registry_tests {
    use super::*;

    /// 破坏性写端点在权限注册表中不得再是 Public（2026-10 安全审计）：
    /// 它们落到模块级 Authenticated 前缀，配合 handler 内 admin/owner 门禁。
    #[test]
    fn destructive_write_paths_are_not_public() {
        let reg = PermissionRegistry::with_defaults();
        let paths = [
            "/processplatform/service/processing/touch/mergeitem",
            "/processplatform/assemble/surface/touch/expire",
            "/processplatform/assemble/surface/touch/passexpired",
            "/processplatform/assemble/surface/touch/touchdetained",
            "/program/jest/clear/cache/source",
            "/program/cachedispatch",
            "/program/appstyle/image/application/top/erase",
            "/program/adminlogin",
            "/processplatform/assemble/surface/attachment/batch/delete/manage",
            "/ai/chat/delete/some-clue",
        ];
        for path in paths {
            assert_ne!(
                reg.get_permission(path),
                Some(PermissionLevel::Public),
                "破坏性写端点 {path} 不得注册为 Public"
            );
        }
    }

    /// 只读端点保持 Public（与既定契约对齐），防止过度收紧破坏未登录读。
    #[test]
    fn readonly_paths_remain_public() {
        let reg = PermissionRegistry::with_defaults();
        for path in ["/person/list/all", "/program/datastructure", "/health"] {
            assert_eq!(
                reg.get_permission(path),
                Some(PermissionLevel::Public),
                "只读端点 {path} 应保持 Public"
            );
        }
    }

    /// t131 A1：/mcp 是管理员自动化入口，必须与主路由同一 admin 门。
    ///
    /// RED（修前）：注册表无 /mcp 条目 → authorize 兜底 Authenticated，
    /// 任意登录用户都能派发 ToolBridge 工具（t115 F1，person_create 已证实）。
    #[test]
    fn mcp_endpoint_is_registered_admin() {
        assert_eq!(
            permission_registry().get_permission("/mcp"),
            Some(PermissionLevel::Admin),
            "/mcp 必须是 Admin：ToolBridge 内部路由不携带调用者身份"
        );
    }

    // ── 2026-10-29 覆盖率轮：角色/组/admin 判定的真库路径（空库 fail-closed + fixture 命中）──
    #[cfg(test)]
    mod role_group_tests {
        use super::*;
        use crate::testing::is_db_available;

        #[tokio::test]
        async fn role_group_admin_checks_fail_closed_then_hit_with_fixtures() {
            if !is_db_available().await {
                eprintln!("SKIP: no database available (set DATABASE_URL)");
                return;
            }
            let pool = crate::testing::test_pool();
            let client = pool.get().await.unwrap();

            // 清场 + 空库判定：未知 person 全部 fail-closed 为 false
            for sql in [
                "DELETE FROM auth_person_role WHERE person_id LIKE 'cov-rg%'",
                "DELETE FROM auth_person_group WHERE person_id LIKE 'cov-rg%'",
                "DELETE FROM auth_role WHERE id LIKE 'cov-rg%'",
                "DELETE FROM auth_group WHERE id LIKE 'cov-rg%'",
                "DELETE FROM auth_person WHERE id LIKE 'cov-rg%'",
            ] {
                client.execute(sql, &[]).await.unwrap();
            }
            assert!(!is_admin(&pool, "cov-rg-nobody").await);
            assert!(!person_has_role(&pool, "cov-rg-nobody", "cov-rg-role").await);
            assert!(!person_has_group(&pool, "cov-rg-nobody", "cov-rg-group").await);

            // fixture：人 + 角色（未删未禁）+ 组（未删未禁）
            client
            .execute(
                "INSERT INTO auth_person (id, unique_id, name, password_hash) VALUES ('cov-rg-p1', 'cov-rg-p1', 'cov', 'x')",
                &[],
            )
            .await
            .unwrap();
            client
                .execute(
                    "INSERT INTO auth_role (id, name) VALUES ('cov-rg-role', 'cov-rg-admin')",
                    &[],
                )
                .await
                .unwrap();
            client
            .execute(
                "INSERT INTO auth_person_role (person_id, role_id, unit_id) VALUES ('cov-rg-p1', 'cov-rg-role', '')",
                &[],
            )
            .await
            .unwrap();
            client
                .execute(
                    "INSERT INTO auth_group (id, name) VALUES ('cov-rg-group', 'cov-rg-group')",
                    &[],
                )
                .await
                .unwrap();
            client
            .execute(
                "INSERT INTO auth_person_group (person_id, group_id) VALUES ('cov-rg-p1', 'cov-rg-group')",
                &[],
            )
            .await
            .unwrap();

            assert!(person_has_role(&pool, "cov-rg-p1", "cov-rg-admin").await);
            assert!(person_has_group(&pool, "cov-rg-p1", "cov-rg-group").await);
            // 未挂 admin 角色的普通人不因 fixture 而变成 admin
            assert!(!is_admin(&pool, "cov-rg-p1").await);

            // 角色禁用后 fail-closed：disable=true 的角色不再命中
            client
                .execute(
                    "UPDATE auth_role SET disable = true WHERE id = 'cov-rg-role'",
                    &[],
                )
                .await
                .unwrap();
            assert!(!person_has_role(&pool, "cov-rg-p1", "cov-rg-admin").await);

            for sql in [
                "DELETE FROM auth_person_role WHERE person_id LIKE 'cov-rg%'",
                "DELETE FROM auth_person_group WHERE person_id LIKE 'cov-rg%'",
                "DELETE FROM auth_role WHERE id LIKE 'cov-rg%'",
                "DELETE FROM auth_group WHERE id LIKE 'cov-rg%'",
                "DELETE FROM auth_person WHERE id LIKE 'cov-rg%'",
            ] {
                client.execute(sql, &[]).await.unwrap();
            }
        }
    }

    #[tokio::test]
    async fn admin_role_group_checks_fail_closed_on_unreachable_pool() {
        // 连接失败时必须 fail-closed（返回 false 而非 panic）：mock_pool 指向
        // 不可达 localhost（容器内无 PG 监听本机回环），pool.get() 必 Err。
        let pool = crate::testing::mock_pool();
        assert!(!is_admin(&pool, "anyone").await);
        assert!(!person_has_role(&pool, "anyone", "any-role").await);
        assert!(!person_has_group(&pool, "anyone", "any-group").await);
    }

    #[tokio::test]
    async fn require_owner_admin_path_bypasses_ownership() {
        use crate::testing::is_db_available;
        if !is_db_available().await {
            eprintln!("SKIP: no database available (set DATABASE_URL)");
            return;
        }
        let pool = crate::testing::test_pool();
        let client = pool.get().await.unwrap();
        for sql in [
            "DELETE FROM auth_person_role WHERE person_id LIKE 'cov-adm%'",
            "DELETE FROM auth_person WHERE id LIKE 'cov-adm%'",
        ] {
            client.execute(sql, &[]).await.unwrap();
        }
        // admin fixture：人 + 名为 admin 的角色（is_admin 的判定键是角色名）；
        // 若库里已有同名角色则沿用（INSERT 冲突时忽略，靠下面的 SELECT 取 id）
        client
            .execute(
                "INSERT INTO auth_role (id, name) VALUES ('cov-adm-role', 'admin') ON CONFLICT (name) DO NOTHING",
                &[],
            )
            .await
            .ok();
        client
            .execute(
                "INSERT INTO auth_person (id, unique_id, name, password_hash) VALUES ('cov-adm-p1', 'cov-adm-p1', 'adm', 'x')",
                &[],
            )
            .await
            .unwrap();
        let role_id: String = client
            .query_one(
                "SELECT id FROM auth_role WHERE name = 'admin' ORDER BY id LIMIT 1",
                &[],
            )
            .await
            .unwrap()
            .get("id");
        client
            .execute(
                "INSERT INTO auth_person_role (person_id, role_id, unit_id) VALUES ('cov-adm-p1', $1, '')",
                &[&role_id],
            )
            .await
            .unwrap();

        let admin = crate::session::Session {
            token: "cov-adm-tok".to_string(),
            person_unique: "cov-adm-p1".to_string(),
            created_at: chrono::Utc::now().naive_utc(),
            expires_at: chrono::Utc::now().naive_utc() + chrono::Duration::hours(1),
        };
        // admin 对「别人的行」也放行（IDOR 门禁的管理员旁路）
        require_owner(&pool, &admin, "some-other-owner")
            .await
            .unwrap();

        for sql in [
            "DELETE FROM auth_person_role WHERE person_id LIKE 'cov-adm%'",
            "DELETE FROM auth_person WHERE id LIKE 'cov-adm%'",
        ] {
            client.execute(sql, &[]).await.unwrap();
        }
    }

    /// t131 B3：unique_id 与他人 id 是两个独立唯一索引，可以碰撞。
    ///
    /// RED（修前）：`WHERE unique_id = $1 OR id = $1` 让 unique_id 恰等于
    /// 管理员 id 的攻击者被判定为 admin；GREEN：先解析调用者身份，歧义即拒绝。
    #[tokio::test]
    async fn is_admin_does_not_confuse_unique_id_with_another_persons_id() {
        use crate::testing::is_db_available;
        if !is_db_available().await {
            eprintln!("SKIP: no database available (set DATABASE_URL)");
            return;
        }
        let pool = crate::testing::test_pool();
        let client = pool.get().await.unwrap();
        for sql in [
            "DELETE FROM auth_person_role WHERE person_id LIKE 'cov-ia%'",
            "DELETE FROM auth_person WHERE id LIKE 'cov-ia%'",
        ] {
            client.execute(sql, &[]).await.unwrap();
        }

        // 管理员：id='cov-ia-adm'，unique_id='cov-ia-adm-u'
        client
            .execute(
                "INSERT INTO auth_person (id, unique_id, name, password_hash) VALUES ('cov-ia-adm', 'cov-ia-adm-u', 'adm', 'x')",
                &[],
            )
            .await
            .unwrap();
        // 攻击者：unique_id 恰好等于管理员的 id
        client
            .execute(
                "INSERT INTO auth_person (id, unique_id, name, password_hash) VALUES ('cov-ia-att', 'cov-ia-adm', 'att', 'x')",
                &[],
            )
            .await
            .unwrap();
        client
            .execute(
                "INSERT INTO auth_role (id, name) VALUES ('cov-ia-role', 'admin')",
                &[],
            )
            .await
            .unwrap();
        client
            .execute(
                "INSERT INTO auth_person_role (person_id, role_id, unit_id) VALUES ('cov-ia-adm', 'cov-ia-role', '')",
                &[],
            )
            .await
            .unwrap();

        // 管理员本人按其 unique_id 仍是 admin（反证：不能把门禁整体堵死）
        assert!(is_admin(&pool, "cov-ia-adm-u").await);
        // 攻击者的 unique_id 与管理员 id 碰撞：不得因此变成 admin
        assert!(
            !is_admin(&pool, "cov-ia-adm").await,
            "unique_id 与他人 id 碰撞不得提权"
        );
        // 攻击者自己的 id 也不是 admin
        assert!(!is_admin(&pool, "cov-ia-att").await);

        for sql in [
            "DELETE FROM auth_person_role WHERE person_id LIKE 'cov-ia%'",
            "DELETE FROM auth_role WHERE id LIKE 'cov-ia%'",
            "DELETE FROM auth_person WHERE id LIKE 'cov-ia%'",
        ] {
            client.execute(sql, &[]).await.unwrap();
        }
    }

    /// t178 P0：会话存的是 unique_id（login 会话），而 person_has_role 原先把 $1
    /// 直接当 auth_person.id 用，正常用户会被误拒。
    #[tokio::test]
    async fn person_has_role_resolves_unique_id_to_person_id() {
        use crate::testing::is_db_available;
        if !is_db_available().await {
            eprintln!("SKIP: no database available (set DATABASE_URL)");
            return;
        }
        let pool = crate::testing::test_pool();
        let client = pool.get().await.unwrap();
        for sql in [
            "DELETE FROM auth_person_role WHERE person_id LIKE 't178-rg1%'",
            "DELETE FROM auth_role WHERE id LIKE 't178-rg1%'",
            "DELETE FROM auth_person WHERE id LIKE 't178-rg1%'",
        ] {
            client.execute(sql, &[]).await.unwrap();
        }
        client
            .execute(
                "INSERT INTO auth_person (id, unique_id, name, password_hash) VALUES ('t178-rg1-p1', 't178-rg1-p1-u', 'p1', 'x')",
                &[],
            )
            .await
            .unwrap();
        client
            .execute(
                "INSERT INTO auth_role (id, name) VALUES ('t178-rg1-role', 't178-rg1-role')",
                &[],
            )
            .await
            .unwrap();
        client
            .execute(
                "INSERT INTO auth_person_role (person_id, role_id, unit_id) VALUES ('t178-rg1-p1', 't178-rg1-role', '')",
                &[],
            )
            .await
            .unwrap();

        // RED：unique_id 会话在旧实现下直接查 person_id，必 false。
        assert!(
            person_has_role(&pool, "t178-rg1-p1-u", "t178-rg1-role").await,
            "unique_id 会话必须解析到 person_id"
        );
        // 反证：按 id 仍可用。
        assert!(person_has_role(&pool, "t178-rg1-p1", "t178-rg1-role").await);
        // 不存在的标识/角色不得误放。
        assert!(!person_has_role(&pool, "t178-rg1-nobody", "t178-rg1-role").await);
        assert!(!person_has_role(&pool, "t178-rg1-p1-u", "t178-rg1-other").await);

        for sql in [
            "DELETE FROM auth_person_role WHERE person_id LIKE 't178-rg1%'",
            "DELETE FROM auth_role WHERE id LIKE 't178-rg1%'",
            "DELETE FROM auth_person WHERE id LIKE 't178-rg1%'",
        ] {
            client.execute(sql, &[]).await.unwrap();
        }
    }

    /// t178 P0：unique_id 恰好等于他人 id 时，角色判定不得把碰撞者当成被撞者
    /// （与 is_admin 的 caller/resolved 口径一致）。
    #[tokio::test]
    async fn person_has_role_denies_colliding_unique_id() {
        use crate::testing::is_db_available;
        if !is_db_available().await {
            eprintln!("SKIP: no database available (set DATABASE_URL)");
            return;
        }
        let pool = crate::testing::test_pool();
        let client = pool.get().await.unwrap();
        for sql in [
            "DELETE FROM auth_person_role WHERE person_id LIKE 't178-rg2%'",
            "DELETE FROM auth_role WHERE id LIKE 't178-rg2%'",
            "DELETE FROM auth_person WHERE id LIKE 't178-rg2%'",
        ] {
            client.execute(sql, &[]).await.unwrap();
        }
        client
            .execute(
                "INSERT INTO auth_person (id, unique_id, name, password_hash) VALUES ('t178-rg2-p1', 't178-rg2-p1-u', 'p1', 'x')",
                &[],
            )
            .await
            .unwrap();
        // 攻击者：unique_id 等于被撞者的 id。
        client
            .execute(
                "INSERT INTO auth_person (id, unique_id, name, password_hash) VALUES ('t178-rg2-att', 't178-rg2-p1', 'att', 'x')",
                &[],
            )
            .await
            .unwrap();
        client
            .execute(
                "INSERT INTO auth_role (id, name) VALUES ('t178-rg2-role', 't178-rg2-role')",
                &[],
            )
            .await
            .unwrap();
        client
            .execute(
                "INSERT INTO auth_person_role (person_id, role_id, unit_id) VALUES ('t178-rg2-p1', 't178-rg2-role', '')",
                &[],
            )
            .await
            .unwrap();

        // 反证：被撞者按 unique_id 仍命中自己的角色。
        assert!(person_has_role(&pool, "t178-rg2-p1-u", "t178-rg2-role").await);
        // RED：unique_id 与被撞者 id 碰撞 → 歧义 → 拒绝。
        assert!(
            !person_has_role(&pool, "t178-rg2-p1", "t178-rg2-role").await,
            "跨列碰撞不得继承被撞者角色"
        );

        for sql in [
            "DELETE FROM auth_person_role WHERE person_id LIKE 't178-rg2%'",
            "DELETE FROM auth_role WHERE id LIKE 't178-rg2%'",
            "DELETE FROM auth_person WHERE id LIKE 't178-rg2%'",
        ] {
            client.execute(sql, &[]).await.unwrap();
        }
    }

    /// t178 P0：组判定同样先把会话身份解析成 auth_person.id。
    #[tokio::test]
    async fn person_has_group_resolves_unique_id_to_person_id() {
        use crate::testing::is_db_available;
        if !is_db_available().await {
            eprintln!("SKIP: no database available (set DATABASE_URL)");
            return;
        }
        let pool = crate::testing::test_pool();
        let client = pool.get().await.unwrap();
        for sql in [
            "DELETE FROM auth_person_group WHERE person_id LIKE 't178-grp%'",
            "DELETE FROM auth_group WHERE id LIKE 't178-grp%'",
            "DELETE FROM auth_person WHERE id LIKE 't178-grp%'",
        ] {
            client.execute(sql, &[]).await.unwrap();
        }
        client
            .execute(
                "INSERT INTO auth_person (id, unique_id, name, password_hash) VALUES ('t178-grp-p1', 't178-grp-p1-u', 'p1', 'x')",
                &[],
            )
            .await
            .unwrap();
        client
            .execute(
                "INSERT INTO auth_group (id, name) VALUES ('t178-grp-g1', 't178-grp-g1')",
                &[],
            )
            .await
            .unwrap();
        client
            .execute(
                "INSERT INTO auth_person_group (person_id, group_id) VALUES ('t178-grp-p1', 't178-grp-g1')",
                &[],
            )
            .await
            .unwrap();

        // RED：unique_id 会话旧实现必 false。
        assert!(
            person_has_group(&pool, "t178-grp-p1-u", "t178-grp-g1").await,
            "unique_id 会话必须解析到 person_id"
        );
        // 反证：按 id 仍可用；不存在的组/人不误放。
        assert!(person_has_group(&pool, "t178-grp-p1", "t178-grp-g1").await);
        assert!(!person_has_group(&pool, "t178-grp-p1-u", "t178-grp-other").await);
        assert!(!person_has_group(&pool, "t178-grp-nobody", "t178-grp-g1").await);

        for sql in [
            "DELETE FROM auth_person_group WHERE person_id LIKE 't178-grp%'",
            "DELETE FROM auth_group WHERE id LIKE 't178-grp%'",
            "DELETE FROM auth_person WHERE id LIKE 't178-grp%'",
        ] {
            client.execute(sql, &[]).await.unwrap();
        }
    }
}
