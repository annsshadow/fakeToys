// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// o2server 契约路径别名登记表（2026-10-24 R1，OA-P0-1 收口）
//
// `/organization/assemble/personal/*` 是 Java 契约
// （scripts/all_java_handlers.json 的 x_organization_assemble_personal，76 条）
// 的基路径；Rust 前端一直调 `/person/*` 与 `/reset/*`。
// 个人/empower/personal_extend 三个 crate 把契约路径**原样委托同一 handler**
// （路由层），本表是那份委托的权威登记，同时是中间件四张表
// （constants.rs 豁免/限流/admin、rbac.rs 权限注册表）镜像覆盖的判据来源。
//
// 两个测试消费本表：
//   - 本 crate 的 contract_alias_parity_tests（security.rs 尾部）：中间件判定 parity
//   - oa4rust 的 tests/contract_alias_parity.rs：全栈 oneshot 状态码 parity
//
// 由 Temp/r1_gen_aliases.py 从契约 JSON + 已注册路由生成，勿手改。
// 契约 76 条 − 3 条有意不映射 = 73 对：
//   - GET regist|reset/check/password/{password}（2 条）：口令入 URL 的旧形态，
//     Rust 侧已按「十类功能1 安全重设计」改 POST body，别名回 GET 是安全回退；
//   - POST custom/{name}/mockputtopost（1 条）：与 organization_assemble_personal
//     既有路由 custom/{id}/mockputtopost 同形，双注册会 axum panic。

/// (别名方法, 别名路径, 旧方法, 旧路径)
///
/// 两个方法都记：契约 PUT 常落在旧径的 POST（mockputtopost 约定）上，
/// 中间件的 admin 写判定按**各自真实方法**做。
pub const CONTRACT_ALIAS_PAIRS: &[(&str, &str, &str, &str)] = &[
    ("GET", "/organization/assemble/personal/custom/manager/person/{person}/name/{name}", "GET", "/person/custom/manager/person/{person}/name/{name}"),
    ("PUT", "/organization/assemble/personal/custom/manager/person/{person}/name/{name}", "PUT", "/person/custom/manager/person/{person}/name/{name}"),
    ("POST", "/organization/assemble/personal/custom/manager/person/{person}/name/{name}/mockputtopost", "POST", "/person/custom/manager/person/{person}/name/{name}/mockputtopost"),
    ("DELETE", "/organization/assemble/personal/custom/{name}", "DELETE", "/person/custom/{name}"),
    ("GET", "/organization/assemble/personal/custom/{name}", "GET", "/person/custom/{name}"),
    ("PUT", "/organization/assemble/personal/custom/{name}", "PUT", "/person/custom/{name}"),
    ("GET", "/organization/assemble/personal/custom/{name}/mockdeletetoget", "GET", "/person/custom/{name}/mockdeletetoget"),
    ("DELETE", "/organization/assemble/personal/definition/{name}", "DELETE", "/person/definition/{name}"),
    ("GET", "/organization/assemble/personal/definition/{name}", "GET", "/person/definition/{name}"),
    ("PUT", "/organization/assemble/personal/definition/{name}", "PUT", "/person/definition/{name}"),
    ("GET", "/organization/assemble/personal/definition/{name}/mockdeletetoget", "GET", "/person/definition/{name}/mockdeletetoget"),
    ("POST", "/organization/assemble/personal/definition/{name}/mockputtopost", "POST", "/person/definition/{name}/mockputtopost"),
    ("GET", "/organization/assemble/personal/empower/list/person/{flag}", "GET", "/person/empower/list/person/{flag}"),
    ("GET", "/organization/assemble/personal/empower/list/{id}/next/{count}", "GET", "/person/empower/list/{id}/next/{count}"),
    ("GET", "/organization/assemble/personal/empower/list/{id}/prev/{count}", "GET", "/person/empower/list/{id}/prev/{count}"),
    ("GET", "/organization/assemble/personal/empower/manager/{id}/mockdeletetoget", "GET", "/person/empower/manager/{id}/mockdeletetoget"),
    ("POST", "/organization/assemble/personal/empower/manager/{id}/mockputtopost", "POST", "/person/empower/manager/{id}/mockputtopost"),
    ("GET", "/organization/assemble/personal/empower/{id}/mockdeletetoget", "GET", "/person/empower/{id}/mockdeletetoget"),
    ("POST", "/organization/assemble/personal/empower/{id}/mockputtopost", "POST", "/person/empower/{id}/mockputtopost"),
    ("POST", "/organization/assemble/personal/empowerlog/list/currentperson/paging/{page}/size/{size}", "POST", "/person/empowerlog/list/currentperson/paging/{page}/size/{size}"),
    ("POST", "/organization/assemble/personal/empowerlog/list/to/currentperson/paging/{page}/size/{size}", "POST", "/person/empowerlog/list/to/currentperson/paging/{page}/size/{size}"),
    ("GET", "/organization/assemble/personal/empowerlog/list/{id}/next/{count}", "GET", "/person/empowerlog/list/{id}/next/{count}"),
    ("GET", "/organization/assemble/personal/empowerlog/list/{id}/prev/{count}", "GET", "/person/empowerlog/list/{id}/prev/{count}"),
    ("POST", "/organization/assemble/personal/empowerlog/manager/list/paging/{page}/size/{size}", "POST", "/person/empowerlog/manager/list/paging/{page}/size/{size}"),
    ("DELETE", "/organization/assemble/personal/empowerlog/{id}", "DELETE", "/person/empowerlog/{id}"),
    ("GET", "/organization/assemble/personal/empowerlog/{id}/mockdeletetoget", "GET", "/person/empowerlog/{id}/mockdeletetoget"),
    ("GET", "/organization/assemble/personal/exmail", "GET", "/person/exmail"),
    ("POST", "/organization/assemble/personal/exmail", "POST", "/person/exmail"),
    ("GET", "/organization/assemble/personal/exmail/list/title/passive", "GET", "/person/exmail/list/title/passive"),
    ("GET", "/organization/assemble/personal/exmail/new/count", "GET", "/person/exmail/new/count"),
    ("GET", "/organization/assemble/personal/exmail/new/count/passive", "GET", "/person/exmail/new/count/passive"),
    ("GET", "/organization/assemble/personal/exmail/sso", "GET", "/person/exmail/sso"),
    ("GET", "/organization/assemble/personal/icon/{person}", "GET", "/person/icon/{person}"),
    ("PUT", "/organization/assemble/personal/password", "PUT", "/person/password"),
    ("POST", "/organization/assemble/personal/password/mockputtopost", "POST", "/person/password/mockputtopost"),
    ("GET", "/organization/assemble/personal/person", "GET", "/person"),
    ("PUT", "/organization/assemble/personal/person", "PUT", "/person"),
    ("POST", "/organization/assemble/personal/person/icon", "POST", "/person/icon"),
    ("POST", "/organization/assemble/personal/person/icon/mockputtopost", "POST", "/person/icon/mockputtopost"),
    ("POST", "/organization/assemble/personal/person/mockputtopost", "POST", "/person/mockputtopost"),
    ("PUT", "/organization/assemble/personal/person/password", "PUT", "/person/password"),
    ("POST", "/organization/assemble/personal/person/password/mockputtopost", "POST", "/person/password/mockputtopost"),
    ("POST", "/organization/assemble/personal/regist", "POST", "/person/regist"),
    ("GET", "/organization/assemble/personal/regist/captcha/width/{width}/height/{height}", "GET", "/person/regist/captcha/width/{width}/height/{height}"),
    ("GET", "/organization/assemble/personal/regist/check/mobile/{mobile}", "GET", "/person/regist/check/mobile/{mobile}"),
    ("GET", "/organization/assemble/personal/regist/check/name/{name}", "GET", "/person/regist/check/name/{name}"),
    ("GET", "/organization/assemble/personal/regist/code/mobile/{mobile}", "GET", "/person/regist/code/mobile/{mobile}"),
    ("GET", "/organization/assemble/personal/regist/mode", "GET", "/person/regist/mode"),
    ("PUT", "/organization/assemble/personal/reset", "PUT", "/reset"),
    ("GET", "/organization/assemble/personal/reset/check/credential/{credential}", "GET", "/reset/check/credential/{credential}"),
    ("GET", "/organization/assemble/personal/reset/code/credential/{credential}", "GET", "/reset/code/credential/{credential}"),
    ("POST", "/organization/assemble/personal/reset/mockputtopost", "POST", "/reset/mockputtopost"),
    ("POST", "/organization/assemble/personal/reset/password/anonymous", "POST", "/reset/password/anonymous"),
    ("GET", "/organization/assemble/personal/signature/delete/{id}", "GET", "/person/signature/delete/{id}"),
    ("GET", "/organization/assemble/personal/signature/list", "GET", "/person/signature/list"),
    ("GET", "/organization/assemble/personal/signature/list/person/{flag}", "GET", "/person/signature/list/person/{flag}"),
    ("POST", "/organization/assemble/personal/signature/upload", "POST", "/person/signature/upload"),
    ("POST", "/organization/assemble/personal/empower", "POST", "/person/empower"),
    ("GET", "/organization/assemble/personal/empower/list/currentperson", "GET", "/person/empower/list/currentperson"),
    ("GET", "/organization/assemble/personal/empower/list/currentperson/enable", "GET", "/person/empower/list/currentperson/enable"),
    ("GET", "/organization/assemble/personal/empower/list/to", "GET", "/person/empower/list/to"),
    ("GET", "/organization/assemble/personal/empower/list/to/enable", "GET", "/person/empower/list/to/enable"),
    ("POST", "/organization/assemble/personal/empower/manager", "POST", "/person/empower/manager"),
    ("POST", "/organization/assemble/personal/empower/manager/list/paging/{page}/size/{size}", "POST", "/person/empower/manager/list/paging/{page}/size/{size}"),
    ("DELETE", "/organization/assemble/personal/empower/manager/{id}", "DELETE", "/person/empower/manager/{id}"),
    ("PUT", "/organization/assemble/personal/empower/manager/{id}", "PUT", "/person/empower/manager/{id}"),
    ("DELETE", "/organization/assemble/personal/empower/{id}", "DELETE", "/person/empower/{id}"),
    ("GET", "/organization/assemble/personal/empower/{id}", "GET", "/person/empower/{id}"),
    ("PUT", "/organization/assemble/personal/empower/{id}", "PUT", "/person/empower/{id}"),
    ("GET", "/organization/assemble/personal/empower/{id}/disable", "GET", "/person/empower/{id}/disable"),
    ("GET", "/organization/assemble/personal/empower/{id}/enable", "GET", "/person/empower/{id}/enable"),
    ("GET", "/organization/assemble/personal/person/icon", "GET", "/person/icon"),
    ("PUT", "/organization/assemble/personal/person/icon", "PUT", "/person/icon"),
];
