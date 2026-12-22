# ScriptWorkbench 详情回填竞态：源码切片断言转挂载行为断言（T714）

- 日期：2026-12-20
- 范围：`oa4rust/frontend/apps/desktop/src/components/ScriptWorkbench.detailRace.contract.test.ts`（note 088 第 21 行那一族；只改这一份测试）
- 判据：沿用 note 083/091。能行为化的改行为；不可行为化的保留并写理由；被覆盖的冗余删除并注明覆盖者。

## 1. 逐条判断（原 4 条，全是源码切片断言）

| 原断言 | 分类 | 处置 |
|---|---|---|
| 竞态可达：列表行含 `@click="open(item)"` 且没有 `disabled`；`open` 里没有在途拦截 | 可行为化 | 改行为：连点「脚本 A」「脚本 B」，断言两次 `adapter.load` 都发生（a、b）且按钮没有被禁用 |
| `open` 用递增序号只认最新：`detailSeq` 出现位置、守卫在回填之前 | 可行为化 | 改行为：B 后点先回、A 后回，断言名称输入框仍是 `B-new`、版本历史仍是 B 的 `bob` 而不是 A 的 `alice` |
| 两段 `await` 后都校验、catch 中过期错误不落地（数守卫个数 ≥3） | 可行为化 | 改行为：B 成功后 A 的 load 被 reject，断言 `toast.error` 一次都没调、表单仍是 B；版本段由上一支覆盖 |
| 新建与删除都 `detailSeq++`，旧脚本不得回填空白表单 | 可行为化（新建一半） | 改行为：打开 A（挂起）→ 点「+ 新建」→ 放行 A，断言名称输入框仍为空。**删除那一半本轮未做**：它要先经由可访问确认框（`confirmMsg`）的真实交互，而新建与新序号是同一机制；如实记，不假装覆盖 |

**保留项：0。** 旧源码切片断言整族删除；覆盖者就是本文件四支挂载行为用例。

## 2. Harness

- 真挂载 `ScriptWorkbench.vue`（`createApp` + jsdom），传它自己的公开接口：`title` 与 `adapter` 替身（`list/load/versions/create/save/remove`）。
- `adapter.load` 返回逐 id 可控的 Promise，用来编排乱序返回。
- 模块边界替身（不替身被测组件）：`../utils/toast`（确认框与错误出口）、`codemirror` / `@codemirror/*`（重型编辑器依赖，与 R605b 同法）。
- DOM 读数：`input[placeholder="脚本名称"]`、`.version` 行的文本。

## 3. 注入证明（改坏行为 → 精确红 → 还原 SHA 一致）

删掉 `open` 里 `await props.adapter.load(...)` 之后的 `if (seq !== detailSeq) return`：

```
× 乱序返回：旧详情不得覆盖新表单与版本历史
AssertionError: 旧详情覆盖了新表单: expected 'A-old' to be 'B-new'
× 新建使在途详情失效：旧脚本不得回填到空白表单
AssertionError: 新建之后旧详情仍然回填: expected 'A-old' to be ''
（2 failed | 2 passed）
```

还原后 `ScriptWorkbench.vue` SHA256 前后一致：

```
2BE1A6A500382E24DA735511262EF84EF0EFAB6180CC6EA86C5B31061C973AFE
```

## 4. 格式无关证明（只改引号）

把模板里的 `@click="open(item)"` 改成单引号：

- 新行为用例仍 **4 passed**（Vue 对单引号同样解析，点击照常）；
- 旧 needle（`line.includes('@click="open(item)"')`）命中为 **False** ⇒ 旧断言必红。

随后还原，SHA 回到 `2BE1A6A5…`。

## 5. 门禁（exit code）

| 命令（`oa4rust/`） | 退出码 | 结果 |
|---|---|---|
| `npx vitest run frontend/apps/desktop/src/components/ScriptWorkbench.detailRace.contract.test.ts` | 0 | 4 passed |
| `npm run typecheck` | 0 | 全包通过 |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |

（按任务要求不跑全量。）

## 6. 边界

- 只改这份测试；产品代码零改动（注入/格式实验后逐字节还原并复核 SHA）。
- 删除那一半（remove 的 `detailSeq++`）本轮未行为化，理由见 §1 表。
- 未碰 `.local.keys`，未 git add/commit/push。
