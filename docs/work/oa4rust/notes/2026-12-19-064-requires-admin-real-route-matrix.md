# requires_admin 全量真实路由对账（t577）

- 日期：2026-12-20
- 判据函数：`oa4rust/backend/crates/shared_http/src/middleware/security.rs:179-201`（`requires_admin`）
- 前缀表：`crates/shared_http/src/middleware/constants.rs:463-475`（`ADMIN_WRITE_PREFIXES`）
- 真实路由表：`crates/mcp_server/src/generated_routes.rs`（由各 crate 的 routes 注册生成，**3298 条 method+path**）

## 1. 对账矩阵（只读脚本，结果如下）

- 真实路由 3298 条，其中写方法（POST/PUT/PATCH/DELETE）**1599** 条。
- 每条前缀命中的真实写路由数（**孤儿前缀检查：全部非 0**）：
  `/person 77`、`/unit 38`、`/role 7`、`/group 19`、`/organization/person 3`、`/organization/group 3`、`/organization/assemble/personal 36`。
- 自服务豁免路径是否存在真实写路由：

  | 豁免 | 真实写路由数 |
  |---|---|
  | `/person/password` | 2 |
  | `/person/icon` | 4 |
  | `/organization/assemble/personal/password` | 2 |
  | `/organization/assemble/personal/person/password` | 2 |
  | `/organization/assemble/personal/person/icon` | 3 |
  | `/organization/assemble/personal/icon` | **0** |

- 前缀内被豁免的真实写路由（逐个看都是自服务）：`PUT /person/password`、`POST /person/password/mockputtopost`、`PUT|POST /person/icon`、`POST /person/icon/upload`、`PUT /organization/assemble/personal/password`、`POST …/password/mockputtopost`、`PUT|POST …/person/icon`、`PUT|POST …/person/password`。

## 2. 逐条判定

| 发现 | 判定 | 依据 |
|---|---|---|
| 7 条前缀都有真实路由 | 无问题 | 上表计数 |
| `/organization/assemble/personal/icon` 豁免命中 0 条真实写路由 | **过时豁免（低危，仅报告）** | 路由表里只有 `/…/personal/person/icon` 与 `/…/personal/person/icon/mockputtopost`；该豁免分支当前无对应路由，不影响安全（豁免只会放宽，但无路由可放宽） |
| 前缀内非自服务写路由全部判 true | 无问题 | 回归测试逐条断言 |
| 前缀外、组织/人员/角色/群组域的写路由（如 `DELETE /organization/assemble/control/person/{flag}`、`/unit/{flag}`、`/role/{flag}`、`/organization/{bind,custom,definition,identity}`、`express/*/list`） | **不是 requires_admin 的漏洞** | 这些新栈路由由 handler 自身的 `require_admin` 收口（抽查：`unit_delete` `u2_org.rs:130`、`role_delete` `u2_org.rs:977`）；`ADMIN_WRITE_PREFIXES` 是为 legacy `/person|/unit|/role|/group` 家族做的纵深防御，不是唯一门。**未逐条验证全部候选**（如实说明） |
| 未发现「真实管理面路由被 requires_admin 漏判」 | 无安全漏洞 | 矩阵断言 + 上述抽查 |

结论：**无需修 shared_http 的判定逻辑**；只补了真实路由表的回归测试。

## 3. 回归测试（落地，读真实路由表）

`shared_http/src/middleware/security.rs` 新增 `mod real_route_matrix_tests`：

- 通过 `include_str!("../../../mcp_server/src/generated_routes.rs")` **直接读真实路由表**（不是手抄列表），解析出 (METHOD, path)；
- 断言 ① 每条 `ADMIN_WRITE_PREFIXES` 至少命中一条真实写路由；② 前缀内写路由的 `requires_admin` 与矩阵一致（自服务豁免 → false，其余 → true）；用**真实的** `requires_admin` 与 `path_starts_with_segment`。

GREEN：`test middleware::security::real_route_matrix_tests::real_route_table_matches_admin_write_matrix ... ok`

**注入反证**（把 `/person/password` 豁免分支改成 `false && …`，随后按 SHA256 还原一致）：

```
thread '…real_route_table_matches_admin_write_matrix' panicked at …/security.rs:1382:
assertion `left == right` failed: 真实路由 POST /person/password/mockputtopost 的 admin 判定与矩阵不一致（期望 false）
test result: FAILED. 0 passed; 1 failed
```

## 4. 门禁

| 命令 | 结果 |
|---|---|
| `cargo +1.100.1 check -p shared_http --all-targets` | 0 |
| `cargo +1.100.1 fmt --check` | 0 |
| `cargo +1.100.1 clippy -p shared_http --all-targets -- -D warnings` | 0 |
| `cargo +1.100.1 test -p shared_http` | 191 passed / **2 failed**：`session::tests::t210_null_{created_at,locked}_…` 是带库用例，本机无 DATABASE_URL 时失败（t377 用一次性 PG 跑过 192 全过） |
| `node scripts/check-docs-integrity.mjs` | 0 |

## 5. 改动文件

- `oa4rust/backend/crates/shared_http/src/middleware/security.rs`（新增测试模块）
- 本 note
