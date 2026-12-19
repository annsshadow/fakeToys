# 全量真实路由的鉴权收口矩阵（t588）

- 日期：2026-12-20
- 承接：t577 的保留项（「前缀外路由由 handler 自身收口，未逐条验证」）
- 范围：`oa4rust/backend/crates/shared_http/src/middleware/security.rs`（新增 1 条回归测试 + 保留清单）；本 note。

## 1. 方法（脚本生成，不是手抄）

脚本（只读，未入库）逐条判定 3297 条真实路由（`mcp_server/src/generated_routes.rs` 的 method + path + handler 描述）：

1. **中间件层**：
   - 全局 `auth_middleware`：除 `AUTH_EXEMPT_PREFIXES` 命中的路径外都要求会话；
   - `requires_admin`：写方法且命中 `ADMIN_WRITE_PREFIXES`（自服务路径豁免）。
2. **handler 内显式检查**：对 handler 函数体做括号配对，认 `require_admin*` / `is_admin` / `u4_require_*`（session/actors/work_owner/ppc/process）/ `require_owner` / `u4_work_read_access` / `opt_session` / `authorize` / `check_permission` / `person_can_*`，并把签名里出现 `Session` 也算收口；对调用的同仓函数做**最多 2 跳**的传递闭包。
3. 分类优先级：admin（中间件或 handler）→ auth(handler) → auth(middleware) → public(exempt)。

## 2. 矩阵结果

| 集合 | 总数 | admin | auth(handler) | auth(middleware) | public |
|---|---|---|---|---|---|
| 全部路由 | 3297 | **1799** | **390** | **1080** | **27 (+1 POST 公开读)** |
| 写路由（POST/PUT/PATCH/DELETE） | 1599 | 1121 | 122 | 355 | 1 |

判定：**没有发现「写路由完全无收口」的条目**。

## 3. 需人工判定的条目

| 路由 | handler（file:line） | 判定 | 依据 |
|---|---|---|---|
| `POST /processplatform/assemble/surface/application/list/range` | `application_list_range`（`processplatform_assemble_surface/src/application.rs:110-126`） | **公开（有意）**，不是写漏洞 | 方法虽是 POST，但 handler 只有一条 `SELECT … FROM PP_E_APPLICATION`，无任何写；路径在 `AUTH_EXEMPT_PREFIXES` 的 `/processplatform/assemble/surface/application/list`（公开读前缀）内。 |

公开读 27 条全部落在 `AUTH_EXEMPT_PREFIXES` 内（登录/验证码/第三方回调/分享落地/公开配置等，理由写在 `constants.rs` 的注释里）。

## 4. 发现（未改行为，只登记）

`AUTH_EXEMPT_PREFIXES` 里有 **6 条当前没有任何真实路由命中**（历史裁剪后遗留）：

```
/program/datastructure
/program/dingding/get/callback
/program/market/cloud/unit/is/vip
/program/market/installed/version
/calendar/assemble/control/calendar/follow
/meeting/assemble/control/config/system
```

它们是「免会话」授权面：孤儿条目 = 过宽（将来该路径的路由会静默公开）。处置：**不删**（可能是外部调用方/后续路由的保留项，删除属产品口径），改为登记在测试的 `RESERVED_EXEMPT` 清单里，并用测试钉住：
- 每条豁免前缀必须「命中真实路由 或 在保留清单」；
- 已在保留清单但后来又有路由 → 必须从清单删除（否则红）。

## 5. 回归测试（读真实路由表）

`real_route_matrix_tests::auth_exempt_prefixes_are_live_or_documented`：`include_str!` 读生成路由表，断言上面两条不变量。

GREEN：`3 passed`（含 t577/t582 的 admin 前缀与 CSRF/CORS 矩阵）。

**注入反证**（往 `AUTH_EXEMPT_PREFIXES` 加一条不存在的 `/totally/unknown/prefix`，随后按 SHA256 还原一致）：

```
thread '…auth_exempt_prefixes_are_live_or_documented' panicked at …/security.rs:1383:
豁免前缀 /totally/unknown/prefix 既没有真实路由，也未登记为保留项（过宽豁免）
test result: FAILED. 0 passed; 1 failed
```

## 6. 限制（如实）

- 191 条路由的 handler 名在源码里按名解析不到（闭包/重导出），只能按中间件层归类，其 handler 内检查未逐条验证。
- handler 判定是源码正则 + 2 跳调用闭包，不是类型检查的调用图；动态派发/宏生成体不可见。
- 「有意公开」的证明来自 `AUTH_EXEMPT_PREFIXES` 的注释与 handler 只读语义（抽检），不是运行时鉴权实测。

## 7. 门禁

| 命令 | 结果 |
|---|---|
| `cargo +1.100.1 check -p shared_http --all-targets` | 0 |
| `cargo +1.100.1 fmt --check` | 0 |
| `cargo +1.100.1 clippy -p shared_http --all-targets -- -D warnings` | 0 |
| `cargo +1.100.1 test -p shared_http` | 193 passed / **2 failed**（`session::tests::t210_null_*` 两条带库用例，本机无 DATABASE_URL） |
| `node scripts/check-docs-integrity.mjs` | 0 |

未碰 `.local.keys`，未 git add/commit/push。
