# R474 RecycleApp 标题渐变：模板锚点转挂载行为断言（T721）

- 日期：2026-12-20
- 范围：`oa4rust/frontend/apps/desktop/src/views/R474.recycleGradientTitle.contract.test.ts`（只改这一份测试）
- 判据：沿用 note 083/091。能行为化的改行为；不可行为化的保留并写一行理由；冗余删除并注明覆盖者。

## 1. 逐条判断（原 5 条）

| 原断言 | 分类 | 处置 |
|---|---|---|
| 标题 h1 模板携带 `o2-brand` 类、「回收站」文案、两个 testid 零改 | 可行为化 | **改行为**：真挂载 `RecycleApp`，断言 `h1` 存在、`classList` 含 `o2-brand`、文本为「回收站」、两个 `data-testid` 都能查到 |
| `.view-header h1` 不得用实心 `color` 覆盖渐变（核心缺陷） | 不可行为化 | **保留**：CSS 规则块；jsdom 不注入 SFC 的 `<style>`，`getComputedStyle` 拿不到 scoped 样式 |
| `.o2-brand` 保留 `background` / `background-clip:text` / `color:transparent` | 不可行为化 | **保留**：同上 |
| 标题字体、字号、间距、`text-shadow` 零改 | 不可行为化 | **保留**：同上 |
| 按钮样式零改（品牌渐变 / 原色值 / 危险色） | 不可行为化 | **保留**：同上（另含两段源码声明本身） |

**内置 mutate 反证元测试：本文件没有**，无可删项。

## 2. Harness

真挂载 `RecycleApp.vue`（`createApp` + jsdom）。模块边界替身：

- `@oa4rust/sdk` 的 `api`：每次调用入 `H.calls`；`/recycle/list` 回**数组**（视图读 `r.data ?? []`，回对象会让 `allItems.filter` 当场炸），其余回通用信封；`useSession` 空壳。
- `../utils/toast`：`confirmMsg`/`toast` 替身。
- `router-link` 用最小桩（视图里若有链接，不依赖真实路由）。

## 3. 注入证明（改坏行为 → 精确红 → 还原 SHA 一致）

把 `<h1 class="o2-brand">` 注入成 `<h1 class="o2-title">`：

```
× 标题 h1 真渲染：带 o2-brand 类、文案「回收站」、两个 testid 都在
AssertionError: 标题丢了 o2-brand（渐变类）: expected false to be true
```

还原后 `RecycleApp.vue` SHA256 前后一致：

```
2EBEBD7C59D9FCECE2468CD7D36C0098C1675E9D5ED1CE2D19B34B8653DC802B
```

## 4. 格式无关证明（只改引号）

把 `<h1 class="o2-brand">` 改成 `<h1 class='o2-brand'>`：

- 新行为用例仍 **5 passed**（DOM `classList` 不受源码引号风格影响）；
- 旧 needle `/<h1[^>]*class="[^"]*o2-brand/` 命中为 **False** ⇒ 旧断言必红。

随后还原，SHA 回到 `2EBEBD7C…`。

## 5. 门禁（exit code）

| 命令（`oa4rust/`） | 退出码 | 结果 |
|---|---|---|
| `npx vitest run frontend/apps/desktop/src/views/R474.recycleGradientTitle.contract.test.ts` | 0 | 5 passed |
| `npm run typecheck` | 0 | 全包通过 |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |

（按任务要求不跑全量。）

## 6. 边界

- 只改这份测试；产品代码零改动（注入/格式实验后逐字节还原并复核 SHA）。
- 未碰 `.local.keys`，未 git add/commit/push。
