# R5 日志只读导出：源码文本断言 → 真挂载行为（t781）

- 任务：t781（第七轮源码断言转行为），attempt `a59d2f74-1ae0-47d5-adce-41be093dcb69`。
- 对象：`oa4rust/frontend/apps/desktop/src/views/R5.logReadonlyExport.contract.test.ts`（note 088 第 149 行，P1）。
- 结论：5 条源码文本断言全部换成真挂载 `LogViewerApp.vue` 的运行时断言，0 条保留。

## 一、基线

旧测试只读 `LogViewerApp.vue` 源码：用 `tpl()`/`between()` 切模板片段，再 `toContain` 字符串；断言的是「源码里写了什么」，模板换行、引号、变量重命名都会红，而真正导出错数据却不会红。

## 二、原断言 → 新断言

| 原 it | 原断言 | 新断言 |
| --- | --- | --- |
| ① 筛选控件在「日志筛选」分区内 | 源码片段含 `v-model="dateFrom"` 等 | it1：`[role=region][aria-label=日志筛选]` 内存在 `#log-date-from`/`#log-date-to`/`#log-level`；并验证筛选真的改变表格：级别 `warn` → 8 行且全含 warn；日期 ≥ 2026-12-20 → 6 行 |
| ② 导出按钮在分区内 + 纯前端只读导出 | 源码含 `@click="exportCsv"`、`new Blob(`、`URL.createObjectURL(`、`filtered.value.map` | it2：分区内点 `[data-testid=log-export-csv]`；`URL.createObjectURL`/`revokeObjectURL` 各 1 次；捕获的 Blob 文本 = 表头 + 8 条 warn（证明导出的是当前筛选结果） |
| ③ 零写端点 | 源码不含 `api.post/put/delete` | it3：`api.get` 只 1 次且为 `/log/list`；导出后 `post/put/delete` 均 0 次 |
| ④ CSV 真字段真名 | 源码含 `['id', 'id']` 等 8 对、不含 4 个假字段 | it4：表头逐字等于 `id,app_id,operation_type,operation_level,operation_detail,person_id,ip_address,create_time`；不含 `title/processName/applicationName/createTime`；首行数据逐字段 |
| ⑤ 分页控件在结果分区内 | 源码片段含 `aria-label="日志分页"`、`v-for="item in paged"` | it5：`nav[aria-label=日志分页]` 在「日志结果」分区内；25 行默认 20；下一页 5 行且「第 2 / 2 页」；每页改 10 → 10 行且「第 1 / 3 页」 |

## 三、测试方案

- mock `@oa4rust/sdk` 的 `api`（`get` 返回 25 行夹具，其余记 spy）、mock `@tanstack/vue-query`（`useQuery` 的 `queryFn` 真执行）。
- `CapturingBlob` 替身 + `URL.createObjectURL/revokeObjectURL` 桩 + `HTMLAnchorElement.prototype.click` spy，从而能读到导出的 CSV 原文。
- 真 `createApp(LogViewerApp).mount(host)`，等 40 轮微任务。

## 四、注入反证

`exportCsv` 的 `filtered.value.map` → `items.value.map`（导出全部而不是筛选结果）：

- 只有 it2 红：`AssertionError: 表头 + 8 条 warn: expected 26 to be 9`；其余 4 条绿。
- 还原后 SHA256 `63651A551129541696467CCEC568399AA652CA094F0F8738BD2C556DCAB6AE31` 前后一致，git status 无输出。

## 五、门禁

- `npx vitest run src/views/R5.logReadonlyExport.contract.test.ts`：5 passed。
- `npx tsc --noEmit`（apps/desktop）：exit 0。
- `node scripts/check-docs-integrity.mjs`：exit 0（58 份 solutions、失效 0、tracked 7488）。
- 未 `git add`/commit/push；未碰 `.local.keys`。
