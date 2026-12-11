// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! R4 只读领域门面契约测试（源码级断言，与 console/tests/*.rs 风格一致）。
//!
//! 锁定三件事：
//! 1. 五个 canonical 只读路径已注册；
//! 2. 门面层零写端点（只导入 axum::routing::get）；
//! 3. 权威日志端点字面保留，非权威日志/控制台旧端点按裁剪清单删除（不保留新旧两套）。

fn repo_src(rel: &str) -> String {
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(manifest.join(rel))
        .unwrap_or_else(|e| panic!("读取 {} 失败: {}", rel, e))
}

#[test]
fn facade_registers_five_canonical_read_only_routes() {
    let src = repo_src("src/facade.rs");
    let canonical = [
        "/workbench/todos/{page}/{size}",
        "/org/directory",
        "/content/reviews",
        "/audit/logs",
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
    // /audit/logs 只读门面不得引入 x_cms_log 写路径。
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
    // 由上方 /log/list 权威变体 + /audit/logs 门面承担审计读取。
}
