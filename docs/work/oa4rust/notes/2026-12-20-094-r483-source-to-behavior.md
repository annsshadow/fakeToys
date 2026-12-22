# R483.simulatedTableA11y：源码断言改造（t722）

- 日期：2026-12-20
- 文件：`oa4rust/frontend/apps/desktop/src/views/R483.simulatedTableA11y.contract.test.ts`

## 1. 逐条判断

| 用例 | 原断言 | 判断 | 处置 |
|---|---|---|---|
| ① 表头 role=row / 6×columnheader | `/class="pt"[^>]*role="row"/` 等（属性顺序敏感） | 真挂载需 9000+ 行 AttendanceApp + 整套 harness；但可去格式敏感 | 改为「取标签再分别断言属性存在」（顺序无关）+ `toContain` |
| ② section role=table | 单条组合正则 | 同上 | 取 section 标签后单独断言 `role="table"` |
| ③ 数据行 role=row | 同① | 同上 | 同① |
| ④ 7×role=cell | 同① | 同上 | `toContain` |
| ⑤ 业务零改守卫（testid/v-for/@click/动态 class/CSS） | 8 条精确字符串 | 部分可格式无关化；真 DOM 化仍需挂载 | 全部改为**空白/引号容忍的正则**（CSS 按令牌序列） |

真挂载 `AttendanceApp.vue` 不可行的理由：9000+ 行、数十条查询，需要 sdk/vue-query/router/session 整套 mock。已一行写进文件头。

## 2. 注入证明（改坏行为 → 精确红 → SHA256 还原）

去掉表头 div 的 `role="row"`（随后还原，哈希一致）：

```
× 表头 div.pt 行容器带 role=row 且 6 个 span.th 带 role=columnheader
Tests  1 failed | 4 passed (5)
AssertionError: 行容器必须 role=row: expected '<div class="pt">' to contain 'role="row"'
```

## 3. 格式无关证明（只改空白）

把 `:class="{late:r.isLate}"` 改成 `:class="{ late: r.isLate }"`（语义等价）后：
- 旧 needle `:class="{late:r.isLate}"` 不再存在（旧断言会红）；
- 新测试：`5 passed`。

另实测 `biome format --write AttendanceApp.vue` 后 R483 仍 5 passed（视图随后还原）。

## 4. 门禁

| 命令 | 结果 |
|---|---|
| 定向 vitest | 0（5 passed） |
| `pnpm typecheck` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |
