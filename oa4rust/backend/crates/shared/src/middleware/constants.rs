// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

// ──────────────────────────────────────────────────────────────────────────────
// 认证与速率限制豁免路径
//
// R12：健康检查端点及认证前置端点豁免认证，按精确路径匹配。
// 使用 `{param}` 段通配参数化端点（如验证码尺寸、凭证、OAuth code）。
// /reset/code|check|set 为 personal crate 的自服务密码重置流程，
// 必须在认证前置阶段可用，因此一并豁免。
// ──────────────────────────────────────────────────────────────────────────────
pub const AUTH_EXEMPT_PATHS: &[&str] = &[
    "/health",
    // 登录 / 登出 / 当前用户（契约路径 + 现有自造路径）
    "/authentication",
    "/authentication/login",
    "/authentication/logout",
    "/authentication/who",
    // organization_assemble_authentication 认证别名（o2server 行为对齐）
    "/organization/assemble/authentication/authentication",
    "/organization/assemble/authentication/authentication/mode",
    "/organization/assemble/authentication/authentication/captchaRSAPublicKey",
    "/organization/assemble/authentication/authentication/mockdeletetoget",
    "/organization/assemble/authentication/authentication/safe/logout",
    // 认证别名验证码（R8 不可解析族复核，2026-10-30）：委托 auth::code / auth::code_send，
    // 与 /authentication/code 同属认证前置，必须匿名可达（发送验证码）。
    "/organization/assemble/authentication/authentication/code",
    "/organization/assemble/authentication/authentication/code/credential/{credential}",
    // program_center 认证别名
    "/program/authentication",
    // 验证码
    "/authentication/captcha",
    "/authentication/captcha/width/{width}/height/{height}",
    "/authentication/code",
    "/authentication/code/credential/{credential}",
    // 绑定 / 扫码登录
    "/authentication/bind",
    "/authentication/bind/meta/{meta}",
    // 企微扫码登录回调：code 换 userid 后创建/更新人员并签发会话（A4 批定性为
    // 认证前置族，必须匿名可达；一次性 code 由企微 OAuth 侧验证，等价外部门）。
    "/qiyeweixin/update/person/detail/{code}",
    // OAuth 授权与回调
    "/authentication/oauth",
    "/authentication/oauth/list",
    "/authentication/oauth/qywx/config",
    "/authentication/oauth/dingding/config",
    "/authentication/oauth/name/{name}",
    "/authentication/oauth/login/qywx/code/{code}",
    "/authentication/oauth/login/dingding/code/{code}",
    "/authentication/oauth/login/name/{name}/code/{code}/redirecturi/{redirectUri}",
    "/authentication/oauth/bind/name/{name}/code/{code}/redirecturi/{redirectUri}",
    // 会话刷新
    "/authentication/refresh",
    // 验证码校验
    "/secret/captcha/verify",
    // 密码重置流程
    "/reset/check/credential/{credential}",
    "/reset/check/password/{password}",
    "/reset/code/credential/{credential}",
    "/reset",
    "/reset/password/anonymous",
    // personal crate 自服务密码重置流程（认证前置阶段）
    "/reset/code",
    "/reset/check",
    "/reset/set",
    // ── o2server 契约路径别名豁免镜像（2026-10-24 R1，OA-P0-1 收口）────────
    // /organization/assemble/personal/* 是 Java 契约基路径，Rust 侧由
    // personal / empower / personal_extend 三个 crate 的 contract alias 路由
    // 原样委托同一 handler（旧路径 /person/*、/reset/* 行为零变化）。
    // 以下每条都是旧路径豁免状态的镜像：旧路径匿名可达，别名必须同权，
    // 否则契约客户端（匿名注册/重置/自定义字段读取）会平白吃 401。
    // 双锁一致性（豁免 ⟺ 注册表 Public）见 rbac.rs 同批补齐的 6 条前缀。
    // ⚠️ 不含 custom/{name}/mockdeletetoget 与 definition/{name}/mockdeletetoget：
    // 这两条旧径本身就没进豁免表（要登录），别名跟着要登录——给别名加豁免
    // 会让它比旧径更宽松，那是弱化不是对齐。
    "/organization/assemble/personal/reset",
    "/organization/assemble/personal/reset/check/credential/{credential}",
    "/organization/assemble/personal/reset/code/credential/{credential}",
    "/organization/assemble/personal/reset/password/anonymous",
    "/organization/assemble/personal/regist",
    "/organization/assemble/personal/custom/{name}",
    "/organization/assemble/personal/custom/manager/person/{person}/name/{name}",
    "/organization/assemble/personal/custom/manager/person/{person}/name/{name}/mockputtopost",
    "/organization/assemble/personal/definition/{name}",
    "/organization/assemble/personal/definition/{name}/mockputtopost",

    "/organization/assemble/personal/person/icon",
    "/organization/assemble/personal/person/icon/mockputtopost",
    // 系统初始化（仅系统未初始化时；见 system_uninitialized）
    "/secret/check",
    "/secret/set",
    "/secret/set/cancel",
    // 注册（匿名访问）
    "/person/regist",
    // group queries
    "/group/has/role",
    "/group/list",
    "/group/list/group/sub/direct",
    "/group/list/group/sub/direct/object",
    "/group/list/group/sub/nested",
    "/group/list/group/sub/nested/object",
    "/group/list/group/sup/direct",
    "/group/list/group/sup/direct/object",
    "/group/list/group/sup/nested",
    "/group/list/group/sup/nested/object",
    "/group/list/group/tree",
    "/group/list/identity",
    "/group/list/identity/object",
    "/group/list/object",
    "/group/list/person",
    "/group/list/person/object",
    // person queries
    "/person/custom/{name}",
    "/person/custom/manager/person/{person}/name/{name}",
    "/person/custom/manager/person/{person}/name/{name}/mockputtopost",
    "/person/definition/{name}",
    "/person/definition/{name}/mockputtopost",
    "/person/detail/{flag}",
    "/person/has/role",
    "/person/list",
    "/person/list/group",
    "/person/list/group/object",
    "/person/list/identity",
    "/person/list/identity/object",
    "/person/list/login/after",
    "/person/list/login/after/object",
    "/person/list/login/recent",
    "/person/list/login/recent/object",
    "/person/list/object",
    "/person/list/pair/identity",
    "/person/list/person/sub/direct",
    "/person/list/person/sub/direct/object",
    "/person/list/person/sub/nested",
    "/person/list/person/sub/nested/object",
    "/person/list/person/sup/direct",
    "/person/list/person/sup/direct/object",
    "/person/list/person/sup/nested",
    "/person/list/person/sup/nested/object",
    "/person/list/role",
    "/person/list/role/object",
    "/person/list/unit/sub/direct",
    "/person/list/unit/sub/direct/like",
    "/person/list/unit/sub/direct/like/object",
    "/person/list/unit/sub/direct/object",
    "/person/list/unit/sub/nested",
    "/person/list/unit/sub/nested/like",
    "/person/list/unit/sub/nested/like/object",
    "/person/list/unit/sub/nested/object",
    // role queries
    "/role/list",
    "/role/list/object",
    "/role/list/person",
    "/role/list/person/object",
    // unit queries
    "/unit/check/unit/has/identity",
    "/unit/check/unit/has/person",
    "/unit/check/unit/has/unit",
    "/unit/identity/level",
    "/unit/identity/level/object",
    "/unit/identity/type",
    "/unit/identity/type/object",
    "/unit/list/identity",
    "/unit/list/identity/object",
    "/unit/list/identity/sup/nested",
    "/unit/list/identity/sup/nested/object",
    "/unit/list/level",
    "/unit/list/level/name/object",
    "/unit/list/level/object",
    "/unit/list/object",
    "/unit/list/person",
    "/unit/list/person/object",
    "/unit/list/person/sup/nested",
    "/unit/list/person/sup/nested/object",
    "/unit/list/types",
    "/unit/list/types/object",
    "/unit/list/unitduty",
    "/unit/list/unitduty/object",
    // R401J200 豁免扩展：只读查询端点
    // attendance 只读查询（无需认证）
    "/attendance/assemble/control/attendanceworkplancalendar",
    "/attendance/assemble/control/attendanceworkplancalendar/list",
    "/attendance/assemble/control/attendanceconfig",
    "/attendance/assemble/control/attendanceconfig/list",
    "/attendance/assemble/control/attendancestatistical",
    "/attendance/assemble/control/attendancestatistical/total",
    // processplatform 只读查询（工作统计、列表）
    "/processplatform/assemble/surface/work/count",
    "/processplatform/assemble/surface/work/count/application/{applicationFlag}",
    "/processplatform/assemble/surface/work/count/process/{processFlag}",
    "/processplatform/assemble/surface/work/list",
    "/processplatform/assemble/surface/work/list/identity/{identity}",
    "/processplatform/assemble/surface/work/list/person/{person}",
    "/processplatform/assemble/surface/work/list/unit/{unit}",
    "/processplatform/assemble/surface/work/list/application/{applicationFlag}",
    "/processplatform/assemble/surface/work/list/process/{processFlag}",
    // bbs 只读查询（论坛、帖子）
    "/bbs/assemble/control/bbsforum",
    "/bbs/assemble/control/bbsforum/list",
    "/bbs/assemble/control/bbsforum/{id}",
    "/bbs/assemble/control/bbstopic",
    "/bbs/assemble/control/bbstopic/list",
    "/bbs/assemble/control/bbstopic/{id}",
    // meeting 只读查询（会议列表、详情）
    "/meeting/assemble/control/meeting/list",
    "/meeting/assemble/control/meeting/coming",
    "/meeting/assemble/control/meeting/coming/list",
    "/meeting/assemble/control/meeting/calendar",
    "/meeting/assemble/control/meeting/calendar/list",
    // message 只读查询（消息列表）
    "/message/assemble/communicate/message",
    "/message/assemble/communicate/message/list",
    "/message/assemble/communicate/message/{id}",
    "/message_assemble_communicate/message",
    "/message_assemble_communicate/message/list",
    "/message_assemble_communicate/message/{id}",
    // file 只读查询（文件信息）
    "/file/assemble/control/fileinfo",
    "/file/assemble/control/fileinfo/list",
    "/file/assemble/control/fileinfo/{id}",
    // query 只读查询（查询设计、视图）
    "/queryview",
    "/queryview/{id}",
    "/queryview/table/list/{id}",
    "/queryview/stat/list",
    // cms 只读查询（内容管理）
    "/cms/assemble/control/cmsdocument",
    "/cms/assemble/control/cmsdocument/list",
    "/cms/assemble/control/cmsdocument/{id}",
    "/cms/assemble/control/cmsview",
    "/cms/assemble/control/cmsview/list",
    // general 只读查询
    "/general/assemble/control/invoice",
    "/general/assemble/control/invoice/list",
    "/general/assemble/control/invoice/{id}",
    // neural 只读查询
    "/neural",
    "/neural/list",
    "/neural/{id}",
    // ── plan006 U5 扩展：R401J200 豁免追加 ──
    // processplatform 扩展：附件/文件/可用流程/可用身份/字典
    "/processplatform/assemble/surface/attachment/list/task/{taskId}",
    "/processplatform/assemble/surface/work/list/application/{applicationFlag}/process/{processFlag}",
    "/processplatform/assemble/surface/work/list/process/{processFlag}/person/{person}",
    "/processplatform/assemble/surface/available/work/identity",
    "/processplatform/assemble/surface/available/work/person",
    "/processplatform/assemble/surface/available/work/unit",
    "/processplatform/assemble/surface/available/work/application/{applicationFlag}",
    "/processplatform/assemble/surface/available/work/process/{processFlag}",
    "/processplatform/assemble/surface/work/list/activity/{activityId}",
    "/processplatform/assemble/surface/application/list",
    "/processplatform/assemble/surface/process/list/person/{person}",
    "/processplatform/assemble/surface/process/list/unit/{unit}",
    "/processplatform/assemble/surface/task/list/identity/{identity}",
    "/processplatform/assemble/surface/task/list/person/{person}",
    "/processplatform/assemble/surface/task/list/unit/{unit}",
    "/processplatform/assemble/surface/task/list/activity/{activityId}",
    "/processplatform/assemble/surface/task/list/all",
    "/processplatform/assemble/surface/workorworkcompleted/list",
    "/processplatform/assemble/surface/workorworkcompleted/list/identity/{identity}",
    "/processplatform/assemble/surface/workorworkcompleted/list/person/{person}",
    "/processplatform/assemble/surface/workorworkcompleted/list/unit/{unit}",
    "/processplatform/assemble/surface/workorworkcompleted/list/application/{applicationFlag}",
    "/processplatform/assemble/surface/workorworkcompleted/list/process/{processFlag}",
    "/processplatform/assemble/surface/archive/list/identity/{identity}",
    "/processplatform/assemble/surface/archive/list/person/{person}",
    "/processplatform/assemble/surface/archive/list/unit/{unit}",
    "/processplatform/assemble/surface/archive/list/application/{applicationFlag}",
    "/processplatform/assemble/surface/archive/list/process/{processFlag}",
    // cms 只读查询扩展
    "/cms/assemble/control/cmsapplication",
    "/cms/assemble/control/cmsapplication/list",
    "/cms/assemble/control/cmsapplication/{id}",
    "/cms/assemble/control/cmscategory",
    "/cms/assemble/control/cmscategory/list",
    "/cms/assemble/control/cmscategory/{id}",
    "/cms/assemble/control/cmsdocumentcategory/list",
    "/cms/assemble/control/cmspagedocument/view/{viewId}/category/{categoryId}",
    "/cms/assemble/control/cmspagedocument/view/{viewId}",
    // file 只读查询扩展
    "/file/assemble/control/file/list/folder/{folderId}",
    "/file/assemble/control/file/list/person/{personId}",
    "/file/assemble/control/file/list/unit/{unitId}",
    "/file/assemble/control/file/list/recent",
    "/file/assemble/control/file/list/type/{type}",
    "/file/assemble/control/folder/list/{parentId}",
    "/file/assemble/control/folder/list/root",
    "/file/assemble/control/file/reference/list/{referenceId}",
    // queryview 只读查询扩展
    "/queryview/list/query/{queryFlag}",
    "/queryview/list/application/{applicationFlag}",
    "/queryview/view/list",
    "/queryview/view/list/application/{applicationFlag}",
    "/queryview/table/list/{id}/list/{listId}/prev/{count}",
    "/queryview/table/list/{id}/list/{listId}/next/{count}",
    "/queryview/search/list/{viewFlag}/query/{queryFlag}",
    // calendar 只读查询
    "/calendar/assemble/control/event",
    "/calendar/assemble/control/event/list",
    "/calendar/assemble/control/event/{id}",
    "/calendar/assemble/control/event/list/person/{personId}",
    "/calendar/assemble/control/event/list/unit/{unitId}",
    "/calendar/assemble/control/event/list/range/{start}/{end}",
    "/calendar/assemble/control/calendar",
    "/calendar/assemble/control/calendar/list",
    "/calendar/assemble/control/calendar/{id}",
    "/calendar/assemble/control/calendar/person/{personId}",
    "/calendar/assemble/control/period/list",
    "/calendar/assemble/control/period/list/person/{personId}",
    "/calendar/assemble/control/period/list/unit/{unitId}",
    "/calendar/assemble/control/period/list/application/{applicationFlag}",
    // meeting 只读查询扩展
    "/meeting/assemble/control/meeting/{id}/list",
    "/meeting/assemble/control/meeting/list/person/{personId}",
    "/meeting/assemble/control/meeting/list/unit/{unitId}",
    "/meeting/assemble/control/meeting/list/room/{roomId}",
    "/meeting/assemble/control/meeting/room",
    "/meeting/assemble/control/meeting/room/list",
    "/meeting/assemble/control/meeting/room/{id}",
    "/meeting/assemble/control/mroom/list",
    "/meeting/assemble/control/mroom/list/identity/{identity}",
    // bbs 只读查询扩展
    "/bbs/assemble/control/bbsforum/{id}/topic/list",
    "/bbs/assemble/control/bbstopic/{id}/reply/list",
    "/bbs/assemble/control/bbstopic/list/forum/{forumId}",
    "/bbs/assemble/control/bbstopic/list/person/{personId}",
    "/bbs/assemble/control/bbstopic/list/recent",
    "/bbs/assemble/control/bbsreply/list/topic/{topicId}",
    "/bbs/assemble/control/bbsreply/list/person/{personId}",
    "/bbs/assemble/control/bbsreply/list/recent",
    // message 只读查询扩展
    "/message/assemble/communicate/message/list/person/{personId}",
    "/message/assemble/communicate/message/list/sender/{senderId}",
    "/message/assemble/communicate/message/list/type/{type}",
    "/message/assemble/communicate/message/list/recent",
    "/message/assemble/communicate/message/list/unread",
    "/message/assemble/communicate/instant/list",
    "/message/assemble/communicate/instant/list/person/{personId}",
    "/message/assemble/communicate/instant/list/sender/{senderId}",
    "/message/assemble/communicate/instant/list/recent",
    "/message/assemble/communicate/instant/list/unread",
    "/message/assemble/communicate/mass/list",
    "/message/assemble/communicate/mass/list/person/{personId}",
    "/message/assemble/communicate/mass/list/sender/{senderId}",
    "/message/assemble/communicate/mass/list/type/{type}",
    "/message/assemble/communicate/mass/list/recent",
    // program_center 只读查询
    "/program/applications",
    "/program/applications/list",
    // NOTE: /program/application/{id} intentionally NOT listed here —
    // the {id} wildcard matches any segment (e.g. "create"), incorrectly exempting
    // write endpoints. Use the permission registry (rbac.rs) which has a proper
    // prefix entry for program_center (Authenticated) instead.
    "/program/center/applications",
    "/program/center/applications/list",
    "/program/application/{id}/deploy",
    "/program/application/{id}/deploy/list",
    "/program/deploy/list",
    "/program/deploy/list/application/{applicationFlag}",
    "/program/deploy/list/person/{personId}",
    "/program/deploy/list/unit/{unitId}",
    "/program/deploy/list/application/{applicationFlag}/person/{personId}",
    "/program/deploy/list/application/{applicationFlag}/unit/{unitId}",
    "/program/session/list/application/{applicationFlag}",
    "/program/session/list/person/{personId}",
    "/program/session/list/unit/{unitId}",
    "/program/session/list/all",
    // general 只读查询扩展
    "/general/assemble/control/invoice/list/person/{personId}",
    "/general/assemble/control/invoice/list/unit/{unitId}",
    "/general/assemble/control/invoice/list/application/{applicationFlag}",
    "/general/assemble/control/securityclearance/list",
    "/general/assemble/control/securityclearance/list/person/{personId}",
    "/general/assemble/control/securityclearance/list/unit/{unitId}",
    "/general/assemble/control/securityclearance/list/type/{type}",
];

// 认证类端点（计入 10 次/分钟/IP 的认证限流）。
// 精确限流仅限"明文凭证尝试"：登录契约路径（POST /authentication）
// 与其自造别名（/authentication/login）；以及密码重置与初始化端点（前缀）。
// 2026-10-30：org_auth 契约别名 `/organization/assemble/authentication/
// authentication` 原样委托 auth::login（post(auth::login)），此前不在本名单，
// rate_limit_middleware 对「豁免且未列限流」直接跳过 ⇒ 该别名成为无上限的登录
// 暴力破解入口。补入精确名单，与契约路径 POST /authentication 等权。
pub const AUTH_RATE_LIMIT_EXACT: &[&str] = &[
    "/authentication",
    "/authentication/login",
    // 四轮 §三.7：注册与验证码校验显式公开后必须限流，否则匿名侧变成
    // 无上限批量建号 / 验证码暴力枚举（rate_limit_middleware 对「豁免且未列限流」直接跳过）。
    "/person/regist",
    // 契约别名同限流（2026-10-24 R1）：匿名面等权，防批量建号/验证码枚举
    "/organization/assemble/personal/regist",
    // org_auth 登录契约别名同限流（2026-10-30）：委托 auth::login，防绕行
    "/organization/assemble/authentication/authentication",
    "/secret/captcha/verify",
];
pub const AUTH_RATE_LIMIT_PREFIXES: &[&str] = &[
    "/authentication/code",
    "/authentication/two",        // 双因素登录
    "/authentication/safe",       // 安全注销
    "/authentication/switchuser", // 用户切换
    "/person/regist/code",        // 注册验证码发送
    // 认证别名验证码同限流（2026-10-30）：委托 auth::code，匿名可达必须防枚举
    "/organization/assemble/authentication/authentication/code",
    // 契约别名同限流（2026-10-24 R1）
    "/organization/assemble/personal/regist/code",
    "/organization/assemble/personal/reset",
    "/reset",
    "/secret/check",
    "/secret/set",
    "/secret/cancel",
    // express 批量查询：无认证但需速率限制防枚举
    "/express/person",
    "/express/unit",
    "/express/identity",
    "/express/group",
    "/express/role",
];

// 系统初始化端点：仅当系统未初始化（auth_person 无任何未删除的未锁定用户）时豁免认证
// 四轮 §三.7 补齐销毁侧：`path_matches` 按段数相等匹配，`/secret/set` 不吞
// `/secret/set/cancel`，所以少列一条就等于让「删掉初始化密钥」这一 GET 永久匿名可达，
// 只剩 handler 体内 `has_person` 一道锁（全库用户锁定/软删的维护态下那道锁也会失效）。
pub const SECRET_INIT_PATHS: &[&str] = &[
    "/secret/check",
    "/secret/set",
    "/secret/set/cancel",
];

// ── 速率限制（轮72）────────────────────────────────────────────────────
// 历史上 AUTH/GENERAL 均为 10000/分钟（等于不设防），与注释「10 次/分钟」不符，
// 登录暴力破解防护实际失效。现为真实限额：认证端点 30 次/分钟/IP（登录有验证码
// 兜底，E2E/联调多次登录仍有余量），普通端点 300 次/分钟/IP。可用环境变量覆盖
// （压测/应急放开），未设置或非法值时用默认。
pub fn auth_rate_limit() -> i32 {
    env_var_or("OA4RUST_AUTH_RATE_LIMIT", 30)
}

pub fn general_rate_limit() -> i32 {
    env_var_or("OA4RUST_GENERAL_RATE_LIMIT", 300)
}

fn env_var_or(name: &str, default: i32) -> i32 {
    std::env::var(name)
        .ok()
        .and_then(|v| v.trim().parse().ok())
        .filter(|&v| v > 0)
        .unwrap_or(default)
}

pub const RATE_LIMIT_WINDOW_MINUTES: i64 = 1;

/// Deprecated: these prefixes no longer require admin writes.
/// Kept for reference during migration period.
#[allow(dead_code)]
pub const ADMIN_WRITE_DEPRECATED_PREFIXES: &[&str] = &[
    "/ai",
    "/cms",
    "/correlation",
    "/file",
    "/program",
    "/query",
    "/bbs",
    "/meeting",
    "/message",
    "/processplatform",
    "/portal",
];

pub const ADMIN_WRITE_PREFIXES: &[&str] = &[
    "/person",
    "/unit",
    "/role",
    "/group",
    "/organization/person",
    "/organization/group",
    // o2server 契约路径别名（2026-10-24 R1）：/organization/assemble/personal/*
    // 的写操作与旧路径 /person/* 同权——旧径写要 admin，别名也要，
    // 否则契约客户端可绕过 admin 门禁（自服务的改密/头像两支由
    // requires_admin 内的例外条款同权豁免，见 security.rs）。
    "/organization/assemble/personal",
];

// plan006 U5 前缀豁免：覆盖带动态路径段的只读查询端点
// 与 PERMISSION_REGISTRY Public 前缀对齐，确保 auth_middleware 豁免生效
pub const AUTH_EXEMPT_PREFIXES: &[&str] = &[
    "/processplatform/assemble/surface/application/list",
    "/processplatform/assemble/surface/control/workorworkcompleted",
    "/processplatform/assemble/surface/readrecord/list",
    "/processplatform/assemble/surface/record/list",
    "/processplatform/assemble/surface/sign/list",
    "/processplatform/assemble/surface/work/count",
    "/program/datastructure",
    "/program/dingding/get/callback",
    "/program/market/cloud/unit/is/vip",
    "/program/market/installed/version",
    "/person/list/all",
    "/unit/list/all",
    "/person/nick/name",
    "/calendar/assemble/control/calendar/follow",
    "/attendance/assemble/control/dingdingstatistic",
    "/attendance/assemble/control/qywxstatistic",
    "/meeting/assemble/control/config/system",
];

// ── 豁免排除列表（A5 批，2026-10-29）─────────────────────────────────────────
// 通配段碰撞：下面这些路径会被上方含 `{param}` 的豁免条目「本意给只读详情的
// {id}」错误地匿名放行（如 `/general/.../invoice/{id}` 把 `/invoice/create`
// 的 create 当成 id 段）。它们要么是写路由（体内已有门，但中间件层应先拦住），
// 要么是应该走注册表 Public 判定而非通配豁免的只读端点。逐条精确点名排除，
// 不让通配豁免成为第二条匿名入口。
pub const AUTH_EXEMPT_BLOCKED_PATHS: &[&str] = &[
    // general invoice：写路由，豁免只应覆盖 invoice/{id} 详情读
    "/general/assemble/control/invoice/create",
    "/general/assemble/control/invoice/upload",
    // meeting：写路由，豁免只应覆盖 meeting/{id} 详情读
    "/meeting/assemble/control/meeting/create",
    // queryview：写方法但只读的查询端点，匿名可达只应来自 rbac Public 注册，
    // 不应靠 `/queryview/{id}` 的通配碰撞
    "/queryview/search",
    "/queryview/morelikethis",
    // queryview/list：B6 惰性豁免条目——注册表 Authenticated 要求登录，
    // 删除显式豁免后仍被 `{id}` 通配覆盖，精确阻断使「豁免失效」与注册表一致。
    "/queryview/list",
];
