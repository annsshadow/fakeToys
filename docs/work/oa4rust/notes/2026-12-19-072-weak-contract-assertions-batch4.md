# 契约测试弱断言排查（第四批）（t585）

- 日期：2026-12-19（工作树取证时间：2026-12-18）
- 判据：prop 级注入（改错/删掉被断言组件的属性）后断言仍绿 = 弱断言。
- 方法（自动化、可复现）：对每个契约文件，取其裸标签断言与它引用的 `.vue` 文件，删掉该标签块的最后一个属性后跑契约；无论结果都按原始字节还原并核对 SHA256。

## 1. 结果（本批处理 6 个候选）

| 契约文件 | 视图 / 标签 | 被删属性 | 注入结果 | 处置 |
|---|---|---|---|---|
| `R27.messageCenter` | MessageCenterView.vue `<AsyncState>` | `@retry="reload"` | **绿（弱）** | 尝试收紧两次（`b` → 整份 `text`）注入后**仍绿** ⇒ **尚未有效收紧**，如实记录 |
| `R29.approvalCc` | ApprovalCcView.vue `<AsyncState>` | `@retry="reload"` | 红（合格） | 保留原样 |
| `R495.teamAttendanceExceptions` | MyTeamView.vue `<StatusTag>` | `:tone-map="ATTENDANCE_TONES"` | **绿（弱）** | 已收紧为逐字断言，同一注入 **红（exit 1）** |
| `R534.documentDetailUnwrap` | ContentDocumentsView.vue `<StatusTag>` | `:label-map="STATUS_LABELS"` | **绿（弱）** | 自动收紧后注入仍绿 ⇒ 撤回无效断言，如实记录 |
| `R583.attendanceDevToolsGate` | — | — | 无裸标签断言 | 跳过 |
| `CalendarApp.business` | `<form>` | — | 原生标签，非组件，无可注入属性 | 跳过 |

## 2. 统计

- 处理：4 个有候选的文件
- 合格（注入即红）：1（R29）
- 已收紧且复证变红：1（R495）
- 确认为弱、但本轮未能有效收紧：2（R27、R534）—— 原因：被断言的属性在测试取的切片/整份源码里出现多次或不在切片内，逐字断言没抓到注入点；需下一轮改成「对具体标签块做精确匹配」。
- SHA 还原：全部 `restored_sha_equal=True`。

## 3. 门禁退出码

| 命令 | 退出码 |
|---|---|
| 全量 `pnpm exec vitest run` | 0（2669 passed） |
| `pnpm typecheck` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |

## 4. 剩余待查

- R27 / R534 的二次收紧（需精确到标签块）。
- t575 note §1 列表里其余的契约文件。
