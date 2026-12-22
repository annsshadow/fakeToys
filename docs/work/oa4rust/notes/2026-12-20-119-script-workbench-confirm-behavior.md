# ScriptWorkbench 删除确认：源码切片断言转挂载行为断言（T742）

- 日期：2026-12-20
- 范围：`oa4rust/frontend/apps/desktop/src/components/scriptWorkbenchConfirm.test.ts`（只改这一份测试）
- 判据：沿用 note 083/091。能行为化的改行为；不可行为化的保留并写理由；冗余删除并注明覆盖者。

## 1. 逐条判断（原 2 条）

| 原断言 | 分类 | 处置 |
|---|---|---|
| 确认绑定是异步的（Promise），不是原生布尔 `confirm`：从源码切出本地 `confirmMsg` 包装器再 `new Function` 执行，或断言 import 行来自 `../utils/toast` | 可行为化 | **改行为**：真挂载 `ScriptWorkbench`，用替身截住 `confirmMsg`（返回可控 Promise）。断言删除在 Promise **resolve 之前零发生**、resolve `false` 零删除、resolve `true` 才真删。 |
| 不得有本地原生 `confirmMsg` 包装器；`script` 里不得出现 `window.confirm` | 可行为化 | **改行为**：`vi.spyOn(window, 'confirm')` 全程断言**未被调用**（原生包装器的症状就是会调它）。 |

**不可行为化：0 条。保留：0 条。** 旧源码切片判据整族删除；覆盖者就是本文件这支挂载用例。

## 2. Harness

真挂载 `ScriptWorkbench.vue`（`createApp` + jsdom），传它的公开接口 `title` 与 `adapter` 替身
（`list/load/versions/create/save/remove`，`remove` 记录被删 id）。模块边界替身：
`../utils/toast`（`confirmMsg` 返回可控 Promise）、`codemirror` / `@codemirror/*`（重型编辑器依赖）。
不替身被测组件。

## 3. 注入证明（改坏行为 → 精确红 → 还原 SHA 一致）

把 `remove()` 里的守卫 `if (!activeId.value || !(await confirmMsg('确定删除该脚本？'))) return`
注入成 `if (!activeId.value) return`（不再等待确认）：

```
× 确认是异步的：resolve 之前零删除，false 零删除，true 才删；全程不调原生 confirm
AssertionError: 删除没有经过 confirmMsg: expected [] to have a length of 1 but got +0
```

还原后 `ScriptWorkbench.vue` SHA256 前后一致：

```
2BE1A6A500382E24DA735511262EF84EF0EFAB6180CC6EA86C5B31061C973AFE
```

## 4. 格式无关证明（只改引号）

把 `import { confirmMsg, toast } from '../utils/toast'` 改成双引号：

- 新行为用例仍 **1 passed**（ESM 解析与引号风格无关）；
- 旧 needle（`script.indexOf("from '../utils/toast'")`，旧用例据此取 import 行）命中 **False** ⇒ 旧断言必红。

随后还原，SHA 回到 `2BE1A6A5…`。

## 5. 门禁（exit code）

| 命令（`oa4rust/`） | 退出码 | 结果 |
|---|---|---|
| `npx vitest run frontend/apps/desktop/src/components/scriptWorkbenchConfirm.test.ts` | 0 | 1 passed |
| `npm run typecheck` | 0 | 全包通过 |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |

（按任务要求不跑全量。）

## 6. 边界

- 只改这份测试；产品代码零改动（注入/格式实验后逐字节还原并复核 SHA）。
- 未碰 `.local.keys`，未 git add/commit/push。
