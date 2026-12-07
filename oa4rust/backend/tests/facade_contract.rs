// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! R4 只读领域门面契约测试（源码级断言，与 console/tests/*.rs 风格一致）。
//!
//! 锁定三件事：
//! 1. 五个 canonical 只读路径已注册；
//! 2. 门面层零写端点（只导入 axum::routing::get）；
//! 3. 第三方审计依赖的旧日志/控制台端点字面零删除（旧端点零删除红线）。

fn repo_src(rel: &str) -> String {
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(manifest.join(rel))
        .unwrap_or_else(|e| panic!("读取 {} 失败: {}", rel, e))
}

#[test]
fn facade_registers_five_canonical_read_only_routes() {
    let src = repo_src("src/facade.rs");
    let canonical = [
        "/api/workbench/todos/{page}/{size}",
        "/api/org/directory",
        "/api/content/reviews",
        "/api/audit/logs",
        "/api/admin/operations",
    ];
    for path in canonical {
        assert!(
            src.contains(&format!("\"{}\"", path)),
            "facade 缺少 canonical 只读路由: {}",
            path
        );
    }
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
    // /api/audit/logs 只读门面不得引入 x_cms_log 写路径。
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
fn legacy_log_and_console_endpoints_are_not_deleted() {
    let cms = repo_src("crates/cms_assemble_control/src/routes.rs");
    // /api/log/list 六变体 + /api/log/{id} 字面必须保留（第三方审计只读家族）。
    for path in [
        "/api/log/list",
        "/api/log/list/app/{appId}",
        "/api/log/list/category/{categoryId}",
        "/api/log/list/document/{documentId}",
        "/api/log/list/level/{operationLevel}",
        "/api/log/{id}",
    ] {
        assert!(
            cms.contains(&format!("\"{}\"", path)),
            "旧日志端点被删除: {}",
            path
        );
    }
    let console = repo_src("crates/console/src/routes.rs");
    assert!(
        console.contains("\"/api/console/logs/{type}\""),
        "旧控制台日志端点被删除: /api/console/logs/{{type}}"
    );
}
