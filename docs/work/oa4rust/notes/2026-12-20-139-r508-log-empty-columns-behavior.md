# R508.logEmptyColumns 契约断言转行为断言（t804）

- 分诊行：note 088 剩余 P1 表 #13 `apps/desktop/src/views/R508.logEmptyColumns.contract.test.ts`（1 条 / 101 行 / 有同族先例）。
- attempt 2，`attempt_id = b16025bc-4064-42e5-8b50-f896d562112e`。
- 纪律：只改该族测试与新 note；未编辑 note 088/134（captain 统一批量标注）；未碰 .local.keys；未 git 操作。

## 逐条判断（原 2 个 it）

| 原 it | 断言性质 | 处置 | 依据 |
|---|---|---|---|
| ① 三种状态在 DOM 中可区分（真挂载）+ 末行时间兜底源码断言 `expect(src()).toContain("item.create_time ? ... : '—'")` | 真挂载 DOM 行为 + 1 条夹带的源码断言 | 行为部分保留；源码断言删除、改为新增无 create_time 行的 DOM 断言 | 时间兜底可用 jsdom 构造行覆盖，无需读源码 |
| ② 不再压成「—」：静态反证（4 条 `not.toContain("\|\|'—'")` / `toContain("columnLabel(...)")`） | 源码文本断言 | 删除，原意由 ① DOM 覆盖 | 若退回 `\|\|'—'` 或 columnLabel 压三态为一，①的 rows[1][1]/rows[2][1]/rows[1][5]/rows[2][5] 必红 |

- 无 jsdom 无法断言项；无模板接线需容忍空白正则项（模板接线已由 ①的渲染文本覆盖）；无内存变异元测试项。

## 改写后行为断言（2 个独立 it）

1. **①三态可区分**：真挂载（mock vue-query + @oa4rust/sdk），渲染四行（有值/空串/字段缺失/时间缺失），DOM 断言 app 列 `app-oa`/`未关联应用`/`未采集应用`，IP 列 `192.0.2.1`/`IP 为空`/`未采集客户端 IP`，时间列有值截到分钟。覆盖原 ② 全部 4 条源码断言原意。
2. **②时间字段缺失兜底**：新增第四行 `r508-notime`（无 create_time），DOM 断言其时间列显示 `—`。替代原第 90 行源码断言 `expect(src()).toContain(...)`。

harness 复用同族先例（t756/t797/t801 的 `createApp` + mock + 真挂载）。断言只读真实渲染的 `td.textContent`。

## 可证伪（两次精确注入，交叉验证）

- **注入 1（columnLabel 三态压成「—」）**：`LogViewerApp.vue:104-108` 的 `columnLabel` 函数体临时换成 `return '—'` → ①红、②绿（`Tests 1 failed | 1 passed`，`INJECT1_EXIT=1`，失败点 `R508...:87`即①的 app/IP 三态断言）；还原 SHA256 前后均 `63651A551129541696467CCEC568399AA652CA094F0F8738BD2C556DCAB6AE31`，`SHA1_MATCH=True`。
- **注入 2（时间兜底改 N/A）**：模板 `: '—'` 临时改成 `: 'N/A'` → ②红、①绿（`Tests 1 failed | 1 passed`，失败点 `R508...:106`即②的时间兜底断言）；还原 SHA 一致，`SHA2_MATCH=True`。
- 两次注入各自只让对应一条断言红，证明两条行为断言彼此独立、精确咬住各自契约。
- **格式无关**：`columnLabel(item.app_id, '未采集应用', '未关联应用')` 改成带空格 `columnLabel( item.app_id , '未采集应用' , '未关联应用' )`（纯空白，旧源码 needle 必红）→ 新 DOM 断言 2/2 绿（`FMT_EXIT=0`），还原 SHA 一致。证明新断言咬住行为而非源码文本格式。

## 门禁

- 定向 `cd apps/desktop && npx vitest run src/views/R508.logEmptyColumns.contract.test.ts` → 2 passed。
- `npx tsc --noEmit` → exit 0（有代码改动，typecheck 已跑）。
- `node scripts/check-docs-integrity.mjs` → exit 0（58 solutions / 失效 0）。
- 工作树：仅 `R508.logEmptyColumns.contract.test.ts` 被改；`LogViewerApp.vue` 两次注入后已还原、SHA 与基线一致，工作树干净。
