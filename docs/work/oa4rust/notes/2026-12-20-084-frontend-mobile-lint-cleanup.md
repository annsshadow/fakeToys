# frontend+mobile lint 清理：基线与两轮修复尝试（均因契约测试回归回滚）（t649）

- 日期：2026-12-20
- 范围：`oa4rust/frontend/**`、`oa4rust/mobile/**`（最终零改动）+ `oa4rust/biome.json`（1 处配置）
- 结论：**没有把诊断数降下来**。两轮 `biome check --write` 都让 source-pinning 契约测试变红，已全部回滚；最终只保留 1 处 CSS 解析配置修复，工作树测试全绿。

## 1. 基线（frontend + mobile，JSON reporter 全量）

命令：`pnpm exec biome check --reporter=json frontend mobile` → EXIT=1，**1246 条诊断**：

| 规则 | 条数 |
|---|---|
| `lint/style/useTemplate` | 679 |
| `format` | 282 |
| `assist/source/organizeImports` | 122 |
| `lint/correctness/noUnusedImports` | 60 |
| `lint/suspicious/noExplicitAny` | 47 |
| `lint/complexity/useLiteralKeys` | 15 |
| `lint/complexity/noImportantStyles` | 8 |
| `lint/suspicious/noPrototypeBuiltins` / `noAdjacentSpacesInRegex` / `useArrowFunction` / `noAssignInExpressions` | 各 4 |
| `noEmptyCharacterClassInRegex` / `noUnusedFunctionParameters` | 各 3 |
| 其余（noDescendingSpecificity、useImportType、useVueNextTickPromise、useMathMinMax、useOptionalChain、parse 等） | 各 1–2 |

（`parse` 1 条 = `frontend/apps/desktop/src/styles/o2-design.css:8`「Tailwind-specific syntax is disabled」。）

## 2. 尝试 A：仅 safe fixes（`biome check --write frontend mobile`）

- 结果：299 个文件被改写（format + organizeImports 等 safe fix）。
- 回归：**全量 vitest 23 failed / 15 files**（例如 `R563.loginAccountAdmin` 4 failed、`R525.desktopVisualRhythm` 3 failed、`R538.approvalFormFields` 2 failed …）。
- 原因：大量契约测试以**源码文本**为断言（`expect(SRC).toContain(<精确字符串>)`），格式化/import 重排改变了原文。
- 处置：`git restore frontend mobile` 回滚（回滚后 358 files / 2669 tests 全绿）。

## 3. 尝试 B：A + `--unsafe --only=style/useTemplate`（单规则）

- 结果：164 个文件被改写。
- 回归：**33 failed / 20 files**（比 A 更多）。
- 处置：同样 `git restore` 回滚。

## 4. 最终保留的改动

`oa4rust/biome.json`：

```json
  "css": {
    "parser": { "tailwindDirectives": true }
  },
```

理由：`o2-design.css` 是 Tailwind v4 指令语法，biome 的 CSS 解析器默认拒绝；开启后 `parse` 诊断消失（1 条），且不改变任何运行时行为。这是本轮唯一落地的修复。

## 5. 残余（全部，按基线表）

useTemplate 679、format 282、organizeImports 122、noUnusedImports 60、noExplicitAny 47、useLiteralKeys 15、noImportantStyles 8、其余小项 ≈ 32（含已修的 parse）。
原因分类：
- **自动可修但会让契约测试红**：useTemplate、format、organizeImports、noUnusedImports（需在同一提交里更新 source-pinning 测试）。
- **需业务判断**：noExplicitAny（47，要真实类型）、noImportantStyles（8，要样式判断）、noAssignInExpressions（4）。
- 其余小项同理。

## 6. 建议

开一个专单 / 专属分支：`biome check --write frontend mobile` → 全量 vitest 的 23 条红逐个把「源码文本断言」更新为新原文（这些测试的意图是字段/行为契约，不是排版）→ 再处理 noExplicitAny/noImportantStyles → 最后重跑 typecheck/vitest。在共享工作树里分步做，每次回滚成本很高。

## 7. 门禁

| 命令 | 结果 |
|---|---|
| `pnpm typecheck` | 0 |
| `pnpm exec vitest run`（回滚后） | 0（358 files / 2669 tests） |
| `pnpm lint` | 1（与基线同量级；只少了 1 条 parse） |
| `node scripts/check-docs-integrity.mjs` | 0 |

未碰 `docs/**`，未碰 `.local.keys`，未 git add/commit/push。
