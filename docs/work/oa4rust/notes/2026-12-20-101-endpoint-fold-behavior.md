# EndpointFold：源码断言 → 真挂载行为断言（t741）

- 日期：2026-12-20
- 文件：`oa4rust/frontend/apps/desktop/src/views/EndpointFold.contract.test.ts`

## 1. 逐条判断（原 12 条 toContain 全部针对 EndpointFold.vue 源码）

| 原断言 | 判断 | 新行为断言 |
|---|---|---|
| `const open = ref(props.defaultOpen)` / `defaultOpen?: boolean` / `defaultOpen: false` | 可行为化 | 挂载后 aria-expanded=false、面板 display:none；`defaultOpen: true` 时初始展开 |
| `:aria-expanded="open"` / `testId + '-toggle'` / `testId + '-panel'` | 可行为化 | 用 data-testid 取到开关与面板；点击后 aria-expanded 从 false 变 true |
| `v-show="open"` | 可行为化 | 折叠时插槽内容仍在 DOM（v-show 不销毁按钮），面板 display:none |
| `groups?: EndpointFoldGroup[]` / `'group-' + group.key` / `v-for="group in groups"` | 可行为化 | 传 groups + 具名插槽，断言组标题与插槽内容都渲染 |
| `<slot :name=` / `<slot />` | 可行为化 | 无 groups 时默认插槽内容渲染 |

原文件无 mutate 元测试。

## 2. 注入证明（改坏行为 → 精确红 → SHA256 还原）

把组件面板的 `v-show="open"` 改成 `v-if="open"`（随后还原，哈希一致）：

```
× 默认折叠：aria-expanded=false 且面板 display:none；点击后展开
× groups 存在时按组渲染具名插槽（group-<key>）
× 无 groups 时渲染默认插槽；折叠时插槽内容仍在 DOM（v-show 不销毁）
Tests  3 failed | 2 passed (5)
AssertionError: expected undefined to be 'none' // Object.is equality
AssertionError: expected '⚙高级操作1展开查看全部操作▸' to contain '读操作'
```

## 3. 格式无关证明

对 `EndpointFold.vue` 仅跑 `biome format --write` 后重跑：**5 passed**（组件按 SHA256 还原一致）。

## 4. 门禁

| 命令 | 结果 |
|---|---|
| 定向 vitest | 0（5 passed） |
| `pnpm typecheck` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |
