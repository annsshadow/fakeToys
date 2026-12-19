// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! R4 只读领域门面契约测试（源码级断言，与 console/tests/*.rs 风格一致）。
//!
//! 锁定三件事：
//! 1. canonical 只读资源（`/api/v2/{resource}`）已注册，旧门面路径无别名残留；
//! 2. 门面层零写端点（只导入 axum::routing::get）；
//! 3. 权威日志端点字面保留，非权威日志/控制台旧端点按裁剪清单删除（不保留新旧两套）。
//! 4. C4：管理面前端直连的后端端点必须在 RBAC 注册表要求 Admin —— 前端
//!    `/admin/*` 守卫只是 UX，不能当安全边界（Now 层计划的硬约束）。

fn repo_src(rel: &str) -> String {
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(manifest.join(rel))
        .unwrap_or_else(|e| panic!("读取 {} 失败: {}", rel, e))
}

/// 工作区根：`CARGO_MANIFEST_DIR` 是 `oa4rust/backend`，前端在 `../frontend`。
fn frontend_src(rel: &str) -> String {
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(manifest.join("../frontend").join(rel))
        .unwrap_or_else(|e| panic!("读取前端 {} 失败: {}", rel, e))
}

#[test]
fn facade_registers_canonical_read_only_routes() {
    let src = repo_src("src/facade.rs");
    let canonical = [
        "/api/v2/workbench/todos",
        "/api/v2/org/directory",
        "/api/v2/content/reviews",
        "/api/v2/audit/logs",
    ];
    for path in canonical {
        assert!(
            src.contains(&format!("\"{}\"", path)),
            "facade 缺少 canonical 只读资源: {}",
            path
        );
    }
}

#[test]
fn facade_removed_legacy_paths_without_aliases() {
    let src = repo_src("src/facade.rs");
    // 旧门面路径直接移除，不做别名过渡（captain 口径）。
    for legacy in [
        "/workbench/todos/{page}/{size}",
        "/org/directory",
        "/content/reviews",
        "/audit/logs",
    ] {
        assert!(
            !src.contains(&format!("\"{}\"", legacy)),
            "facade 仍保留旧门面路径别名: {}",
            legacy
        );
    }
}

#[test]
fn workbench_todos_is_resource_collection_with_query_paging() {
    let src = repo_src("src/facade.rs");
    assert!(
        src.contains("Query<PagingQuery>"),
        "资源式列表必须从查询参数取分页"
    );
    assert!(!src.contains("{page}"), "分页不得再放在路径段里");
}

#[test]
fn facade_has_no_write_endpoints() {
    let src = repo_src("src/facade.rs");
    assert!(src.contains("routing::get"), "门面必须显式使用 get 路由");
    for verb in [
        "routing::post",
        "routing::put",
        "routing::delete",
        "routing::patch",
    ] {
        assert!(!src.contains(verb), "门面禁止出现写动词注册: {}", verb);
    }
    // /api/v2/audit/logs 只读门面不得引入 x_cms_log 写路径。
    for write in [
        "insert into x_cms_log",
        "INSERT INTO x_cms_log",
        "delete from x_cms_log",
        "DELETE FROM x_cms_log",
    ] {
        assert!(
            !src.to_ascii_lowercase()
                .contains(&write.to_ascii_lowercase()),
            "门面禁止 x_cms_log 写操作: {}",
            write
        );
    }
}

#[test]
fn authoritative_log_endpoints_are_preserved() {
    let cms = repo_src("crates/cms_assemble_control/src/routes.rs");
    // /log/list 六变体 + /log/{id} 字面必须保留（第三方审计只读家族）。
    for path in [
        "/log/list",
        "/log/list/app/{appId}",
        "/log/list/category/{categoryId}",
        "/log/list/document/{documentId}",
        "/log/list/level/{operationLevel}",
        "/log/{id}",
    ] {
        assert!(
            cms.contains(&format!("\"{}\"", path)),
            "旧日志端点被删除: {}",
            path
        );
    }
    // 非权威日志端点（/log/list/filter、/console/logs/{type}）随裁剪删除，
    // 由上方 /log/list 权威变体 + /api/v2/audit/logs 门面承担审计读取。
}

#[test]
fn admin_log_viewer_endpoint_requires_admin_not_just_frontend_guard() {
    // C4 前后端路由对照：前端 LogViewerApp.vue 的 listEp 直连 `/log/list`，
    // 而 main.ts 的 `/admin` 守卫只存在于浏览器。注册表必须对同一路径要求 Admin，
    // 否则带任意合法会话即可绕过 UI 读到整张 x_cms_log（IP、操作人、操作详情）。
    let view = frontend_src("apps/desktop/src/views/LogViewerApp.vue");
    assert!(
        view.contains("const listEp = '/log/list'"),
        "LogViewerApp.vue 直连端点漂移：对照测试需同步更新预期"
    );

    let main = frontend_src("apps/desktop/src/main.ts");
    assert!(
        main.contains("path: '/admin/log-viewer'"),
        "日志页 admin 路由被删除或改名"
    );
    assert!(
        main.contains("to.path.startsWith('/admin')"),
        "前端 admin 角色守卫被移除：需在后端补齐等价或更强的边界"
    );

    let registry = shared::middleware::rbac::PermissionRegistry::with_defaults();
    use shared::middleware::rbac::PermissionLevel;
    for path in [
        "/log/list",
        "/log/list/app/a-1",
        "/log/list/category/c-1",
        "/log/list/document/d-1",
        "/log/list/level/INFO",
        "/log/log-r55-01",
    ] {
        assert_eq!(
            registry.get_permission(path),
            Some(PermissionLevel::Admin),
            "管理面日志端点 {path} 未要求 Admin：前端隐藏不是安全边界"
        );
    }
}
