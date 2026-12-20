# 2026-12-20 R527 消息中心时间展示契约：源码断言转行为断言

- 范围：note 088 分诊表 #17（P1），指定行 `apps/desktop/src/views/R527.messageCenterDateTime.contract.test.ts`
- 任务：t808（attempt 2），仅改该族测试 + 本 note；未编辑 note 088 / 134；未碰 `.local.keys`；未 git 操作。

## 背景

`/workbench/messages` 的待阅概览与近期消息每行曾直出 `2026-11-25 12:49:21.785622+08`。原测试 5 个 it / 136 行，锁三件事：复用 `utils/date.ts` 的 `formatBusinessDateTime`、三渲染点统一 `YYYY-MM-DD HH:mm` 且空值/解析失败回落「—」、运行时 DOM 无秒无时区后缀。

## 逐条判定（源码断言 → 行为断言）

目标测试文件 `MessageCenterView.vue` 时间实现关键行：L16 概览 `{{ item.createTime }}`（`noticeItems` 已在 L59 经 `timeText` 格式化）、L32 列表行 + 详情 `{{ timeText(row.createTime) }}`、L44 import、L58 `timeText` 函数。

| 原断言 | 判定 | 覆盖者 / 理由 |
|---|---|---|
| it1 L76 `import { formatBusinessDateTime, parseServerDate }` | 删 | 由「时间形态」it 以 `formatBusinessDateTime(RAW)` 期望值逐项比对（调用级等价：输出等于既有函数结果即证明复用，无需读源码 import 文本） |
| it1 L77 `not new Intl.DateTimeFormat` | **保留** | jsdom 只看渲染结果，无法区分「复用既有」与「另写输出等价的格式化器」；"不得引入新实现路径"只能用源码正则守卫。正则对空白/引号不敏感，非脆弱 needle |
| it1 L78 `not toLocaleString(` | **保留** | 同上 |
| it1 L79 `not getFullYear()` | **保留** | 同上 |
| it1 L80 `timeText` 函数定义精确字符串 | 删 | 由「空值/解析失败回落」it 的 DOM 断言（cells[2]/[5]/[6] === '—'、DOM 不含 `not-a-date`）覆盖 |
| it2 L85 `createTime: timeText(row.createTime)` | 删 | 由「时间形态」it timeCells 7 项（概览 3 + 列表 4）覆盖 |
| it2 L86/L87 `{{ timeText(row.createTime) }}` 恰 2 处 | 删 | 由「时间形态」it（列表行 + 详情 meta）覆盖 |
| it2 L88/L89 无原始插值 | 删 | 由「无秒无时区」it +「时间形态」it 覆盖 |
| it3 真挂载 DOM（形态/无秒/无时区/回落/详情） | **保留并拆为 3 个独立 it** | 原意分离：①时间形态（调用级等价）②无秒无时区 ③空值/解析失败回落 |
| it4 内存变异元测试（`vi.doMock` 换恒等） | 删 | 由外部注入反证 A1 覆盖（改源码 timeText 回退，行为断言精确红 + SHA 还原） |
| it5 字符串 replace 元测试 | 删 | 由外部注入反证 A3 覆盖（注入 Intl 单例，源码守卫精确红 + SHA 还原） |

改写后 4 个 it：`1` 源码静态守卫（Intl/toLocale/getFullYear 三条正则）；`2` 三渲染点时间形态（非回落项 4 个，调用级等价 + 详情 meta）；`3` DOM 无秒无时区（概览/列表/详情）；`4` 空值/解析失败回落「—」。

## 反证（精确红 + SHA256 还原一致）

源文件 `MessageCenterView.vue` SHA256 基准 `839889F34D3F54DE72227DE02F8A19D311154DE731945634859A3549C35E9BC3`。

| 注入 | 改动 | 结果 | SHA 还原 |
|---|---|---|---|
| A1 格式化回退 | `formatBusinessDateTime(value)` → `String(value)`（保留回落） | 只红 it2 + it3：it2 `expected '2026-11-25 12:49:21.785622+08' to be '2026-11-25 12:49'`；it3 `DOM 仍出现秒 not to match /\d{2}:\d{2}:\d{2}/`。it1/it4 绿 | 一致 |
| A2 回落回退 | `: '—'` → `: String(value)` | 只红 it4：`解析失败值被直出 not to contain 'not-a-date'`。it1/it2/it3 绿 | 一致 |
| A3 引入 Intl 单例 | 注入 `const badIntl = new Intl.DateTimeFormat('zh-CN')` | 只红 it1：`不得新增 Intl.DateTimeFormat 单例 not to match /new Intl\.DateTimeFormat/`。it2/it3/it4 绿 | 一致 |

三次注入 `exit=1`，`finally` 还原后 SHA256 均等于基准，`git diff` 无 `MessageCenterView.vue` 残留。

## 格式无关证明

只改源码空白/引号、不改行为：import 单引号 → 双引号、timeText 单行 → 多行带缩进。结果：
- 旧 needle `import { formatBusinessDateTime, parseServerDate } from '../utils/date'`：`OLD_IMPORT_NEEDLE_MATCH=False`
- 旧 needle `function timeText(value: unknown): string { return parseServerDate(value) ? formatBusinessDateTime(value) : '—' }`：`OLD_FN_NEEDLE_MATCH=False`
- 新断言：`Tests 4 passed (4)`，`FORMAT_PROOF_EXIT=0`
- 还原 SHA 一致。

即旧精确字符串断言在等价格式改写下会红，新行为断言仍全绿——证明新断言不依赖源码文本布局。it1 的三条正则守卫对空白/引号不敏感，也全绿。

## 门禁

| 命令 | 结果 |
|---|---|
| `npx vitest run src/views/R527.messageCenterDateTime.contract.test.ts`（基线 5 it） | 5 passed, exit 0 |
| 同上（改写后 4 it） | 4 passed, exit 0 |
| `npm run typecheck`（= `tsc --noEmit`，项目脚本） | TYPECHECK_EXIT=0 |
| `node scripts/check-docs-integrity.mjs`（写入本 note 后） | 58 份 solutions、失效 0，DOCS_EXIT=0 |

注：首次误用 `npx vue-tsc --noEmit` 临时拉取 vue-tsc@3.4.3（TS7 弃用告警 `TS5101 baseUrl deprecated`，exit 2），系非项目锁定版本的工具噪声；改用项目脚本 `npm run typecheck`（`tsc --noEmit`）后 exit 0。

## 结论

指定行 #17 的契约断言已从「源码文本精确字符串」转为「真挂载 DOM 行为 + 调用级等价」；仅保留 3 条 jsdom 无法行为化的静态正则守卫并写明理由。所有保留原意有独立 it，三条外部注入各自精确红且 SHA 还原一致，格式无关证明通过。
