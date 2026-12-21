# t1018 桌面端日期/金额格式化一致性与时区展示审计

- 日期：2026-12-21
- 任务：t1018（attempt 2 / `9ee18ec7-a97f-436e-843f-2a3779536485`）
- 范围：`oa4rust/frontend` 全部日期/金额/数字展示点

## 1. 取证：格式化点清单（生产代码）

### 日期/时间
| 位置 | 口径 |
| --- | --- |
| `utils/date.ts:18` `monthEndYMD` | UTC 计算，无时区依赖 |
| `utils/date.ts:41` `parseServerDate` | 无时区串按**浏览器本地**构造 Date；带 Z/偏移交给 `new Date` |
| `utils/date.ts:89` `formatServerDateTime` | `Intl`/`toLocaleString('zh-CN')`，输出「12/21 10:30」，**已无生产调用方**（只剩契约测试） |
| `utils/date.ts:109` `formatBusinessDateTime` | 读 Date 的**本地**字段拼 `YYYY-MM-DD HH:mm`，20+ 视图在用 |
| `utils/date.ts:129/138` `businessTodayYMD/YM` | 固定 UTC+8 平移后读 UTC 字段 |
| `utils/calendarGrid.ts:17` `calendarBusinessToday` | 同上，UTC+8 |
| `views/timerStart.ts:35` `beijingNow` | 另一份 UTC+8 偏移常量（与 date.ts 重复） |
| `views/AttendanceApp.vue:641-645` `fmtDate` | `toLocaleDateString('zh-CN', {month,day})` → 「12/21」，全仓唯一斜杠日期 |
| `views/AttendanceApp.vue:1490/1631/1654/1738/2025-2026` | 默认年月用 `new Date().getFullYear()/getMonth()`（浏览器本地时区） |
| `views/LogViewerApp.vue:164-167` | 日期筛选 `String(create_time).slice(0,10)` 与 `<input type=date>` 直接比字符串 |
| `views/AttendanceApp.vue:2145` | `dateInputValue` 把值裁成 `YYYY-MM-DD` 填表单，属输入归一，不是展示 |

列表页统一调用点（摘录）：`ApprovalDoneView.vue:37,41,68`、`ApprovalCcView.vue:28,54`、`ApprovalTaskDetail.vue:242,343`、`ApprovalTodo.vue:25`、`AnnouncementAdmin.vue:76`、`CalendarApp.vue:118,157,182`、`CollectView.vue:186`、`ContentChannelsView.vue:58`、`ContentDetailView.vue:112-154`、`ContentDocumentsView.vue:317,344`、`ContentFilesView.vue:33`、`ContentReviewView.vue:167`、`DraftBoxView.vue:70`、`LogViewerApp.vue:51`、`MessageCenterView.vue:58`、`RecycleApp.vue:285`、`StartProcessView.vue:36,152`、`StartedWorkView.vue:34`、`WorkbenchTodo.vue:43`、`WorkbenchToday.vue:32`。

### 数字/金额
- `utils/formatNumber.ts:14` `formatPercent`（三页统计已收口，见文件头注释）。
- `utils/formatSize.ts:13` `formatFileSize`（文件列表/预览已收口）。
- `AttendanceApp.vue:637` `workHoursText`：`${value} 分钟`。
- `EChartsView.vue:93,105,126`：图表值 `Number(...) || 0`。
- 其余计数直接插值。
- **金额：前端没有任何金额展示点**。`金额` 只出现在表单字段标签（`formFieldLabels.ts:13`、`XformRuntime` 字段定义、BPMN 示例 `amount`）与测试夹具里，没有 ¥/元 渲染，也没有金额比较或相加。

## 2. 判据逐条结论

| 判据 | 结论 |
| --- | --- |
| 同一字段不同页面格式不同 | **缺陷**。考勤日期是「12/21」（`toLocaleDateString`），其它页面是「2026-12-21」或「2026-12-21 10:30」；`formatServerDateTime`（12/21 10:30）与 `formatBusinessDateTime`（2026-12-21 10:30）两种形态并存，前者已无生产调用方。 |
| 直接展示后端 UTC 字符串为本地时间（差 8 小时） | **缺陷（时区依赖）**。无时区串被 `parseServerDate` 当浏览器本地时间，带 Z/偏移的串又按浏览器本地字段展示：同一数据在上海机器显示 09:44、UTC CI 显示 01:44。后端是北京时间业务系统（业务日界/签到/定时器均 UTC+8），展示必须以 UTC+8 为准。 |
| NaN/无效日期显示 Invalid Date | 未发现泄漏：`formatBusinessDateTime` 回落原串，`formatBusinessDate` 返回占位符；`fmtDate` 原来回落 `String(d)`。已有契约覆盖，新增测试继续锁。 |
| 金额用浮点直接比较/相加 | 无金额逻辑，无从违规；`formatMoney` 明确只做展示舍入，金额运算必须留在后端定点数。 |
| 时区依赖浏览器 locale 导致测试不稳定 | **缺陷**。`businessDateTime.contract.test.ts` 原用本地 getter 与 `new Date(2026,11,10,...)` 本地构造做期望值，在不同时区的 CI 上结果不同。 |

## 3. 时区策略（决定与理由）

**策略：展示一律用业务时区 UTC+8（Asia/Shanghai 墙钟）。**

- 无时区串（后端返回的北京墙钟，含 `/` 分隔）**原样展示字段**，不做任何时区换算；
- 带 `Z`/`±hh:mm` 的串、数字时间戳、Date 实例视为**瞬时**，换算到 UTC+8 后展示。

理由：后端业务日界、签到、定时器都按 UTC+8（`businessTodayYMD`、`beijingNow`、timer 的 naive UTC 换算），桌面端必须与后端同一墙钟；Asia/Shanghai 自 1991 年无夏令时，固定 +8 偏移与 IANA 时区在业务数据覆盖的日期上等价，且固定偏移不依赖运行时的 tzdata。实现只用 `getUTC*`，输出与运行环境时区无关。

## 4. 修改

- `utils/date.ts`
  - 导出唯一偏移常量 `BUSINESS_UTC_OFFSET_HOURS = 8`（`timerStart.ts` 复用之，删除重复常量）。
  - 新增内部 `businessWallClock(value)`：无时区串用 `Date.UTC` 承载墙钟字段（不换算），瞬时则 +8h 后取 UTC 字段。
  - `formatBusinessDateTime` 改为基于 `businessWallClock`，输出恒为北京墙钟（`YYYY-MM-DD HH:mm`，无效回落原值）。
  - 新增 `formatBusinessDate(value, fallback = '')`：同口径只到日 `YYYY-MM-DD`；默认空串便于与日期筛选值比较。
  - `parseServerDate`：把只带小时的偏移（后端历史形态 `+08`）规范为 `+08:00` 再解析（ISO 解析器对 `T` 分隔的 `+08` 直接 Invalid Date；纯日期尾部 `-10` 不会被误改）。
- `views/timerStart.ts`：改用 `date.ts` 的偏移常量。
- `views/AttendanceApp.vue`：`fmtDate` 改用 `formatBusinessDate`（去掉 `toLocaleDateString` 与 `parseServerDate` 导入）；5 处默认年月改用 `businessTodayYM()`（UTC+8），API 路径仍保持原来的不补零月份，prompt 仍补零。
- `views/LogViewerApp.vue`：日期筛选先按业务日归一，再与筛选值比较；无法解析的行在设了筛选时一律排除（原实现上界会把无效行放进来）。
- `utils/formatNumber.ts`：新增 `formatNumber(value, digits=0)`（手写千分位，不依赖 ICU/locale；无效占位 `—`；不输出 `-0`）与 `formatMoney(value)`（`¥1,234.50` / `-¥1,234.50`，只做展示舍入）。当前无金额展示点，`formatMoney` 是共享契约而非替换点。
- 测试：新增 `utils/businessTimezone.test.ts`（11 条）；`formatNumber.test.ts` 增加 7 条；`businessDateTime.contract.test.ts` 期望值改为显式 UTC 瞬时；`AttendanceApp.writeEnvelope.contract.test.ts` 的切片 harness 同步 stub `businessTodayYM`。

## 5. 测试与注入

- 定向回归：79 个测试文件 / 589 条全绿（`src/utils` 全量 + R5/R521/R603/R23/R527/R531/R532/R520/R523/R529/R565/R601/R537/R534/R607/R583/R593/R611/AttendanceApp.writeEnvelope/timerStart）。
- 注入：把 `BUSINESS_UTC_OFFSET_HOURS` 改为 0（错误时区策略）→ `businessTimezone.test.ts` **恰好 6 条红**，全部是瞬时换算用例；无时区串、无效值、占位符用例保持绿。还原后 `SHA256=89C2460F191256E3A324D984B7F69FEE5876FAD8391858915F79BDCC851A3E01` 与注入前一致，11/11 绿。

## 6. 门禁与并发观察

- desktop `npx tsc --noEmit`：exit 0
- 定向 vitest：79 files / 589 passed
- `node scripts/check-docs-integrity.mjs`：exit 0
- 全量 desktop 套件（291 文件 / 1770 条）有 7 文件 24 条失败，均与本次改动无关、且在我改动之前就存在或由他人并发改动引起：
  - `R541.calendarEventTime`、`CalendarApp.business`、`CalendarApp.tdz`、`R138.calendarType`：这些 harness 的 `useQuery` mock 只返回 `{ data }`，而 `CalendarApp.vue:590`（他人 16:34 的改动）解构了 `eventsError`；
  - `R595.attendanceDetailRealTime`：它按 `api.get(...).then((r: any) => {` 形态抽取明细块，而 `AttendanceApp.vue:583` 现在是 `const r: any = await api.get(...)`；
  - `designTokens.ratchet`（硬编码色值计数）、`StateComponents`（ApprovalTodo/ApprovalTaskDetail 的 EmptyState 守卫）：不涉及本次改动的文件。
