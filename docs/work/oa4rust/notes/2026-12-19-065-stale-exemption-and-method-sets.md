# 过时豁免处置 + CSRF/CORS 方法集对账（t582）

- 日期：2026-12-20
- 承接：`docs/work/oa4rust/notes/2026-12-19-064-requires-admin-real-route-matrix.md`（t577）
- 范围：`oa4rust/backend/crates/shared_http/src/middleware/security.rs`（含测试）

## 1. `/organization/assemble/personal/icon` 过时豁免：**删除**

理由（删除 vs 保留 + 注释）：
1. 真实路由表里**完全没有**该路径（任何方法都没有；t577 只统计写方法，本轮又按全方法 grep 确认）。
2. 保留它不会保护任何东西，却会在将来有人在该路径加路由时**默认绕过 admin** —— 与任务明确的默认口径（「将来若有路由加入该路径，默认应走 admin，除非明确是自服务」）相反。
3. 「保留 + 注释 + 断言当前无命中」只能证明它现在是死的，挡不住将来被静默利用；删除则让将来默认落在 admin 判定上，若确有自服务路由应显式加回并配测试。
4. 同前缀的 `/organization/assemble/personal/person/icon`、`/…/personal/person/password` 等豁免**保留**（它们有真实路由，且按段匹配不会被本次删除影响）。

同步改动：
- `requires_admin` 删掉该分支，并在注释里记下决定与将来加回的条件；
- `patch_keeps_self_service_exemptions`（t377）的豁免列表移除该路径，并新增断言
  `requires_admin(PATCH, "/organization/assemble/personal/icon")` 必须为 **true**；
- t577 的真实路由矩阵测试的豁免镜像列表同步移除。

## 2. CSRF 写方法集 / CORS allow_methods 与真实路由表对账

真实路由表（`mcp_server/src/generated_routes.rs`，3298 条）出现的方法只有：
`GET 1699 / POST 1094 / PUT 300 / DELETE 205`（**没有 PATCH / HEAD / OPTIONS**）。

| 方法集 | 定义处 | 真实表需要覆盖的 | 结论 |
|---|---|---|---|
| CSRF 写方法集 | `token.rs` 的 `csrf_middleware`：`POST | PUT | PATCH | DELETE` | 非安全方法 POST/PUT/DELETE | **覆盖**，无需修 |
| CORS allow_methods | `security.rs` 的 `cors_middleware_for`：GET/POST/PUT/PATCH/DELETE/HEAD/OPTIONS | 全部 GET/POST/PUT/DELETE | **覆盖**，无需修 |

## 3. 新测试（读真实路由表，不手抄）

`real_route_matrix_tests::csrf_and_cors_cover_real_route_methods`：
- 从生成路由表解析方法集；
- 对每个**非安全**方法断言 `token.rs` 源码含 `Method::<X>`（source-grep 守卫，同仓 `work_actions` 先例）；
- 对每个方法断言 `security.rs` 源码含 `axum::http::Method::<X>`（CORS allow_methods）。

GREEN：`csrf_and_cors_cover_real_route_methods ... ok`、`real_route_table_matches_admin_write_matrix ... ok`。

## 4. 注入反证（均按 SHA256 还原一致）

a) CSRF：把 `Method::DELETE` 从 token.rs 的写方法集去掉 →
```
thread '…csrf_and_cors_cover_real_route_methods' panicked at …/security.rs:1371:
CSRF 写方法集缺 DELETE（csrf_middleware 不拦它）
test result: FAILED. 0 passed; 1 failed
```
b) requires_admin（t577 的矩阵）：禁用 `/person/password` 豁免 →
```
assertion `left == right` failed: 真实路由 POST /person/password/mockputtopost 的 admin 判定与矩阵不一致（期望 false）
```

## 5. 门禁

| 命令 | 结果 |
|---|---|
| `cargo +1.100.1 check -p shared_http --all-targets` | 0 |
| `cargo +1.100.1 fmt --check` | 0 |
| `cargo +1.100.1 clippy -p shared_http --all-targets -- -D warnings` | 0 |
| `cargo +1.100.1 test -p shared_http` | 192 passed / **2 failed**：`session::tests::t210_null_*` 两条带库用例，本机无 DATABASE_URL（t377 用一次性 PG 时全过） |
| `node scripts/check-docs-integrity.mjs` | 0 |

## 6. 改动文件

- `oa4rust/backend/crates/shared_http/src/middleware/security.rs`（删过时豁免 + 新测试 + 既有测试同步）
- 本 note
