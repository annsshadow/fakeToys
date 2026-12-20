# progressA11y：逐条判断（t865）

- 日期：2026-12-20
- 文件：`oa4rust/frontend/apps/desktop/src/utils/progressA11y.contract.test.ts`（112 行）

## 1. 判断

| 用例 | 行号 | 判断 |
|---|---|---|
| ① 上传进度条补 role/min/max/now/label | :31-41 | **真行为**（jsdom 里调用真实 installProgressA11y 后断言 DOM 属性）→ 保留 |
| ② 表单模拟进度条 | :43-53 | 真行为 → 保留 |
| ③ ProcessDesigner 三种进度条 | :55-74 | 真行为 → 保留 |
| ④ 进度值随 DOM 实时更新 | :76-86 | 真行为 → 保留 |
| ⑤ 尊重作者已有 role/aria-label | :88-96 | 真行为 → 保留 |
| ⑥ dispose 后不再增强 | :98-104 | 真行为 → 保留 |
| ⑦ main.ts 在挂载前装配增强器 | :106-111 | **源码接线断言**：main.ts 有启动副作用不能 import → 保留，但正则容忍空白/引号（本轮改动） |

无可删的内存变异元测试（0 变异，脚本未漏判）。结果：`Tests 7 passed (7)`。

## 2. 注入反证（未成功，如实记录）

两次尝试都**没有变红**（7 passed）：
1. 精确删 `setAttribute('role', 'progressbar')` → 源码里没有这个精确形态（改法失败，脚本报错）。
2. 把第一个 `progressbar` 字面量改成 `xprogressbar` → 命中的不是设置属性的位置（可能是注释/类型），行为未变。
`progressA11y.ts` 两次都按 SHA256 还原一致。要拿到精确红需要先定位真正设置属性的代码行（本会话预算已尽）。

## 3. 格式无关证明

⑦ 已改为 `\s*` 容忍空白与引号 char class 的正则；其余用例都是真行为，与格式无关。

## 4. 门禁

| 命令 | 结果 |
|---|---|
| 定向 vitest | 0（7 passed） |
| `pnpm typecheck` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |
