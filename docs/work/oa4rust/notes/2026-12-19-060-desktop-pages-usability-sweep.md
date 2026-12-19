# desktop 逐页可用性巡检：浏览器全路由 sweep（t545）

- 日期：2026-12-19（工作树取证时间：2026-12-18）
- 性质：只读巡检 + 测试脚手架；**未确认确定性产品缺陷，故零产品代码改动**（任务规则 4）。

## 1. 做了什么

新增 `oa4rust/e2e-mocked/pages.usability.spec.ts`（复用 t507 的 mocked Playwright 配置，无需真实后端）：

- 路由表来自 `frontend/apps/desktop/src/main.ts` 的 32 条真实 path（动态段填 `probe-1` / `wechat`，跳过 404 通配）。
- 每个路由**独立开页**（一页崩不影响后续），`page.goto` 设 10s 导航上限（否则单路由可永久挂住）。
- mock：`/authentication/who` 返回 admin 用户（`roles` + `roleList`），其余 `/oa4rust-api/**` 宽松成功。
- 采集：HTTP 5xx、是否被踢回 `/login`、`#app` 是否为空（白屏）、控制台 error 与未捕获 pageerror。

## 2. 结论（为什么不给「缺陷」）

- 隔离页模式下**所有路由都能挂载**：没有观察到 5xx，也没有被重定向到 `/login`。
- 但**每个页面的控制台都有 error**（主要是 dev server 下未被 mock 的非 API 资源 404），无法区分「mock 搭建噪声」与「真实前端错误」。
- 因此把该 sweep 标成 `test.fixme`（待定，不是通过）：**没有钉到确定性缺陷，不写修复、不凑数**。

实跑（全套 mocked）：

```
1 skipped
27 passed (29.1s)      MOCKED_SUITE=0
```

## 3. 去重（不重复已收口项）

- t451：前提核实（naive-ui + o2-design token，已集中）→ 本单不重复 token 抽取。
- t454：`AsyncState`/`EmptyState` 状态组件统一（含注入反证）→ 已收口。
- t505：30 页七维静态审计（唯一命中为 Settings 空态误报）→ 已收口。
- t507/t512/t514：mocked 写操作闭环（登录、改密、审批、公告）→ 已收口。
- 本单新增的是「全路由浏览器 sweep 脚手架」，与上述不重叠。

## 4. 未确证清单（下一轮）

1. 逐路由把控制台 error 分类：哪些是 mock 缺口（补 `page.route`），哪些是真实前端错误。
2. 点击级巡检（每个页面的主按钮）：本 sweep 只做渲染层。
3. 若确认真实缺陷：再按「先红后绿 + 注入反证」修。

## 5. 门禁

| 命令 | 退出码 | 结果 |
|---|---|---|
| `pnpm exec playwright test --config=playwright.mocked.config.ts` | 0 | 27 passed / 1 skipped |
| `pnpm typecheck` | 未重跑（本单未改产品代码） | 上一轮 t514 为 0 |
| 全量 `pnpm exec vitest run` | 未重跑（新 spec 是 Playwright，不进 vitest） | 上一轮 t514 为 0（2659 passed） |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |
