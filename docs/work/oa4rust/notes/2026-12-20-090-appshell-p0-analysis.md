# P0 下一族（AppShell / R300）转换：本轮未完成（t692）

- 日期：2026-12-20（工作树取证时间：2026-12-19）
- 依据：note 088 Top 10 第 3 项 `packages/ui/src/components/AppShell.aiShell.contract.test.ts`（25 条，P0，对象 AppShell.vue）。
- 结果：**零代码改动**（只读分析），未完成转换。

## 1. 可行性分析（已取证）

`AppShell.vue`（560 行）的外部依赖很少，**是可挂载的**：
- `@oa4rust/sdk/vue` 的 `useSession` / `useTheme`（`AppShell.vue:223`）
- `vue-router` 的 `useRoute` / `useRouter`（`:225`）
- 其余是本地模块：`focusTrap`、`navActive`、`pcPrimaryNav`（`:226-228`）

因此只需两个 `vi.mock` 就能 mount。

## 2. 可行为化的断言（R300 的 5 个 it）

| it | 断言对象 | 行为化落点 |
|---|---|---|
| 1 侧栏品牌与激活导航消费 AI 渐变令牌 | 模板 class/样式 | mount 后断言侧栏元素存在且激活项带 `active` 类（样式令牌值属视觉，保留文本断言） |
| 2 顶栏多段面包屑、页签条、命令面板入口 | 模板结构 | mount 后断言面包屑/页签/命令入口 DOM 存在 |
| 3 Ctrl+K 打开命令面板，Escape 关闭，键盘选择 | `@keydown.ctrl.k` (`:73-74`)、`:175-178` | mount 后派发键盘事件：Ctrl+K → 面板出现；Escape → 消失；ArrowDown+Enter → `router.push` 被调用 |
| 4 主题切换具名且用动效令牌 | 模板 | 部分可行为化（点击切换断言 `setMode` 被调用），令牌值保留文本断言 |
| 5 全局搜索回车跳转且不丢标记/快捷键 | `@keydown.enter.prevent="submitGlobalSearch"` (`:75`) | mount 后输入并回车 → `router.push('/search?...')`（用 router 替身记录） |

## 3. 未完成原因与下一步

本轮未写出挂载用例（预算耗尽）。下一轮直接：
1. 新建 `AppShell.aiShell.behavior.test.ts`，`vi.mock('@oa4rust/sdk/vue')` 与 `vi.mock('vue-router')`（router 替身记录 `push`）；
2. 先做 it3（键盘路径）与 it5（搜索回车）这两条最有价值的；
3. 注入：把 `@keydown.ctrl.k.prevent` 改掉 → 面板不出现 → 用例红；还原后核对 SHA。

## 4. 门禁

| 命令 | 退出码 | 说明 |
|---|---|---|
| 定向 vitest | SKIP | 零代码改动 |
| `pnpm typecheck` | SKIP | 同上 |
| `pnpm test`（全量） | SKIP | 同上 |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |

## 5. note 088 状态

该族**未**标为已处理（本轮没有落地任何转换）。


## 6. attempt 2 实测（失败，已回退）

写了 `AppShell.aiShell.behavior.test.ts`（mock `@oa4rust/sdk/vue` 与 `vue-router`，派发 Ctrl+K / ArrowDown+Enter / Escape），实跑报：

```
TypeError: Cannot destructure property 'Component' of 'undefined' as it is undefined.
```

给了非空 `router.options.routes` 后仍红。判断：AppShell 里有依赖 router 具体形状的子组件（`Component` 解构），需要更完整的 router 替身（或真 memory router + 路由表）才能挂载。为保持套件绿，该测试文件已删除；R300 原契约仍通过。
