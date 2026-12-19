# 可用性 sweep 转正：错误分类 + 点击级巡检（t550）

- 日期：2026-12-19（工作树取证时间：2026-12-18）
- 范围：`oa4rust/e2e-mocked/pages.usability.spec.ts` + 本 note。零产品代码改动。

## 1. 本轮做了什么

在 t545 的 sweep 上加了两层（仍复用 `playwright.mocked.config.ts`，无需真实后端）：

1. **控制台 error 分类**：
   - 噪声白名单（每条带理由）：`Failed to load resource ... 404`（vite dev 未拦截的静态资源；API 已被 `page.route` 全量拦截）、`Download the Vue Devtools`。
   - 真实错误类别：`pageerror:`（未捕获异常）、`Uncaught|TypeError|ReferenceError|RangeError|SyntaxError`、`Maximum recursive updates`（响应式死循环）、`Duplicate keys`、`[Vue warn]: Unhandled error`。
   - 未知类别**单独收集**（不冒充噪声、也不直接判红），打印为 `UNKNOWN_CONSOLE`。
2. **点击级巡检**：每路由在主区域取第一个可见 `button|a` 点击，断言点击后没有新增「真实错误」。

断言口径：每路由必须无 5xx、未被踢回 `/login`、`#app` 非空、且无真实类别控制台 error。

## 2. 阻塞（为什么仍标 `test.fixme`）

直接 `goto` 受保护路由时，在没有 token 的整页重载下应用**不挂载**：`#app > *` 8s 超时（30 个路由全部如此）。对照：`login.write.spec.ts` 是先通过 UI 登录（建立 token）后再进页面，就能正常渲染。

⇒ 需要先登录或预置 token，才能把 sweep 转正。下一步方案（未做）：每个路由先走一次 mocked 登录，或向 `localStorage` 预置 `who` 返回的令牌。

## 3. 去重

t451（前提核实）、t454（AsyncState/EmptyState 统一）、t505（七维静态审计）、t507/t512/t514（mocked 写流程）均已收口，本轮只扩展 t545 的 sweep，不重复它们的结论。

## 4. 门禁退出码

| 命令 | 退出码 | 结果 |
|---|---|---|
| `pnpm exec playwright test --config=playwright.mocked.config.ts` | 0 | 27 passed / 1 skipped（sweep 仍 fixme） |
| `pnpm typecheck` | 未重跑 | 零产品改动；spec 是 Playwright TS，不进 vitest/desktop tsconfig |
| 全量 `pnpm exec vitest run` | 未重跑 | 零产品改动 |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |

## 5. 未确证

- 未知类别控制台 error 的真实性（需登录后重跑分类）。
- 点击级巡检在真实数据形状下的反馈断言（当前只断言「不抛真实错误」）。
