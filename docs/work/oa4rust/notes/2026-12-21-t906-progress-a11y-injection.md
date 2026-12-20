# progressA11y 断言收口与注入反证（T906）

- 日期：2026-12-21
- 任务：t906（note 152 下一行；attempt 2 / `87b208c0-c796-42cd-9eb8-588427dc0630`）
- 选取行：note 152 第 **43** 行 `apps/desktop/src/utils/progressA11y.contract.test.ts`（112 行 / 2 源码断言 / 0 变异）
- 文件：`oa4rust/frontend/apps/desktop/src/utils/progressA11y.contract.test.ts`
- 范围：只改该测试 + 本 note；不碰 `.local.keys`；不 git 操作。未编辑 note 152。

## 1. 并发与前置

`git status --porcelain`（只读）：
```
 M oa4rust/frontend/packages/apis/src/index.ts
 M oa4rust/frontend/packages/core/src/safeRedirect.contract.test.ts
```
两处都是 aug-oc 在途文件，本单完全避开。

选本行的理由：note 167（t865）已判断过本文件，但明确留下「注入反证未成功、本会话预算已尽」，是本清单里唯一自认未收口的行；其余行都有独立的收口 note，重复做会违反「已完成工作不重复」。

## 2. 逐条判断

| 用例 | 判断 |
|---|---|
| ① FileManager 上传进度条 | 真行为（jsdom 真调 `installProgressA11y` 后断 DOM 属性）→ 保留 |
| ② 表单模拟进度条 | 真行为 → 保留 |
| ③ ProcessDesigner 三种进度条 | 真行为 → 保留 |
| ④ 进度值实时更新 | 真行为 → 保留 |
| ⑤ 尊重作者已有属性 | 真行为 → 保留 |
| ⑥ dispose 后不再增强 | 真行为 → 保留 |
| ⑦ main.ts 装配 | 源码接线：main.ts 有启动副作用不能 import，DOM/调用无法覆盖 → 保留并写理由（正则容忍空白/引号） |

无内存变异元测试（0 变异；本文件没有 `.replace` 变异或 `new Function` 元测试）。

## 3. 改动（唯一测试文件）

把原⑦一个 it 里的三个原意拆成三个独立 it，并在 import 正则里容忍多行尾逗号：

- `main.ts 引入进度条增强器`：`/import\s*\{\s*installProgressA11y,?\s*\}\s*from\s*['"]\.\/utils\/progressA11y['"]/`
- `main.ts 调用进度条增强器`：`callIndex() >= 0`
- `main.ts 在 app.mount 之前装配进度条增强器`：先断言 call 与 mount 锚点都存在，再断言 `callIndex < mountIndex`

拆分的意义：原写法里「顺序」断言在 call 缺失时 `-1 < mountIndex` 会假绿；现在顺序 it 自带存在性守卫，且注入时能精确指出断的是哪条接线。用例数 7 → 9。

## 4. 注入反证（逐条，精确红 + SHA256 还原）

基线 SHA256：
- `progressA11y.ts`：`F2E873E3F6DB3300D786B49860F5504CEE137715FDD3D784C1C8D023068DE989`
- `main.ts`：`1FB64C83C32B49C17E81DD4F6599D488FE78ABADDD22344F65EDD6B318486A91`

| # | 注入 | 结果 | 还原 |
|---|---|---|---|
| A | `progressA11y.ts` LABELS `'progress-bar': '上传进度'` → `'上传进度X'` | **1 failed / 8 passed**，仅①红 | SHA 还原一致 |
| B | `progressA11y.ts:88` `setAttribute('aria-valuenow', value)` → `'0'` | **5 failed / 4 passed**，①②③④⑤红、⑥与三个接线 it 绿 | SHA 还原一致 |
| C | `main.ts` 删除 `installProgressA11y()` 调用 | **2 failed / 7 passed**，仅「调用」与「顺序」红，「引入」绿 | SHA 还原一致 |

A 证明标签断言不是空转；B 证明实时更新断言能区分「首次赋值」与「随 DOM 更新」；C 证明拆成三个 it 后能定位到具体接线。每轮都先备份原文件，注入后从备份覆盖还原，再核对 SHA256。

## 5. 格式无关证明

对接线正则做合成输入验证（`node` 临时脚本，不入库）：

```
import variants: [ true, true, true, true ]
call variants: [ true, true, true ]
```

变体包括单/双引号、紧凑/多空格、多行带尾逗号；`installProgressA11y()` / `( )` / 换行括号。行为断言本身走 jsdom DOM，与源代码格式无关。

## 6. 门禁

| 命令 | 结果 |
|---|---|
| 定向 `npx vitest run frontend/apps/desktop/src/utils/progressA11y.contract.test.ts` | 9 passed，exit 0 |
| `npm run typecheck`（oa4rust 递归 7 包） | exit 0 |
| `node scripts/check-docs-integrity.mjs` | exit 0 |

## 7. 结论

note 152 第 43 行：真渲染行为 6 条全部保留；main.ts 接线 1 条保留并写理由、拆为 3 个可独立证伪的 it。3 组注入均精确红且 SHA256 还原一致，格式无关证明通过。
