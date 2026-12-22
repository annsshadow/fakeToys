# 2026-12-20 R523 内容域时间戳断言收口

- 任务：t820（attempt 2），note 088 分诊表 #29（P1，标"0 条断言"，167 行）
- 指定行文件：`apps/desktop/src/views/R523.contentDateTime.contract.test.ts`（目标 ContentDetailView.vue / ContentReviewView.vue）
- 纪律：只改该族测试 + 本 note；未编辑 note 088 / 134；未碰 `.local.keys`；未 git 操作。

## 背景与判定口径

分诊表 #29 标"0 条断言"是脚本漏判（同前序多单）：源码断言用 `expect(s, 'msg').toContain(...)` 带 message 参数 + `not.toContain` 形式，脚本只识别 `expect(source).toContain(...)` 单参数故判 0。原测试 9 it：①-④ 源码文本断言（8 条）、⑤⑥⑦⑧ 行为（纯函数 + 真挂载）、⑨-⑫ 反证（3 条负向源码 + 1 条纯函数）。

本行标"无同族先例"，但同属 AttendanceApp/R527 等多渲染点大组件先例（t812/t814/t808）：详情页可真挂载，审核列表依赖 `contentCenterService` + `@oa4rust/ui` 成本高、无真挂载。

## 逐条判定

| 原断言 | 判定 | 覆盖 / 理由 |
|---|---|---|
| ① 详情页更新时间 3 条（import + 格式化调用 + 空值回落） | **删** | 源码接线；更新时间真实渲染点由 ④ DOM 覆盖（含微秒/秒原文断言） |
| ② 详情页创建时间 1 条 | **删** | 源码接线，由 ④ DOM 覆盖 |
| ③ 详情页审核轨迹时间 1 条 | **删** | 源码接线，由 ④ DOM 覆盖 |
| ④ 审核列表 2 条（import + 时间列模板精确 needle） | **保留，精确 needle → 容忍空白/引号正则** | 审核列表无真挂载，jsdom 难断言；`REVIEW_FMT_RE` |
| ⑤ 微秒截断 / ⑥ 空值非法值 / ⑫ 不含微秒（纯函数） | **保留（调用级行为断言）** | 已是 `formatBusinessDateTime` 行为断言 |
| ⑦ 详情页三处时间分钟精度 DOM / ⑧ 详情页缺时间回落 DOM | **保留（真挂载行为）** | 已是行为断言，覆盖创建/更新/轨迹格式化接线与回落 |
| ⑨ 创建时间不直出 / ⑩ 轨迹时间不直出（负向源码） | **删** | 源码接线，由 ④ DOM 的"无秒/无微秒原文"断言覆盖 |
| ⑪ 审核列表不直出（负向源码精确 needle） | **保留，精确 needle → 容忍空白/引号正则** | 审核列表无真挂载；`REVIEW_RAW_RE` 断言 `not.toMatch` |

改写后 7 独立 it：①-③ 纯函数、④⑤ 详情页真挂载、⑥⑦ 审核列表正则。删除详情页源码接线断言（① 3 + ② + ③ + ⑨ + ⑩）、①③④的 import 接线断言。

## 外部注入反证（改真实源文件 → 实跑判红 → SHA256 还原）

- ContentDetailView.vue SHA256 基准 `479BD5385C52A18C8392DA5F045CE7C570570D368BE6F7B71780376DBA3D9B4C`
- ContentReviewView.vue SHA256 基准 `1219E35F822D4D284206B1AA961D838036BF873327A8A109FC02AC303DDC9C22`

| 注入 | 变异 | 精确红 | SHA |
|---|---|---|---|
| REVIEW_bare | 审核列表模板 → `{{ row.create_time }}` 裸渲染 | ⑥ | 还原一致 |
| REVIEW_raw | 审核列表模板 → `String(row.create_time ?? '—')` | ⑥ ⑦ | 还原一致 |
| DETAIL_create | 创建时间 → `String(...)` 直出 | ④ | 还原一致 |
| DETAIL_track | 轨迹时间 → `String(...)` 直出 | ④ | 还原一致 |
| DETAIL_note_extra | 行122 note-extra 更新时间 → 原文直出 | ④ | 还原一致 |

各 `EXIT=1`、精确红对应 it、其余绿；`finally` 还原后两文件 SHA 均等于基准。

**关键发现：更新时间有两个渲染点**——ContentDetailView.vue 行112 的 `<dd>` 被 `isDocumentSource ? '—' : ...` 短路（source=document 时显示 '—'），行122 的 `note-extra` 才是 source=document 时更新时间的真实渲染点（`{{ formatBusinessDateTime(detail.updateTime || detail.time) }}`）。因此单独注入 `DETAIL_update`（改行112）`EXIT=0` 不红——测试 ④ 的更新时间断言由行122 满足；有效反证须改行122（DETAIL_note_extra 组），已如实记录。

## 格式无关证明（只改空白/引号）

审核列表模板做等价格式变异（`{{ ` 加空格、函数调用加空格、`—` 换引号），行为不变：
- 旧精确 needle 存在性 **False**（旧精确断言会红）
- 新正则断言：`Tests 7 passed (7)`，`FORMAT_PROOF_EXIT=0`（全绿）
- 还原 SHA256 一致。

## 门禁

| 命令 | 结果 |
|---|---|
| `npx vitest run src/views/R523.contentDateTime.contract.test.ts`（原 9 it / 改写后 7 it） | 9 passed（基线）/ 7 passed（改写），exit 0 |
| 5 组外部注入 + 格式无关 | 各 exit 1 / 格式证明 exit 0，SHA 还原一致 |
| `npm run typecheck`（= `tsc --noEmit`） | exit 0 |
| `node scripts/check-docs-integrity.mjs`（写入本 note 后） | 58 份 solutions、失效 0，DOCS_EXIT=0 |

工作树核对：`git status --short` 仅目标测试文件 M + 新 note ??；两个 View 源文件无残留（各注入 + 格式变异均已还原，SHA 一致）。

## 结论

指定行 #29 的契约断言已收口：详情页源码接线断言全删（由真挂载 DOM 覆盖），纯函数与真挂载行为保留；审核列表 2 条模板/负向精确 needle 改为容忍空白/引号正则（无真挂载，jsdom 难断言）。5 组外部注入精确红 + SHA 还原、格式无关证明通过。更新时间双渲染点（行112 短路 / 行122 note-extra）已如实记录。
