# OA4Rust 移动端 15 页深度重构视觉与业务 IA 方案（增补篇）

> 状态：**待用户审核（硬停止点）**。本文档仅是方案，未经用户明确批准不得进入实施、部署或审计任务。
> 适用项目：`oa4rust/mobile`（uni-app 3 + Vue 3.4 + wot-design-uni 1.14，H5 / App / 微信小程序三端）。
> 依据：t1（10 问题逐项现状）、t2（投影字段生效核查），以及对 `pages.json`、`App.vue` 与 15 个页面源码的逐页复核。
> 与桌面方案的关系：本文是 `pc-deep-ui-refactor-plan.md` 的**移动端增补**，同口径但**不强套 PC 布局**——移动端用 `view/text` + `rpx` + `uni.navigateTo/switchTab`，复用已有的 `o2-*` / `ai-*` 全局样式层与 `wd-*` 组件，不引入桌面组件库。
> 硬约束（用户已定）：**数据照实、前端优化呈现、不造假数据**。后端投影增强、通知实体、测试数据脱敏/过滤均属产品/DB 决策或超出本次纯前端范围，方案中不擅自新增。

---

## 0. 结论先行：桌面 10 问题在移动端的对应

| # | 桌面问题 | 移动端现状 | 本方案解决方式 | 不做什么 |
|---|---|---|---|---|
| 1 | 通知摘要来源错配 | `index` 公告来自 `annApi`（真·公告实体，含 title/content/createTime），非即时消息；但 `notice-preview` 仅露 title+时间，来源未标注 | 公告卡结构化：标题主 + 日期次 + 来源「公告」标注；正文弹窗照实 | 不把公告伪装成消息、不捏造发送人 |
| 2 | 消息 test | 移动端无独立消息中心；公告/浏览等只读列表均按真实字段渲染 | 全局「数据照实」策略：`test` 照显、缺字段 `—`、注明来源 | 不过滤/脱敏数据 |
| 3 | 我的待办乱 | `process` 列表行已有 o2-list-item，但无状态胶囊，task-id/meta 降级不足 | 统一 `.o2-list-row`：标题主 + 状态胶囊 + 次行元信息 | 不硬塞空字段、不改端点 |
| 4 | 审批纯文字无胶囊 | `process` 行内「通过/驳回」为 mini button，详情「✓ 通过/✕ 驳回」为文字；状态为裸文本 | 状态 `.o2-status-tag`，动作 `.o2-btn`/胶囊，危险/成功色分语义 | 不改 `completeTask/rejectTask` 契约 |
| 5 | 已办排版乱 | `process` 已办页签复用同一列表行，详情弹层 summary 平铺 meta | 详情弹层四段式：摘要 / 人员·组织 / 时间 / 流程信息 | 不新增后端字段 |
| 6 | 去处理跳转不突出 | `index` `focus-cta`「立即处理 →」、空态 `empty-guide-link` 为普通文字 | 全局 `.o2-cta-btn` / `.o2-cta-link` 胶囊主按钮 + hover/press 强化 | 不改跳转路由 |
| 7 | 通讯录业务流程反人类 | `contacts` 三模式（人员/单位/群组）+ 搜索 + 单位人员详情 + 人员详情，入口分散；`team` 独立页 | 统一单主流程：搜索/模式筛选 → 列表 → 详情，层级清晰、去重 | 不改 `orgApi` 查询 |
| 8 | 账号/团队挤压与分页不一致 | `mine` 档案 + `team` 名册（本地搜索，无分页）；`team` 数据源为真实部门归属 | 两页统一 `.o2-list-row`/搜索/加载更多口径；文案对齐真实数据源 | 不冒充归属、不虚构分页 |
| 9 | 文档无样式 | `doc` 双列表 `.item`（📎/📄 + title + meta），骨架/空态已成型但无表头/层次 | 统一 `.o2-list-row` + 分组标题 + 来源标注 | 不改上传/下载逻辑 |
| 10 | 栏目/审核/文件列表无样式 | `review` 卡片 + `detail-body` 为 `JSON.stringify` 裸 dump；`browse/collect/recycle/search` 卡片样式各自为政；`team/review` 内联样式未令牌化 | 共享 `.o2-kv` 替换 JSON dump、状态胶囊、按钮胶囊化、样式收敛到全局层 | 不改审核/恢复/清空交互 |

**共性根因**（移动端特有）：① `App.vue` 已提供成熟令牌与 `o2-*`/`ai-*` 全局层，但 `team.vue`/`review.vue` 仍内联硬编码样式、其余页面重复写 `error-banner`/`retry-btn`/`empty-guide`/`detail`；② 缺少「一行一实体」的 `.o2-list-row`、状态 tone、CTA 胶囊、kv 面板四个共享语义类；③ 详情弹层与空态在 6+ 页重复实现，视觉与文案不一致。

---

## 1. 总体设计原则

1. **数据照实优先**：正文/标题/时间按真实字段渲染；缺字段显示 `—`；测试数据（如 `test`/`test-id`）如实呈现；来源/限制用一行说明，不伪造。
2. **结构重做而非换皮**：先按「主信息 / 次信息 / 操作 / 来源」四层重排，再落样式。每页给出新 DOM 骨架（`view/text` 结构）。
3. **共享展示层收敛**：把散落在 15 个 `<style scoped>` 的列表行、状态、按钮、空态、错误条、详情面板收敛到 `App.vue` 全局样式 + 新建 `src/theme/mobile-components.css`，各页只保留布局微调。
4. **令牌化**：颜色/间距/圆角/阴影/动效/触控尺寸一律消费 `App.vue page{}` 中既有令牌（`--space-*`/`--radius-*`/`--hairline`/`--brand`/`--elev-*`/`--touch-target-min`），**不重定义色值**（契约测试钉死）。
5. **uni-app / wot-design-uni 约束**：
   - 模板用 `view/text/button/input/picker`，不用 `div/span/a/router-link`；跳转用 `uni.navigateTo`（非 tabBar）/ `uni.switchTab`（tabBar）/ `uni.reLaunch`（登录），沿用 `index.vue` 注释中的真机经验。
   - 尺寸用 `rpx` 或令牌；小程序忽略媒体查询，边距回退 `var(--space-4)`。
   - `wd-*` 组件经 easycom `^wd-(.*)` 自动引入；优先复用 `wd-badge`/`wd-action-sheet`/`wd-config-provider`，不引入新依赖。
   - scoped 样式特异性：全局类在 H5 被 `.x[data-v]` 覆盖，沿用 `uni-page-body .cls.cls` 写法（见 `App.vue` 注释）保证生效。
6. **契约等价迁移**：不新增端点、不改请求参数；分页沿用「加载更多」语义，不虚构 total；`data-testid`/`aria-*`/`role` 保留（H5 无障碍，小程序忽略但无害）。

---

## 2. 移动端共享展示层规范（先建底座，再改页面）

> 落点：`oa4rust/mobile/src/theme/mobile-components.css`，由 `App.vue` 全局 `<style>` 顶部 `@import`（uni-app 支持全局样式 @import）；若构建约束不允许，则直接追加进 `App.vue` 全局块。以下类名与桌面 `.o2-*` 同名同语义，便于两端对照。

### 2.1 一行一实体 `.o2-list-row`
用途：process 待办/已办/我发起的、contacts 人员/单位/群组、team 成员、doc 附件/文件、review 待审、collect 收藏、recycle 条目、browse/search 结果。

```
┌──────────────────────────────────────────┐
│ [主] 标题（加粗，单行截断）   [状态胶囊]  │  ← 主行
│ [次] 元信息 · 元信息（次要色，缺值 —）   │  ← 次行
│ [操] 主操作胶囊 / 次操作胶囊（右对齐）    │  ← 操作行（仅有真实动作时渲染）
└──────────────────────────────────────────┘
```
- 用 `flex-direction: column`，主行内嵌横向 `flex` + 标题 `flex:1` 截断；`min-height: var(--touch-target-min)`。
- 元信息以 `·` 分隔，空值统一 `—`，不渲染 `undefined`/`null`。
- 已有 `.o2-list-item` 提供 `content-visibility` 与按压态，`.o2-list-row` 在其之上只加结构（不改 its 合同）。

### 2.2 状态胶囊 `.o2-status-tag`
- 复用全局 `.o2-tag` 基础形（`--radius-full`），补 tone 修饰：`.o2-status-tag--neutral/warn/success/danger`。
- 映射：`pending|processing|待审→warn`、`completed|done|published|通过→success`、`rejected|退回→danger`、空/`—→neutral`。
- 禁止用 `✓/✕` emoji 或裸「状态：xxx」表达状态（动作按钮里的 ✓/✕ 属操作图标，可保留但需配胶囊）。

### 2.3 操作与跳转 `.o2-btn` / `.o2-cta-btn` / `.o2-cta-link`
- `.o2-btn` 已有（全局 `--radius-md`），本方案补 `.o2-btn--primary/--ghost/--danger`（`--radius-full` 胶囊）与 `min-height: var(--control-height-md)`。
- `.o2-cta-btn`：品牌渐变实心 + 反色文字 + `font-weight: semibold`，用于「立即处理」「新建」「保存」「提交」「发起流程」。
- `.o2-cta-link`：幽灵胶囊 + 箭头 `→` 独立 `text`，`:active` 位移，用于空态「去浏览/去搜索/去文档」与卡片「去处理」。层级高于 hint 文字。

### 2.4 键值面板 `.o2-kv`
- 用途：process 详情 summary、contacts 人员详情、calendar 事件详情、review 审核详情（替换 `JSON.stringify`）、mine 档案/系统概览。
- 结构：每行 `.o2-kv-row`（`text.k` + `text.v`），缺失值 `—`，长文本 `word-break: break-all`，`max-height` + 滚动。视觉用 `.o2-panel` 底 + 分隔线 `--hairline`。

### 2.5 重复块统一
| 共享类 | 取代的重复实现 | 说明 |
|---|---|---|
| `.o2-searchbar` | contacts/search/team/review 各自 `.search/.search-box/.searchbar` | input + 按钮，统一 `--radius-md` 与触控高度 |
| `.o2-tabs` | process/calendar/browse 各自 `.tabs/.tab`、contacts `.modes/.mode` | 选中态 `ai-brand-fill` + 加粗，未选中中性 |
| `.o2-empty-guide` | doc/collect/browse/recycle 各自 `.empty-guide` | emoji + 主文案 + 说明 + `.o2-cta-link` 动作组 |
| `.o2-error-banner` + `.o2-retry` | 几乎每页的 `tip-error/error-banner/retry-btn` | 错误文案 + 胶囊重试，错误条不遮已有数据 |
| `.o2-detail-sheet` | process/contacts/calendar/browse/recycle/review 的 `.detail/.mask/.sheet` | 底部弹层（H5/小程序一致），头部标题 + 关闭，body 滚动 |
| `.o2-form-field` | start/attendance/calendar/mine/login 的 `.field/.c-input/.leave-input/.pwd-input` | label + 控件 + 错误，统一间距 |
| `.o2-action-bar` | process 行内动作、recycle `.btn-row`、review `.action` | 底部/行内操作区，主次/危险按钮排布 |

### 2.6 空态、错误与数据照实统一
| 场景 | 呈现 |
|---|---|
| 空数组 | `.o2-empty-guide`：主文案 +「来自 {来源}」说明 + 刷新/去入口胶囊 |
| 筛选无结果 | 「没有匹配的…」+ 清除筛选胶囊 |
| 部分失败（已有数据） | `.o2-error-banner` 置顶 + 保留已有列表 + 重试胶囊 |
| 字段缺失/NULL | 统一 `—`，不显示 `undefined`/`null`/`test-id` 占位 |
| 真实测试数据 | 如实显示 + 来源说明（如公告标注「公告」） |
| 加载中 | `.ai-skeleton-list`（已有），不用裸「加载中…」（team/review 现为裸字） |

### 2.7 「加载更多」分页统一
- 移动端均为游标/页码累加，无通用 Pagination 组件；统一 `.o2-load-more`：`加载更多 / 加载中… / 已加载 N 条 / 暂无更多`，与桌面 `Pagination` 语义对齐但不套组件。
- 服务端分页（process `loadMore`）与本地全量（team/review/collect/recycle）**不混用 total**：前者用 `hasMore`，后者用本地长度。
- `pageSize` 由接口默认决定，不擅自改（见 §9 决策点）。

---

## 3. 逐页重做方案

### 3.1 App.vue（全局底座）
**现状**：令牌完整、`.o2-*`/`ai-*` 层成熟，但缺 §2 的四个语义类；`.o2-btn` 非胶囊。
**重做**：引入 `mobile-components.css`；补 `.o2-list-row/.o2-status-tag/.o2-cta-btn/.o2-cta-link/.o2-kv` 等；`.o2-btn` 补 tone 修饰（不改基础类）；保持色值令牌不动。无业务逻辑。

### 3.2 index 工作台（对应问题 1、6）
**现状**：hero + stat-strip + focus-bento（「立即处理 →」普通文字）+ 公告速览（title+时间）+ 公告列表（title+时间）+ 9 宫格 + 公告弹窗（content||'（无正文）'）。
**重做版面**：
```
hero（o2-page-head）→ stat-strip（待办/出勤）
focus-bento：主卡「立即处理 →」改为 .o2-cta-btn 胶囊
公告速览 / 公告列表：每行 .o2-list-row
  主：title（无标题→「无标题」照实）  次：createTime.slice(0,10) · 来源「公告」
公告弹窗：.o2-kv（标题/时间/正文），正文空显示「（无正文）」
9 宫格：保留，改 .o2-bento-item 统一入口样式
```
- **数据照实**：公告来源标注「公告」，不写「通知/消息」；不补 sender（annApi 无此字段）。
- **操作**：统计卡/主卡/goPage 入口保留；CTA 胶囊化。
- **契约**：`annApi`/`processApi.pendingList`/`attendanceApi.preCheck` 不变；`switchTab`/`navigateTo` 规则不变。

### 3.3 process 审批（对应问题 3、4、5）
**现状**：tabs + `.o2-list-item`（title/task-id/meta）+ 行内通过/驳回 mini button + 详情弹层（summary/附件/流转/日志）+ FAB + 加载更多。
**重做版面**：
```
tabs（.o2-tabs）
list → 每行 .o2-list-row
  主：titleOf(row) [.o2-status-tag status]
  次：taskIdOf · metaOf（缺值 —）
  操：待办态 [驳回 幽灵胶囊] [通过 主胶囊]（.o2-btn tone）
footer：.o2-load-more
detail sheet（.o2-detail-sheet）四段式：
  ① 摘要：标题 + 状态胶囊
  ② 人员·组织：应用名称/申请人（有值才显示，否则 —）
  ③ 时间：createTime/completedTime（—）
  ④ 流程信息：workId/附件数（.o2-kv）
  底部：通过/驳回胶囊（保留 opinion 输入）
FAB 保留，改 .o2-cta-btn 圆形
```
- **信息层级**：标题与状态为主；ID/元信息降级；动作仅在待办态出现。
- **数据照实**：`hasMeta=false` 时显示「暂无可展示的关键字段」，不伪造；已办态不渲染审批动作。
- **复用**：`.o2-list-row`/`.o2-status-tag`/`.o2-btn`/`.o2-kv`/`.o2-detail-sheet`/`.o2-load-more`。
- **契约**：`loadProcessPage`/`completeTask`/`rejectTask`/`openDetail` 数据获取不变。

### 3.4 process/start 发起流程（体验优化）
**现状**：流程选择卡 + 标题输入 + 动态表单（text/textarea/picker/checkbox/attachment）+ 上传 + 提交。
**重做**：流程项改 `.o2-list-row`（名称主 + 短 ID 次 + 选中态胶囊）；表单字段统一 `.o2-form-field`；提交按钮 `.o2-cta-btn`；错误提示 `.o2-error-banner` + `.o2-retry`。不动 `startWork/saveWorkData/getForm` 逻辑。

### 3.5 attendance 考勤（体验优化）
**现状**：preCheck + 打卡/外勤/假期申请 + 今日记录 + 月度统计 + 明细；序号 gate 防旧响应覆盖。
**重做**：打卡/外勤按钮 `.o2-btn`（主/次），禁用态配说明；假期申请字段 `.o2-form-field`；今日记录与明细改 `.o2-list-row`（类型/日期主 + 结果胶囊 + 来源·时间次）；裸「加载中」改骨架。保留序号 gate 与所有接口。

### 3.6 doc 文档（对应问题 9）
**现状**：双上传按钮 + 我的附件/我的文件双列表（icon + title + meta）+ 空态/错误/骨架。
**重做**：两组列表改 `.o2-list-row`（文件名主 + 大小/时间次 + 来源标注「附件存储/文档库」）；上传按钮 `.o2-cta-btn`；空态 `.o2-empty-guide`（保留拍照/上传/刷新 CTA）。保留 `downloadAndOpen/downloadAttachment/doUpload` 逻辑。

### 3.7 contacts 通讯录（对应问题 7）
**现状**：搜索 + 人员/单位/群组三模式 + 单位人员详情 + 人员详情（身份/角色）；入口分散、双层详情。
**重做版面（单主流程）**：
```
.o2-searchbar（关键词 + 搜索胶囊）
.o2-tabs：人员 / 单位 / 群组（保留三模式，但语义为「筛选维度」不是「三个页面」）
列表 → .o2-list-row
  人员：姓名主 + 部门/工号次；点按 → 人员详情
  单位：名称主 + ID 次 + 「›」；点按 → 单位人员列表（同页展开，非新页）
  群组：名称主 + ID 次
详情区（.o2-detail-sheet 或内联 .o2-kv）：
  人员：基本信息 + 身份（空 → —）+ 角色（空 → —）
  单位人员：同人员列表结构
```
- **去重**：只保留「列表 → 详情」一条主路径；单位人员列表与人员详情互斥显示，避免两个详情叠层。
- **数据照实**：空身份/角色显示 `—`，不隐藏区块。
- **复用**：`.o2-searchbar`/`.o2-tabs`/`.o2-list-row`/`.o2-kv`/`.o2-error-banner`。
- **契约**：`personSearch/unitList/groupList/personIdentities/personRoles/personByUnitDirect` 不变。
- **决策点**：三模式是否合并为「搜索优先 + 组织下钻」单流程（§9）。

### 3.8 calendar 日历（体验优化）
**现状**：范围 tabs + 新建日历/事件内联表单 + 事件卡 + 详情卡 + 删除；时间输入为自由文本。
**重做**：tabs `.o2-tabs`；新建/创建按钮 `.o2-cta-btn`/胶囊；事件卡 `.o2-list-row`（时间 + 标题主 + 地点/内容次）；表单 `.o2-form-field`；详情 `.o2-kv`；删除危险胶囊 + 确认（已有 showModal 保留）。不改 `calendarApi` 与 `validateEventTimeRange`。

### 3.9 collect 收藏（体验优化）
**现状**：概览条 + 列表（title + url）+ 删除 + 空态 + 复制链接。
**重做**：列表 `.o2-list-row`（标题主 + URL 次，长 URL 截断）；删除改危险胶囊；概览条 `.o2-panel`；空态 `.o2-empty-guide`（去浏览/刷新胶囊）。`openUrl` 复制行为不变。

### 3.10 browse 浏览（体验优化）
**现状**：tabs + 只读卡片列表（title+desc）+ 详情（`detailText()` 平铺）+ 空态。
**重做**：卡片 `.o2-list-row`；详情 `.o2-kv`；空态 `.o2-empty-guide`（刷新/去搜索胶囊）。`fetchList` 按 tab 切换数据源不变。

### 3.11 search 搜索（体验优化）
**现状**：搜索条 + 结果卡（title + `_from` tag + desc）+ 全局结果展开详情。
**重做**：搜索条 `.o2-searchbar`；结果卡 `.o2-list-row`，来源 tag 用 `.o2-status-tag--neutral`；展开详情 `.o2-kv`（替换裸 key/value 平铺）。`searchApi.global` 不变。

### 3.12 recycle 回收站（体验优化）
**现状**：列表卡（title + meta + 恢复/彻底删除）+ 详情卡 + 空态 + 清空。
**重做**：卡 `.o2-list-row`，动作 `.o2-btn--primary`（恢复）/`.o2-btn--danger`（彻底删除）胶囊；详情 `.o2-kv`；空态 `.o2-empty-guide`；清空危险胶囊 + 二次确认。保留 `recycleDeleteSucceeded` 与「刷新失败回退排除已删行」逻辑。

### 3.13 team 我的团队（对应问题 8）
**现状**：`mine` 入口 + 本地搜索 + 成员列表（name + unique/mobile），内联硬编码样式，裸「加载中」，无分页。
**重做**：标题 `.o2-page-head`；搜索 `.o2-searchbar`；成员 `.o2-list-row`（姓名主 + 工号/手机次，缺值 `—`）；空态/错误 `.o2-empty-guide`/`.o2-error-banner` + 胶囊重试/去通讯录；内联样式改消费 `App.vue` 令牌（`--radius-*`/`--space-*`）。文案明确「当前账号所属部门/群组成员」，不冒名管理。保留 `personByUnitDirect/Nested` 数据源。

### 3.14 review 内容审核（对应问题 10）
**现状**：搜索 + 待审卡（title + ID）+ 详情（**`JSON.stringify(selected, null, 2)` 裸 dump**）+ 退回意见 + 通过/退回；内联硬编码样式。
**重做版面**：
```
.o2-page-head「内容审核」
.o2-searchbar（文档标题 / ID）
列表 → .o2-list-row：标题主 + ID 次 + 状态胶囊（若有）
详情区 .o2-detail-sheet：
  .o2-kv：标题 / ID / 作者 / 栏目 / 状态 / 更新时间（按真实字段，缺值 —）
  意见输入 .o2-form-field（退回必填校验保留）
  操作：[退回 .o2-btn--danger] [通过 .o2-btn--primary] 胶囊
```
- **关键修复**：去掉 `JSON.stringify` 裸 dump，改结构化 kv；字段以接口真实返回为准，不臆造。
- **数据照实**：无状态字段则不渲染胶囊，不写死「待审」。
- **复用**：`.o2-list-row`/`.o2-status-tag`/`.o2-kv`/`.o2-form-field`/`.o2-btn`。
- **契约**：`contentCenter.listForReview/approve/reject` 不变。

### 3.15 mine 我的（对应问题 8）
**现状**：档案卡（avatar/name/unique + 邮箱/手机/部门 kv）+ 快捷入口（收藏/团队/审核）+ 推送注册 + 修改密码 + 主题切换 + 退出 + 系统概览。
**重做**：档案 `.o2-kv`（缺值 `—`，已符合）；快捷入口 `.o2-list-row` + `.o2-cta-link`（箭头统一）；推送/密码表单 `.o2-form-field` + 胶囊按钮；主题切换保留；系统概览 `.o2-kv`。文案「系统概览（只读）」保留。`authApi/pushApi` 逻辑不变。

### 3.16 login 登录（体验优化）
**现状**：品牌区 + 账号/密码 + 验证码（选填）+ 错误 + 提交；`onShowGuard` 防小程序 reLaunch 循环。
**重做**：表单 `.o2-form-field`；验证码区 `.o2-panel`；提交 `.o2-cta-btn`；错误 `.o2-error-banner`。保留 `captchaOpen` 与 `navigateHome` 逻辑。

---

## 4. 10 问题逐条覆盖对照（验收锚点）

| 问题 | 移动端必达验收点 |
|---|---|
| 1 通知摘要 | index 公告标注来源「公告」；标题/时间/正文照实；不写「通知/消息」 |
| 2 消息 test | 全局 `test` 照显、缺值 `—`；无过滤/脱敏代码 |
| 3 待办乱 | process 列表行主/次/操作三层 + 状态胶囊；ID 降级；加载更多保留 |
| 4 审批胶囊 | 状态 `.o2-status-tag`；通过/驳回胶囊 + tone；无裸状态文字 |
| 5 已办排版 | 详情弹层四段式；空字段 `—`；已办态不渲染审批动作 |
| 6 跳转突出 | `立即处理`/空态入口 `.o2-cta-btn`/`.o2-cta-link`；字重/按压强化 |
| 7 通讯录 | 单一「筛选→列表→详情」流程；无双详情叠层；空身份/角色 `—` |
| 8 团队/我的 | team/mine 统一 `.o2-list-row`/搜索/空态；文案对齐真实部门归属；无冒名管理 |
| 9 文档 | doc 双列表 `.o2-list-row` + 来源标注；上传/下载逻辑不变 |
| 10 栏目/审核/文件 | review 去 JSON dump 改 `.o2-kv`；状态胶囊/按钮胶囊；team/review 样式令牌化 |

---

## 5. 共享样式/组件复用清单

| 类/组件 | 落点 | 复用页面 |
|---|---|---|
| `.o2-list-row`（新） | `mobile-components.css` | process/contacts/team/doc/collect/browse/search/recycle/review/mine |
| `.o2-status-tag`（新） | 同上（基于 `.o2-tag`） | process/review/search |
| `.o2-cta-btn`/`.o2-cta-link`（新） | 同上 | index/start/attendance/doc/collect/browse/recycle/team/mine/login |
| `.o2-kv`（新） | 同上 | process/contacts/calendar/search/recycle/review/mine |
| `.o2-searchbar`/`.o2-tabs`/`.o2-empty-guide`/`.o2-error-banner`/`.o2-retry`/`.o2-detail-sheet`/`.o2-form-field`/`.o2-action-bar`/`.o2-load-more`（新） | 同上 | 全部 15 页 |
| `wd-badge`/`wd-action-sheet`/`wd-config-provider` | wot-design-uni（已有） | index/process |
| `.o2-*`/`ai-*` 既有层 | `App.vue` | 全部（不重定义色值） |

---

## 6. 契约等价迁移策略

- **端点不变**：`annApi`/`processApi.pendingList/completeTask/rejectTask/startWork/saveWorkData/getForm`/`attendanceApi.*`/`fileApi.*`/`orgApi.*`/`calendarApi.*`/`collectApi.*`/`cmsApi/portalApi/queryviewApi`/`searchApi.global`/`recycleApi.*`/`contentCenter.*`/`authApi/pushApi` 全部保持签名与参数。
- **投影不改**：t2 中 `applicationName/activityName/dueTime` 恒 NULL 的现状，移动端同样以 `—` + 说明呈现，待后端补写路径后再消费（产品决策）。
- **导航等价**：`switchTab`（tabBar 5 页：index/process/contacts/doc/mine）与 `navigateTo`（其余）规则不变，避免真机跳转失败。
- **状态语义**：状态 tone 映射与桌面 `StatusTag` 一致（warn/success/danger/neutral），但不引入桌面组件。
- **无需 DB/后端变更**：本次纯前端样式与 IA 重排，部署只需重建移动端产物（H5/小程序/App 三端构建脚本见 `package.json`）。

---

## 7. 空态与数据照实呈现策略（统一）

- 加载中 → `.ai-skeleton-list`（替换 team/review 的裸「加载中…」）。
- 空数组 → `.o2-empty-guide`（含来源说明 + 刷新/入口胶囊）。
- 筛选无结果 → 「没有匹配的…」+ 清除筛选。
- 部分失败 → `.o2-error-banner` 置顶 + 保留数据 + 重试胶囊；序号 gate 防旧响应覆盖（index/collect/calendar/recycle 已有，保留）。
- 字段缺失/NULL → `—`，不显示 `undefined`/`null`/`test-id`。
- 真实测试数据 → 如实显示 + 来源标注；不脱敏、不隐藏。

---

## 8. 验收口径

### 8.1 功能等价（必须全过）
- 15 页仍可加载、搜索、切页签、加载更多、打开/关闭详情、审批通过/驳回、打卡/外勤/假期申请、上传/下载、收藏/删除、恢复/清空、审核通过/退回、登录/验证码/改密/主题切换。
- `switchTab`/`navigateTo`/`reLaunch` 跳转在三端（H5/App/微信小程序）行为不变。
- 序号 gate、`recycleDeleteSucceeded`、登录后 `oa_process_active_tab` 回跳等关键逻辑不被破坏。

### 8.2 视觉与 IA（逐屏核对 §4）
- 10 问题每条的移动端必达验收点全部满足；review 详情无 `JSON.stringify` 裸 dump。
- 无硬编码色值（令牌化）；无裸状态文字/裸跳转文字；team/review 内联样式已收敛。

### 8.3 实现质量与无障碍
- `aria-*`/`role`/`data-testid` 保留；`:focus-visible` 焦点环；`prefers-reduced-motion` 收敛（App.vue 已有）。
- 三端构建/lint/typecheck/test 通过（实施任务按 `package.json` 脚本确定）。
- `git status` 干净、无密钥/真实域名/IP/个人信息入库。

### 8.4 数据真实性
- 测试服核对：公告标注来源、`test` 数据照显、NULL 字段 `—`、无前端造假。

---

## 9. 待用户审核确认的决策点（硬停止）

1. **通讯录三模式**（§3.7）：保留「人员/单位/群组」作为筛选维度（推荐，最小改动），还是合并为「搜索优先 + 组织下钻」单流程？
2. **review 详情**（§3.14）：确认去掉 `JSON.stringify` 裸 dump、改结构化 `.o2-kv`（推荐）？字段以接口真实返回为准，缺失显示 `—`。
3. **共享样式落点**（§2）：`@import mobile-components.css`（推荐，App.vue 更清爽）还是直接追加到 `App.vue` 全局块？
4. **加载更多 pageSize**（§2.7）：沿用各接口默认（推荐，不改契约），还是显式统一常量？
5. **暗色主题**（§3.15）：目前仅 `mine` 页 `data-theme`，是否推广到全站页面（本次仅方案，实施另议）？

> **未经用户对桌面方案 + 本移动端增补方案与决策点的明确批准，不得进入实施、部署测试服或独立审计任务。**

---

## 10. 涉及文件清单（实施阶段范围，本阶段不修改）

- 全局：`oa4rust/mobile/src/App.vue`、新增 `oa4rust/mobile/src/theme/mobile-components.css`
- 页面（均相对 `oa4rust/mobile/src/pages/`）：
  `index/index.vue`、`process/process.vue`、`process/start.vue`、`attendance/attendance.vue`、`doc/doc.vue`、`contacts/contacts.vue`、`calendar/calendar.vue`、`collect/collect.vue`、`browse/browse.vue`、`search/search.vue`、`recycle/recycle.vue`、`team/team.vue`、`review/review.vue`、`mine/mine.vue`、`login/login.vue`
- 不修改：任何 Rust 后端、迁移、端点契约、`pages.json` 路由与 tabBar 结构、`package.json` 依赖。
