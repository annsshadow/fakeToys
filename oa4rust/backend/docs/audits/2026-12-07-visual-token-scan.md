# 2026-12-07 全量视觉令牌扫描证据报告（验收第 6 条）

- 审计人：pc-auditor（PC 视觉与逐页审计）
- 性质：只读审计，未修改任何业务代码；本报告为唯一新增文件。
- 基线：git HEAD = bdb9e964f318a4282b76139d23ebba25f610e3b7（本轮改动均未提交）。

## 1. 扫描范围与可复现命令

| 范围 | 目录 | 文件数 | 清单命令 |
|---|---|---|---|
| PC 页 | oa4rust/frontend/apps/desktop/src/views | 96 个 .vue | ops_glob(path, pattern:["**/*.vue"], outputMode:"paths")，scanComplete=true |
| 移动页 | oa4rust/mobile/src/pages | 21 个 .vue/.nvue（任务标称 19，实扫 21，全量覆盖） | ops_glob(path, pattern:["**/*.vue","**/*.nvue"])，scanComplete=true |
| 本轮改动 | git diff HEAD --name-only 中的 .vue | 17 个 | git diff HEAD --unified=0 -- "<full-path>"，逐文件解析新增行 |

硬编码色匹配式：`#[0-9a-fA-F]{3,8}\b|rgba?\(`
OPS 等价调用：`ops_grep({ path, pattern, glob:["**/*.vue"], outputMode:"count" })`；逐行证据用 `outputMode:"content"`。
新增行判定：对 `git diff HEAD --unified=0` 仅取以 `+` 开头且非 `+++` 的行，再套用色/内联样式正则。
内联样式匹配式：`/(^[\s<])[:]?style\s*=\s*["'][^"']*(padding|border-radius|background|color|margin|font-size|width|height)/i`（模板 style 属性 / 动态 :style 绑定）；CSS 块内类选择器的 `padding:`/`border-radius:` 声明不计入内联。

## 2. 逐项结论与命中数

| # | 检查项 | 命中数 | 结论 |
|---|---|---|---|
| 1 | PC 96 页硬编码色（存量） | 57 文件 / 548 处 | 全部为历史遗留，登记豁免（见 §5） |
| 2 | 移动 21 页硬编码色（存量） | 5 文件 / 10 处 | 全部为历史遗留，登记豁免（见 §5） |
| 3 | 本轮 17 个改动 .vue 新增行硬编码色 | **0** | 达成，无新增 #hex / rgb(a) |
| 4 | 本轮 17 个改动 .vue 新增模板内联样式（含 padding/radius/背景/色值） | **0** | 达成，无新增内联 padding/radius |
| 5 | 本轮 17 个改动 .vue 新增 CSS 块内 padding/radius 声明 | 38 处 | 均为 `<style scoped>` 类选择器常规声明（多为 var() 令牌 / rpx 单位），非内联样式，不在禁止范围 |
| 6 | 核心五页硬编码色 | **0** | 达成，复核确认 |
| 7 | 核心五页四态（加载/空/错误/正常） | 30 处状态标记 | 达成，见 §4 |
| 8 | 危险操作二次确认 | 1 处（内容审核） | 达成，见 §4 |

兜底复核：`git diff HEAD --unified=0 -- 'oa4rust/frontend/apps/desktop/src/views/*.vue' 'oa4rust/mobile/src/pages/*.vue' | grep -E '^\+[^+].*(#[0-9a-fA-F]{3,8}\b|rgba?\()' | wc -l` = **0**（exitCode=0）。

## 3. 本轮改动文件逐文件新增行证据

逐文件 `git diff HEAD --unified=0`（17 文件，truncated=false）解析结果：新增硬编码色 0、新增模板内联样式 0。

| 改动文件 | hasDiff | 新增色 | 新增内联 | 新增 CSS 块 padding/radius |
|---|---|---|---|---|
| views/ApprovalTaskDetail.vue | 是 | 0 | 0 | 0 |
| views/ContentDetailView.vue | 是 | 0 | 0 | 0 |
| views/ContentFilesView.vue | 是 | 0 | 0 | 0 |
| views/ContentReviewView.vue | 是 | 0 | 0 | 2 |
| views/FileManager.vue | 是 | 0 | 0 | 2 |
| views/LogViewerApp.vue | 是 | 0 | 0 | 1 |
| views/MyTeamView.vue | 是 | 0 | 0 | 7 |
| views/OrgDirectoryView.vue | 是 | 0 | 0 | 2 |
| views/PersonDetailView.vue | 是 | 0 | 0 | 6 |
| views/SystemOperationsView.vue | 是 | 0 | 0 | 0 |
| views/WorkbenchTodo.vue | 是 | 0 | 0 | 2 |
| pages/bbs/bbs.vue | 是 | 0 | 0 | 0 |
| pages/login/login.vue | 是 | 0 | 0 | 2 |
| pages/mine/mine.vue | 是 | 0 | 0 | 0 |
| pages/recycle/recycle.vue | 是 | 0 | 0 | 0 |
| pages/review/review.vue | 是 | 0 | 0 | 8 |
| pages/team/team.vue | 是 | 0 | 0 | 6 |

补充：`views/FileManager.vue` 当前全量硬编码色命中 **0**（此前 t30 已将 .modern-btn.primary/.btn-primary/.empty-cta 的 #000/#fff 改为 var(--surface)）。

## 4. 核心五页复核（硬编码色 0 + 四态 + 二次确认）

核心五页 `ops_grep(COLOR, outputMode:"content")` 命中 **0**（WorkbenchTodo / MyTeamView / OrgDirectoryView / ContentReviewView / ContentFilesView）。

四态证据（节选，path 相对 views/）：
- WorkbenchTodo.vue:24 加载中；:25 错误 role=alert；:29 空态 role=alert；:8 数据源能力说明（正常态降级提示）。
- MyTeamView.vue:20 加载中；:21 错误 role=alert；:25 空态 role=status；:46 异常摘要不可用提示。
- OrgDirectoryView.vue:14 错误 role=alert；:23 加载中；:24 部门树加载失败 role=alert；:25 空态；:44 加载中；:45 名册加载失败 role=alert；:46 空态；:61 详情加载中；:62 详情加载失败 role=alert。
- ContentReviewView.vue:144 错误 role=alert；:162 加载中；:163 空态 role=alert；:191 未选中提示 role=alert；:202 审核错误 role=alert。
- ContentFilesView.vue:92 错误 role=alert；:100 目录加载中；:101 目录空态；:118 文件加载中；:119 文件空态。

危险操作二次确认（内容审核）：
- ContentReviewView.vue:98-101 审核意见必填拦截（`reviewError.value = '请填写审核意见后再提交（审核意见必填）'`）；
- ContentReviewView.vue:104-106 `window.confirm` 二次确认（含文档标题、审核意见、不可在本页撤销提示）；
- ContentReviewView.vue:119 成功文案追加「审核意见…（本地留痕）」；:194-195 审核意见 textarea 绑定 `reviewComment`。

## 5. 历史遗留豁免清单（非本轮新增，不要求清理）

PC 侧存量硬编码色 57 文件 / 548 处（按 count 降序，path 相对 views/；完整清单可由 §1 count 命令复现）：
ProcessDesigner.vue(259)、QueryStatementDesigner.vue(108)、FormDesigner.vue(32)、ConfigDesignerApp.vue(15)、QueryManagerDeep.vue(11)、DesignCenterApp.vue(9)、FormApp.vue(8)、DocumentApp.vue(6)、CalendarApp.vue(5)、OrgDirectoryApp.vue(5)、ProgramCenterApp.vue(5)、RecycleApp.vue(5)、BamApp.vue(4)、ListLoadError.vue(4)、RoleManager.vue(4)、ApprovalTaskDetail.vue(3)、FindDesignerApp.vue(3)、IMChat.vue(3)、OrgViewer.vue(3)、ServerApp.vue(3)、AccountManagementView.vue(2)、AdminProgramsView.vue(2)、ApprovalDoneView.vue(2)、ApprovalTodo.vue(2)、HotpicApp.vue(2)、JPushApp.vue(2)、MessageCenterView.vue(2)、PdfViewerApp.vue(2)、Personal.vue(2)、PortalDesigner.vue(2)、ProcessWork.vue(2)、QueryDesigner.vue(2)、QueryViewDesignerApp.vue(2)、StudioHubView.vue(2)、SystemOperationsView.vue(2)、WorkbenchToday.vue(2)，以及各 1 处文件（AppInfoApp/ApprovalCcView/AttendanceApp/CommonApp/ContentChannelsView/ContentDocumentsView/Dashboard/FileInfoApp/MeetingApp/NoteApp/OrgChartView/PortalDictDesignerApp/PortalPageDesignerApp/PortalScriptDesignerApp/PortalWidgetDesignerApp/QueryExplorerApp/QueryManager/QueryTableDesignerApp/QueryViewApp/ServiceInvokeDesignerApp/ViewApp）。

移动侧存量硬编码色 5 文件 / 10 处（含精确行号，path 相对 pages/）：
- chat/chat.vue:295 box-shadow rgba(45,140,240,0.35)
- index/index.vue:380 background rgba(255,255,255,0.2)；:566 background rgba(0,0,0,0.55)
- login/login.vue:80-83 SVG rect fill="#ffffff"（4 处）
- meeting/meeting.vue:403 background rgba(0,0,0,0.45)
- process/process.vue:499 box-shadow rgba(45,140,240,0.4)；:511 background rgba(0,0,0,0.45)

豁免理由：以上均为本轮改动前既存代码，git diff HEAD 显示其所在行未被本轮触碰；按任务约定「历史遗留登记豁免，不要求清理」。

## 6. 验收第 6 条判定

**判定：达成（针对本轮改动与核心五页）；存量历史硬编码色按 §5 豁免，不构成本轮未达成。**

依据：
1. 本轮 17 个改动 .vue 新增行硬编码色 0、新增模板内联 padding/radius/背景/色值 0（§3 逐文件 diff + §2 兜底 wc -l = 0）——满足「无新增硬编码色/内联 padding/radius」。
2. 核心五页硬编码色 0（§4）——复核确认。
3. 核心五页四态齐备 30 处（§4），危险操作二次确认落地（ContentReviewView.vue:104-106）且意见必填（:98-101）——满足「四态、二次确认」。
4. 缺口已补齐：本报告即为验收第 6 条此前缺失的独立、可复现证据（§1 命令 + §2 命中数 + §5 豁免清单）。
5. 保留项：全库令牌统一尚未完成（PC 548 / 移动 10 存量），已登记豁免，建议列入后续独立迭代，不并入本轮验收口径。
