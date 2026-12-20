# ScriptCodeEditor 补全源：源码切片断言转行为断言（T710）

- 日期：2026-12-20
- 范围：`oa4rust/frontend/apps/desktop/src/components/ScriptCodeEditor.completion.contract.test.ts`（只改这一份测试）
- 判据：沿用 note 083/091。能行为化的改行为；不可行为化的保留并写理由；被覆盖的冗余删除并注明覆盖者。
- 事实校正：任务书写的是 `views/ScriptCodeEditor.contract.test.ts`，实际文件是 note 088 那一行的
  `components/ScriptCodeEditor.completion.contract.test.ts`（以 note 088 为准）。

## 1. 逐条判断（原 4 条）

| 原断言 | 分类 | 处置 |
|---|---|---|
| source exposes `XSCRIPT_COMPLETIONS` 与抽出的函数体（切片非空） | fixture 自证 / 冗余 | **删除**：它只证明切片器切到了东西，而切片本身正是脆弱点；覆盖者 = 下面两条真调用用例 |
| `XSCRIPT_COMPLETIONS` 恰好 14 项且顺序固定 | 可行为化 | 改行为：调用组件注册的真实补全源，断言 `options.map(label)` 精确等于 14 个标签 |
| 有匹配时返回 from/options/validFor 且不抛 ReferenceError | 可行为化 | 改行为：同上，另断言 `from`、`validFor` 对 `workContext` 为真、对 `a-b` 为假 |
| 无匹配时返回 null | 可行为化（分支） | 保留为行为：直接调用真实函数传 `matchBefore: () => null`。真实 CompletionContext 下 `matchBefore` 的 `/[\w$]*` 永远能匹配（哪怕空串），所以这一支只能直接调用到达 —— 它是函数契约的一部分，不是源码断言 |

## 2. Harness（真挂载 + 只替身重型依赖的模块边界）

挂载真实 `ScriptCodeEditor.vue`（`createApp` + jsdom）。重型依赖 `codemirror` / `@codemirror/{autocomplete,commands,state,view}`
按**模块边界**替身（任务允许），但**不替身被测组件**：

- `autocompletion({ override: [...] })` 的替身把组件自己传进来的补全源截获下来；
- 用例拿真实上下文对象去调用这个真实 `xscriptCompletion`。

## 3. 注入证明（改坏行为 → 精确红 → 还原 SHA 一致）

把 `options: XSCRIPT_COMPLETIONS` 注入成 `XSCRIPT_COMPLETIONS.slice(0, 3)`：

```
× 有匹配时返回 from / 14 个选项 / validFor，且选项顺序固定
AssertionError: expected [ 'this', 'workContext', …(1) ] to deeply equal [ 'this', 'workContext', …(12) ]
```

还原后 `ScriptCodeEditor.vue` SHA256 前后一致：

```
A2830727202B1EDBED2C2D8C8796D75D2D83FCA58BD181A9827EE1AE90FEAEBA
```

## 4. 格式无关证明（只改空白）

把 `XSCRIPT_COMPLETIONS` 数组的收尾 `]` 缩进两格（纯空白变化）：

- 新行为用例仍 **2 passed**；
- 旧切片锚点 `\n]` 不再存在 ⇒ 旧 `sliceBlock(...)` 返回空串（`arrText` 为空，旧的两条断言必红）。

随后还原，SHA 回到 `A2830727…`。

## 5. 门禁（exit code）

| 命令（`oa4rust/`） | 退出码 | 结果 |
|---|---|---|
| `npx vitest run frontend/apps/desktop/src/components/ScriptCodeEditor.completion.contract.test.ts` | 0 | 2 passed |
| `npm run typecheck` | 0 | 全包通过 |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |

（按任务要求不跑全量。）

## 6. 边界

- 只改这份测试；产品代码零改动（注入/格式实验后逐字节还原并复核 SHA）。
- 未碰 `.local.keys`，未 git add/commit/push。
