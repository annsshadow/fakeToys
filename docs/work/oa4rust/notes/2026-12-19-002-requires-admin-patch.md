# requires_admin 补 PATCH + 全方法矩阵防御硬化（t377 / round3 #9）

- 日期：2026-12-18
- 位置：`oa4rust/backend/crates/shared_http/src/middleware/security.rs`
- 不改：其它 crate、前端、`.local.keys`

## 1. 取证（先查再改）

**当前 PATCH 路由条数 = 0。** 全量扫 `oa4rust/backend/crates/**/*.rs`（排除 `tests*`）的
`.patch(` / `Method::PATCH` / `method("PATCH")`，只有两处命中，且都不是路由注册：

| 位置 | 内容 | 定性 |
|---|---|---|
| `crates/shared_http/src/middleware/security.rs:71` | CORS `allow_methods` 里的 `Method::PATCH` | 已把 PATCH 当写方法 |
| `crates/shared_http/src/middleware/token.rs:72` | CSRF：`Method::POST \| PUT \| PATCH \| DELETE` | 已把 PATCH 当写方法 |

没有任何 `.route(..., patch(handler))`。所以 `requires_admin` 漏掉 PATCH **当前不可利用**，
但 CORS 与 CSRF 都认 PATCH，只有授权判定不认，是确定性的防御缺口。

**`requires_admin` 原文（改前）**：

```rust
pub(crate) fn requires_admin(method: &axum::http::Method, path: &str) -> bool {
    if matches!(method.as_str(), "POST" | "PUT" | "DELETE") {
        // 自服务写豁免：旧路径两支 + 契约别名同权形态（2026-10-24 R1）。
        if path_starts_with_segment(path, "/person/password")
            || path_starts_with_segment(path, "/person/icon")
            || path_starts_with_segment(path, "/organization/assemble/personal/password")
            || path_starts_with_segment(path, "/organization/assemble/personal/person/password")
            || path_starts_with_segment(path, "/organization/assemble/personal/person/icon")
            || path_starts_with_segment(path, "/organization/assemble/personal/icon")
        {
            return false;
        }
        ADMIN_WRITE_PREFIXES.iter().any(|p| path_starts_with_segment(path, p))
    } else {
        false
    }
}
```

自服务豁免（`/person/password`、`/person/icon`、`/organization/assemble/personal/{password,person/password,person/icon,icon}`）
在写方法分支内部：把 PATCH 加进 `matches!` 后，这些路径对 PATCH 同样豁免。

## 2. 改动

`matches!(method.as_str(), "POST" | "PUT" | "DELETE")`
→ `matches!(method.as_str(), "POST" | "PUT" | "PATCH" | "DELETE")`

其余逻辑一字未动（豁免分支、ADMIN_WRITE_PREFIXES、else false）。

## 3. 新增单元测试（`requires_admin_method_matrix_tests`，5 条）

- `patch_is_a_write_method_for_admin_paths`：PATCH + `/person/create` → true；PATCH + 契约别名 `/organization/assemble/personal/person/save` → true。
- `patch_keeps_self_service_exemptions`：PATCH + 6 条自服务路径 → false。
- `read_methods_never_require_admin`：GET/HEAD/OPTIONS → false。
- `existing_write_methods_unchanged`：POST/PUT/DELETE 对 admin 路径 → true、对自服务 → false。
- `patch_outside_admin_prefixes_does_not_require_admin`：PATCH + 非 admin 前缀 → false。

## 4. RED → GREEN

RED1（临时把 PATCH 从 `matches!` 移除，随后还原、SHA256 一致）：

```
thread 'middleware::security::requires_admin_method_matrix_tests::patch_is_a_write_method_for_admin_paths' panicked at crates\shared_http\src\middleware\security.rs:1244:9:
test result: FAILED. 4 passed; 1 failed; 0 ignored
```

RED2（临时把豁免分支条件改成 `if false && ...`，随后还原、SHA256 一致）：

```
thread 'middleware::security::requires_admin_method_matrix_tests::patch_keeps_self_service_exemptions' panicked at ...security.rs:1264:13:
thread 'middleware::security::requires_admin_method_matrix_tests::existing_write_methods_unchanged' panicked at ...security.rs:1290:13:
test result: FAILED. 3 passed; 2 failed; 0 ignored
```

GREEN（还原后）：

```
cargo +1.100.1 test -p shared_http requires_admin_method_matrix
  → test result: ok. 5 passed; 0 failed; 187 filtered out
```

## 5. 验证命令与结果

| 命令 | 结果 |
|---|---|
| `cargo +1.100.1 test -p shared_http`（需 DB；一次性 PG + 全量迁移后） | exit 0：`test result: ok. 192 passed; 0 failed` |
| `cargo +1.100.1 check -p shared_http --all-targets` | exit 0 |
| `cargo +1.100.1 fmt --check` | exit 0 |

无 DB 时 `cargo test -p shared_http` 会有 2 条 session 带库用例失败（`session.rs:602` 取连接），
这是环境缺失不是代码回归：起一次性 PG（`postgres:16-alpine`，迁移后）即 192 全绿。

限制：只跑了 shared_http 的测试，未跑全 workspace。
