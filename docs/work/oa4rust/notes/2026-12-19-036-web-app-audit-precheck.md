# oa4rust web 前端可用性审计：前提核实（t503）

- 日期：2026-12-19
- 结论：**任务前提不成立**。`oa4rust/frontend/apps` 下只有 `desktop`，没有独立的 web 入口；因此无法按「web 入口（非 desktop）」做逐页审计。

## 证据

| 事实 | 证据 |
|---|---|
| `frontend/apps` 只有一个应用 | `Get-ChildItem oa4rust/frontend/apps -Directory` → `desktop` |
| 没有 `apps/web` | `Test-Path oa4rust/frontend/apps/web` → `False` |
| `frontend` 下只有 apps 与 packages | `oa4rust/frontend/{apps,packages,scripts,dist,node_modules}` |

桌面端本身就是唯一的 Web 前端（Vue 3 + vue-router，构建产物在 `dist/web`），但任务明确写了「非 desktop」。

## 判定

- 按任务要求第 4 条「不确证的写 note 清单，不猜改」：**没有去审 desktop**（那是任务排除的对象），也没有凭空造一个 web 应用。
- 本轮零代码改动，故无定向 vitest / 注入反证可言。

## 建议（需 captain 拍板）

1. 若真实意图是审 desktop 的 Web 构建（它就是在浏览器里跑的唯一前端）→ 请把范围改成 desktop，我可以按「逐页面、逐按钮、逐交互」做闭环审计。
2. 若确实应该有一个独立的 web 应用 → 它不在当前仓库里（可能被裁撤或从未存在），需要先确认来源。

## 门禁

`node scripts/check-docs-integrity.mjs` exit 0（本 note 是唯一改动）。
