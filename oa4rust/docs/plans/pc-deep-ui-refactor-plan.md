# OA4Rust PC 端 10 项缺陷深度重构方案（视觉 + 业务 IA）

> 状态：**待用户审核（硬停止点）**。本文档仅是方案，未经用户明确批准不得进入实施、部署或审计任务。
> 适用项目：`oa4rust/frontend/apps/desktop`（Vue 3 + UnoCSS + `@oa4rust/ui`）。
> 依据：t1 逐项现状勘察、t2 测试服投影字段核查，以及对 13 个目标视图与共享组件/令牌的源码复核。
> 硬约束（用户已定）：**数据照实、前端优化呈现、不造假数据**。后端投影增强、通知实体、测试数据脱敏/过滤均属产品/DB 决策或超出本次纯前端范围，方案中不擅自新增。

---

## 0. 结论先行：10 个问题的性质

| # | 用户问题 | 性质 | 本方案解决方式 | 不做什么 |
|---|---|---|---|---|
| 1 | 通知摘要来源错配 | 语义错配 | 前端改为「近期消息」结构化卡片，呈现真实 `content/sender/createTime` | 不伪造"通知"实体、不新增后端字段 |
| 2 | 消息里的 test | 真实测试数据 | 卡片化 +`数据来源`标注；裸文本不再单独成行 | 不脱敏/过滤 DB 数据（产品决策） |
| 3 | 我的待办乱 | 布局无序 | 统一 `.o2-list-row`：标题主 + 状态胶囊 + 次行元信息 | 不硬塞不存在的字段，保留真实分页 |
| 4 | 待我审批纯文字无胶囊 | 缺视觉语义 | `StatusTag` + 胶囊按钮；批量语义修正；标题清洗下沉 | 不改后端投影 |
| 5 | 已办排版乱 | 18 列平铺 | 四段式分组 + 状态胶囊 + 结果筛选禁用态重设计 | 不新增 `taskStatus` SELECT（超范围） |
| 6 | 去处理跳转不突出 | 层级不足 | 全站 `.o2-cta` 主按钮胶囊规范 | 不改路由 |
| 7 | 通讯录业务流程反人类 | IA 冲突 | 统一单主流程 + 去重入口 + 视图切换二选一 | 不改后端查询 |
| 8 | 账号管理 / 我的团队挤压、分页不一致 | 无表格、分页不一 | 两页统一 `DataTable` + 分页 + 搜索 + 文案对齐 | 不冒充"我的团队"归属数据 |
| 9 | 文档无样式 | 表格裸样式 | `.o2-table` 表头/悬停/状态 + 详情 kv 卡片 | 不改前端过滤逻辑 |
| 10 | 栏目 / 内容审核 / 文件列表无样式 | 表格/列表裸样式 | 共享 `.o2-table`/`.o2-list-row` + 胶囊化 | 保留审核/上传/目录交互 |

**共性根因**：① 后端投影字段有限且与前端候选字段语义错配（t1/t2）；② 各视图私写 scoped style，缺统一共享展示层；③ `@oa4rust/ui` 已有 `StatusTag`/`Pagination`/`PageHeader`/`EmptyState`/`NoticeBar`/`ConfirmDialog` 与 `tokens.css`，但复用不充分。

---

## 1. 总体设计原则

1. **数据照实优先**：任何视觉呈现不得暗示不存在的数据。缺字段显示 `—` 并说明来源；测试数据（如 `test`/`test-id`）如实呈现，不隐藏、不美化成业务数据。
2. **结构重做而非换皮**：先重排信息层级（主/次/操作/来源四层），再落令牌样式。每页给出新 DOM 骨架。
3. **共享展示层收敛**：把散落在 13 个 `<style scoped>` 里的表格、列表行、状态、按钮、空态收敛到 `@oa4rust/ui` 的少量共享类/组件，各页只保留布局微调。
4. **令牌化**：颜色/间距/圆角/阴影/动效一律消费 `tokens.css`（`--space-*`、`--radius-*`、`--hairline`、`--brand-*`、`--ease-out`、`--duration-*`），禁止硬编码色值与像素。
5. **语义化与无障碍**：状态用 `StatusTag` 而非裸文字/emoji；主操作用 `<button>`/`<router-link>` 胶囊；保留 `aria-*`、`role`、`focus-visible`；`prefers-reduced-motion` 下收敛动效。
6. **契约等价迁移**：不新增端点、不改后端投影；分页/筛选语义与真实端点契约保持一致（R47/R16/R46/R41/R25/R7/R21/R31/R15）。

---

## 2. 共享展示层规范（先建底座，再改页面）

> 落点：`oa4rust/frontend/packages/ui/src/`。新增样式进入 `theme/tokens.css` 或新建 `theme/table.css`/`theme/list.css`，由 `@oa4rust/ui` 入口统一导出。

### 2.1 统一列表行 `.o2-list-row`
用途：待办、审批、已办、栏目、账号/团队名册、消息列表等"一行一实体"场景。

```
┌──────────────────────────────────────────────────────────┐
│ [主] 标题/名称（链接或主文本）        [状态胶囊 StatusTag] │  ← 主行：flex，标题 flex:1 截断
│ [次] 来源 · 流程 · 创建时间 · 办理人（元信息，--font-size-sm）│  ← 次行：省略号分隔，缺值显示 —
│ [操] 办理 / 查看流转 / 查看详情（胶囊按钮，右对齐）        │  ← 操作行：仅真实可用动作
└──────────────────────────────────────────────────────────┘
```
- 结构：`display:grid; grid-template-columns: 1fr auto; gap: var(--space-2)`，主行跨列、次行跨列、操作右对齐。
- 标题：`font-weight: var(--font-weight-semibold)`，单行 `text-overflow: ellipsis`。
- 元信息：颜色降级（次要文字色），手动 `·` 分隔，空值统一 `—`。
- 交互：整行 `:hover` 轻微底纹；可点击标题保留 `router-link`；键盘可达。

### 2.2 统一表格 `.o2-table`
用途：文档、内容审核、文件、栏目（可选）、账号/团队（表格化后）。

- `thead th`：品牌色淡底纹 + `font-weight: semibold` +  sticky（滚动容器内）。
- `tbody tr`：`:hover` 底纹 + `:focus-within` 焦点环； zebra 可选用极淡对比。
- 单元格：`padding: var(--space-3) var(--space-4)`；`border-bottom: 1px solid var(--hairline)`。
- 状态列：一律 `StatusTag`（tone: neutral/warn/success/danger），收藏列用 `StatusTag` 或图标 + 文字，不再裸"已收藏/—"。
- 操作列：胶囊按钮 / 文本链接胶囊化。
- 标题列：主文本加粗；点击行进入详情保留 `cursor: pointer` 与 `data-testid`。

### 2.3 胶囊按钮 `.o2-btn` / 主操作 `.o2-cta`
- `.o2-btn`：`border-radius: var(--radius-full)`，`padding: var(--space-2) var(--space-4)`，中等字重，1px 边框，`transition: ... var(--duration-fast) var(--ease-out)`。
- `.o2-btn--primary`（即 `.o2-cta`）：品牌底 + 反色文字，字重 `semibold`；`:hover` 提亮/`:active`：下沉；`:focus-visible` 焦点环。
- `.o2-btn--ghost` / `--danger`：次要/危险语义。
- 用于：办理、处理选中项、搜索、刷新、审核通过/退回、查看流转、去处理跳转、返回通讯录等全部操作按钮。

### 2.4 状态胶囊 `StatusTag`
- 复用现有 `StatusTag.vue`（`status` + 可选 `labelMap`/`toneMap`）。
- 统一映射：`draft→neutral/草稿`、`pending|processing→warn`、`published|completed|done→success`、`canceled|rejected→danger`。
- 审批 `taskStatus`（如 `completed`）、账号/团队无状态则不放胶囊。
- **禁止**用 emoji（🕒）、裸文字（"状态：xxx"）表达状态。

### 2.5 跳转 `.o2-cta-link`（解决问题 6）
- "去处理 →"、"前往待我审批 →"、"返回内容中心 →"、消息/文档详情入口统一为胶囊主按钮或幽灵胶囊。
- 字重 `semibold`、箭头 `→` 作为独立 `<span aria-hidden="true">`，`hover` 位移 2px，`focus-visible` 焦点环。
- 层级：主操作 = 实心胶囊；次操作 = 幽灵胶囊；禁止与 hint 文字同权重。

### 2.6 空态 `EmptyState` / 提示 `NoticeBar` / 数据源说明
- 复用 `EmptyState.vue`（`tone="unavailable"` 用于"数据源暂不可用"），`NoticeBar.vue` 承载数据来源与限制说明。
- 统一空态文案：无数据 / 无匹配 / 数据源不可用 三类，均说明"数据来自哪里"。

### 2.7 分页 `Pagination`
- 统一 `page/pageSize/total` 三参数，`pageSize` 默认 **20**（除非端点本身每页 10，见 §6），全站一致。
- 服务端分页（待办 R47、账号/团队）与本地分页（文档、文件、名册）都使用同一组件；`total` 传真实总数或本地过滤后长度，二者不可混用同一页面。

---

## 3. 逐页重做方案

### 3.1 今日概览 `WorkbenchToday.vue`（问题 1、6）
**现状**：卡片跳转为普通 `.today-card-link` 文字；通知摘要 `noticeText` 只取 content，丢 sender/createTime。

**重做版面**：
```
┌ 今日概览（角色徽章）──────────────────────┐
│ 卡片网格（待办/未读/已发起/近期消息/待审） │
│  ┌ 卡片 ┐ ┌ 卡片 ┐ ┌ 卡片 ┐               │
│  │数值  │ │数值  │ │数值  │               │
│  │hint  │ │hint  │ │hint  │               │
│  │[去处理→] 胶囊主按钮                    │
│  └──────┘ └──────┘ └──────┘               │
├ 近期消息（原"通知摘要"，改名对齐真实来源） ┤
│  · 消息1：正文（content）                  │
│    发送人 sender · 时间 createTime         │
│  · 消息2 …（最多 3 条，空态用 EmptyState） │
└────────────────────────────────────────────┘
```
- **信息层级**：卡片数值为主，hint 为次，CTA 为操作；消息卡正文为主、发送人+时间为次。
- **数据照实**：标题由"通知摘要"改为"近期消息"；每条结构化呈现 `content` + `sender` + `createTime`，`noticeText` 降级为纯文本文案抽取（兜底仍用 `String(row.id)`，但不再单独成行美化）。
- **操作**：所有卡片 CTA 统一 `.o2-cta-link`。
- **复用**：`StatusTag`（角色徽章可用 tone 映射）、`EmptyState`、tokens。
- **契约**：不改 `listRecentMessages(5)`/`listMyTodos`/`unreadCount`/`countStarted`/`listForReview`。

### 3.2 消息中心 `MessageCenterView.vue`（问题 1、2）
**现状**：待阅概览 + 摘要 `<li>{{ noticeText }}</li>` + 消息列表裸 `<li>`，`test` 值裸文本。

**重做版面**：
- 顶部待阅概览：数字主 + "未读消息条数"次；摘要区改为"近期消息"结构化条目（正文 + 发送人 + 时间）。
- 消息列表：改用 `.o2-list-row` 卡片——主行正文，次行 `发送人 · 时间 · 来源标识`。
- **数据照实**：`test` 等种子数据如实显示；在区域标题旁加 `NoticeBar`：`消息来自即时消息只读端点，正文与发送人按真实字段展示`；不新增脱敏/过滤逻辑。
- **复用**：`EmptyState`（"暂无近期消息"）、`NoticeBar`、tokens。

### 3.3 我的待办 `WorkbenchTodo.vue`（问题 3）
**现状**：每行 `o2-card` flex-wrap 平铺 5 个 span + 标题；NoticeBar 标注缺字段；`detailPath` 仅审批类给详情。

**重做版面**：
```
ul.workbench-todo-list
  li.o2-list-row[data-testid=workbench-todo-row]
   主行: <router-link 或 plain>.todo-title   [StatusTag(taskStatus)]
   次行: 来源 processName · 创建 createTime · 截止 dueTime(— 若无)
   操作: [去处理/查看详情 胶囊] 或 无详情入口文字胶囊(disabled)
```
- **信息层级**：主=标题；次=来源/创建/截止；状态用 `StatusTag`（消费已投影 `taskStatus`）；操作独立。
- **字段纪律**：`applicationName/activityName/dueTime` 当前全 NULL（t2 ①），仅在真实有值时渲染，否则 `—`；保留 NoticeBar 说明，避免"占位列营造有数据"的错觉。
- **详情入口统一**：`detailPath` 规则保留但语义统一——审批类跳 `/approval/detail/:id`，其余显示"暂无详情入口"胶囊（禁用态），不再裸 `<em>`。
- **复用**：`PageHeader`/`NoticeBar`/`AsyncState`/`EmptyState`/`Pagination` + `StatusTag` + `.o2-list-row`。
- **契约**：R47 服务端分页 `getMyTodos(page, pageSize)` 保持不变；`total` 用真实总数。

### 3.4 待我审批 `ApprovalTodo.vue`（问题 4）
**现状**：checkbox + 标题链接 + 🕒时间 + "办理"按钮；无状态胶囊；`displayTitle` 正则去前缀；批量只开第一个。

**重做版面**：
```
todo-filter（搜索 + 刷新 胶囊）
batch-bar: [已选 N 项] [批量办理 胶囊]（语义修正见下）
ul.todo-list
  li.o2-list-row
   主行: [checkbox] <router-link>.todo-title  [StatusTag(taskStatus)]
   次行: 创建时间 · 流程 processName
   操作: [办理 胶囊主按钮]
```
- **状态胶囊**：`taskStatus` 用 `StatusTag`（来自共享 6 字段端点），删除 🕒 emoji。
- **批量语义修正**：若后端无批量办理端点，则去多选，仅保留逐行"办理"胶囊；若保留多选，按钮改"处理选中项（逐条打开）"并明确"逐条"语义，不再只开第一个而静默忽略其余。方案推荐**去多选**，消除误导。
- **标题清洗下沉**：把 `raw.replace(/^start:s*/i,'')` 抽为共享 formatter（如 `@oa4rust/ui` 的 `formatTaskTitle`）或由后端投影剥离；本次前端统一格式化函数，避免各页各写。
- **复用**：`StatusTag` + `Pagination`（若接入 R47 分页）、`.o2-list-row`、`.o2-cta`。

### 3.5 我已办理 `ApprovalDoneView.vue`（问题 5）
**现状**：9 个 span 平铺；`resultUnavailable=true` 结果筛选禁用；`taskStatus` 未进 SELECT（t2 ②）；查看流转加载 jobId。

**重做版面（四段式）**：
```
li.approval-done-row.o2-card
  ① 主行: 标题（主文本） [StatusTag(taskStatus 或 —)]
  ② 人员·组织: 办理人 creatorPerson · 应用 applicationName · 流程 processName
  ③ 时间: 记录时间 createTime · 完成时间 completedTime
  ④ 流程信息: 流水号 serial · job id（仅映射可用时）
  操作: [查看流转 胶囊]（无 jobId 时禁用态胶囊）
```
- **状态胶囊**：`taskStatus` 有值时 `StatusTag`；因 SELECT 缺失（t2 ②）当前多为空，显示 `—` 并在 NoticeBar 注明"办理结果暂不可用"，不假装可筛选。
- **结果筛选禁用态重设计**：禁用 `<select>` + "应用结果"按钮保留，但用 `NoticeBar tone="warn"` + 胶囊说明"数据源暂不提供办理结果"，视觉上明确"为何不可用"；不改 `resultUnavailable` 真值。
- **只读流转**：保留 `selectedFlow` 区块，改为卡片化 kv，`.o2-btn` 关闭。
- **复用**：`PageHeader`/`NoticeBar`/`AsyncState`/`EmptyState`/`StatusTag` + `.o2-list-row`/`.o2-kv`。

### 3.6 组织通讯录 `OrgDirectoryView.vue` + `PersonDetailView.vue`（问题 7）
**现状**：三栏（部门树 220px + 人员列表 + 详情）常驻；顶栏三个 `?view=` 切换只控显隐，三栏仍并存；人员有 `button.person-link` 与 `router-link.person-detail-link` 双入口；详情页三段 kv、仅 5 字段，空值不统一。

**IA 重设——单一主从流程**：
```
部门树（筛选器）→ 人员名册（结果列表）→ 人员详情（深链 /org/person/:id）
```
- **视图切换二选一**：废弃 `?view=directory|orgchart|detail` 三态并存。推荐：默认主屏 = 部门树 + 名册 + 详情三栏联动（选择即更新详情）；顶栏 `?view=` 退化为"聚焦模式"——仅改变哪栏为主（树侧重/名册侧重/详情侧重），**不再三态都渲染三栏**。若产品不接受聚焦模式，则直接移除三个视图切换链接，只保留单一三栏主从。
- **去重入口**：人员项合并为一个可点击入口——整行 `router-link` 到 `/org/person/:id`（同时选中用于详情面板）；删除 `button.person-link` 与 `router-link.person-detail-link` 的重复，避免两个入口语义重叠。
- **筛选**：`selectedUnitId` + `appliedKeyword` 叠加逻辑保留；清除筛选胶囊化。
- **详情字段**：`PersonDetailView` 与页内详情面板共用字段渲染——基本信息（姓名/账号/部门/手机/邮箱）+ 身份与角色（`identityList`/`roleList`/`unitList`），空值统一 `—`（与 t1 建议一致）；"返回通讯录"胶囊化。
- **复用**：`PageHeader`/`NoticeBar`/`EmptyState`/`AsyncState` + `.o2-list-row`/`.o2-kv` + `.o2-cta-link`。
- **契约**：`searchPeople({unitId,name})`/`getDepartmentTree`/`getPersonDetail` 不变（R25）。

### 3.7 账号管理 `AccountManagementView.vue` + 我的团队 `MyTeamView.vue`（问题 8）
**现状**：两页同调 `listUsers()`；账号管理 `ul` flex 平铺、无分页/搜索；我的团队有本地搜索 + `Pagination(pageSize=20)`，标题"组织人员名册"、NoticeBar 明示无归属数据源。

**重做版面（两页统一）**：
```
PageHeader（标题按真实数据源）
NoticeBar（来源与限制）
[搜索框 + 搜索胶囊 + 清除]
.o2-table
  thead: 姓名 | 手机 | 邮箱 | 部门(unitId) | [详情]
  tbody: 每行 5 列，空值 —
Pagination（page/pageSize/total，pageSize 统一 20）
```
- **表格化**：两页 `ul`→`.o2-table`，字段列固定，空值 `—`。
- **分页一致**：账号管理补 `Pagination`（本地分页，`pageSize=20`）；我的团队沿用 `pageSize=20`；两页共用同一 `pageSize` 来源（常量 `DEFAULT_PAGE_SIZE=20`）。
- **搜索**：账号管理补与我的团队一致的本地搜索（姓名/手机/邮箱）。
- **文案对齐**：账号管理标题"账号管理（组织人员名册只读聚合）"；我的团队保留"组织人员名册"并保留醒目 NoticeBar"无可用的团队归属数据源，绝不冒充按归属过滤"；两页都说明"来自 GET /users/list 只读名册"。
- **复用**：`PageHeader`/`NoticeBar`/`EmptyState`/`AsyncState`/`Pagination` + `.o2-table` + `.o2-cta-link`。
- **契约**：`listUsers()`/`GET /users/list` 不变（R41）；不新增归属字段。

### 3.8 文档 `ContentDocumentsView.vue`（问题 9）
**现状**：`doc-table` 仅 `th/td` padding + border-bottom；收藏列裸文字"已收藏/—"；详情 `dl.kv` 裸。

**重做版面**：
- 列表：`table.o2-table`，表头底纹 + 行悬停 + 标题列加粗 + 收藏列 `StatusTag`（收藏 tone=success"已收藏"/neutral"—"）。
- 主详情：`.o2-card` 内 `.o2-kv`（标题/栏目/内容），"打开完整详情"改为 `.o2-cta-link`。
- 搜索/栏目/收藏筛选保留（前端过滤语义不变）。
- **复用**：`PageHeader`/`NoticeBar`/`EmptyState`/`AsyncState`/`Pagination`/`StatusTag` + `.o2-table`/`.o2-kv`。
- **契约**：`listDocuments`/`getArticleDetail` 不变（R7/R21）。

### 3.9 栏目 `ContentChannelsView.vue`（问题 10）
**现状**：`ul.cc-row` flex-wrap 平铺 6 个 span；概览只有数字。

**重做版面**：
- 概览：数字 + 来源说明（`.o2-kv` 或 stat 卡）。
- 列表：由 `ul` 改为 `.o2-table`（列：名称/上级/排序/状态/描述/更新），状态列 `StatusTag`，空值 `—`；或保留 `.o2-list-row` 卡片式（二选一，推荐表格与文档/审核/文件一致）。
- 返回入口 `.o2-cta-link`。
- **复用**：`.o2-table`/`StatusTag`/`.o2-cta-link`/`EmptyState`/`AsyncState`。
- **契约**：`listColumns` 不变（R31）。

### 3.10 内容审核 `ContentReviewView.vue`（问题 10）
**现状**：`review-table` 有 thead 但仅 padding + border-bottom；已用 `StatusTag`/`ConfirmDialog`/状态筛选（交互较全，视觉弱）。

**重做版面**：
- 列表：升级为 `.o2-table`——表头底纹/行悬停/选中态强化；`StatusTag` 保留；"查看内容"链接胶囊化；行 `selected` 态用品牌淡底 + 左侧标记条。
- 审核动作面板：选中项 `.o2-kv` 卡片化；审核意见 textarea 保留；"通过（发布）"/"退回"按钮改 `.o2-btn--primary`/`--danger` 胶囊；`ConfirmDialog` 保留。
- 两条 NoticeBar（数据来源 + 意见仅本地留痕）保留，样式统一。
- **复用**：`.o2-table`/`StatusTag`/`ConfirmDialog`/`PageHeader`/`NoticeBar`/`EmptyState`/`AsyncState`。
- **契约**：`listForReview`/`review` 不变（R15）；不改变 `REVIEW_STATUSES` 筛选语义。

### 3.11 文件空间 `ContentFilesView.vue`（问题 10）
**现状**：`file-table` 仅 padding + border-bottom；目录树 `folder-link` 有 active 态；`upload-zone` 有虚线框。

**重做版面**：
- 目录树：`.o2-list-row` 或树节点胶囊，`active` 态品牌底纹。
- 文件列表：`table.o2-table`（文件名/大小/更新时间），表头底纹 + 行悬停，空值 `—`。
- 上传区：保留虚线框，补 `.o2-btn--primary` 胶囊触发按钮与状态文案（`uploadStatus`）。
- 搜索/分页保留（前端过滤 + 本地分页 `pageSize=10` 按现状，见 §6）。
- **复用**：`.o2-table`/`Pagination`/`EmptyState`/`AsyncState`/`NoticeBar`/`.o2-btn`。
- **契约**：`listFolders`/`listFiles` 不变（R8）。

---

## 4. 10 问题逐条覆盖对照（验收锚点）

| 问题 | 必达验收点（可在测试服逐屏核对） |
|---|---|
| 1 通知摘要 | 标题显示"近期消息"；每条含 content + sender + createTime；无独立"通知"字段捏造 |
| 2 消息 test | `test`/`test-id` 如实显示；列表为卡片行；有来源说明 NoticeBar；无脱敏/过滤代码 |
| 3 待办乱 | 每行主/次/操作三层；状态 `StatusTag`；缺字段 `—`；分页保留且 `total` 为真实值 |
| 4 审批胶囊 | `StatusTag` 呈现 `taskStatus`；无 🕒；办理为胶囊；批量语义明确或去多选；标题清洗统一 |
| 5 已办排版 | 四段式分组；状态胶囊/禁用态说明；无 9 span 平铺；结果筛选禁用态清晰 |
| 6 跳转突出 | 全站 CTA 胶囊化；字重/颜色/hover/focus 强化；箭头独立；无同级 hint 文字 |
| 7 通讯录 | 单一主从流程；无双入口；视图切换不并存三栏；详情空值 `—`；深链可用 |
| 8 账号/团队 | 两页均 `.o2-table` + 搜索 + `Pagination(pageSize=20)`；文案对齐真实数据源；无冒名"团队" |
| 9 文档 | `.o2-table` 表头/悬停/收藏 `StatusTag`；详情 kv 卡片化 |
| 10 栏目/审核/文件 | 表格/列表样式统一；状态胶囊；审核/文件夹/上传按钮胶囊化；交互逻辑不变 |

---

## 5. 共享组件复用清单

| 组件/样式 | 位置 | 复用页面 |
|---|---|---|
| `PageHeader` | `@oa4rust/ui` | 待办/已办/通讯录/账号/团队/文档/审核/文件 |
| `NoticeBar` | `@oa4rust/ui` | 几乎全部（数据来源与限制说明） |
| `AsyncState` | `@oa4rust/ui` | 待办/已办/通讯录/账号/团队/文档/审核/文件 |
| `EmptyState` | `@oa4rust/ui` | 全部空态 |
| `Pagination` | `@oa4rust/ui` | 待办/账号/团队/文档/文件 |
| `StatusTag` | `@oa4rust/ui` | 待办/审批/已办/文档/栏目/审核 |
| `ConfirmDialog` | `@oa4rust/ui` | 内容审核 |
| `.o2-list-row`（新） | `theme/list.css` | 待办/审批/已办/消息/通讯录/账号/团队/栏目 |
| `.o2-table`（新） | `theme/table.css` | 文档/栏目/审核/文件/账号/团队 |
| `.o2-btn`/`.o2-cta-link`（新） | `theme/button.css` | 全部操作与跳转 |
| `.o2-kv`（新） | `theme/list.css` | 详情面板/审核动作/只读流转 |
| `formatTaskTitle`（新 formatter） | `@oa4rust/ui` 或 `views/format.ts` | 审批待办标题清洗 |

---

## 6. 契约等价迁移策略

- **端点不变**：`listRecentMessages`/`listMyTodos(page,size)`/`approvalTaskService.listTodo/listDone`/`orgPersonService.*`/`listUsers()`/`contentCenterService.listDocuments/listColumns/listForReview/listFolders/listFiles`/`review` 全部保持签名与参数。
- **投影不改**：不新增后端字段；`applicationName/activityName/dueTime` 恒 NULL 的现状由前端 `—` + NoticeBar 诚实呈现，待后端补写路径后（t2 ①，另行产品决策）再消费。
- **分页语义**：
  - 服务端分页：待办 R47 `getMyTodos(page,pageSize)`，`total` 取真实总数；保持。
  - 本地分页：文档/文件/名册/账号，`pageSize` 现状文档/文件为 10、名册 20。方案**统一前端默认 `DEFAULT_PAGE_SIZE=20`**，但**仅在不改变端点语义前提下**；若产品要求保留 10/20 差异，两页仍用同一 `Pagination` 组件、仅常量不同——需在审核时确认（见 §9 决策点）。
- **测试服迁移**：t2 ④ 指出迁移 119 由 `shared/src/migrate.rs` 运行时 `read_dir` 加载；本次纯前端不新增迁移，部署测试服仅需重建前端产物，无需 DB 变更。

---

## 7. 空态与数据照实呈现策略（统一）

| 场景 | 呈现 |
|---|---|
| 端点返回空数组 | `EmptyState title="暂无…"`，description 注明数据来源 |
| 筛选无结果 | `EmptyState title="没有匹配的…"` + 清除筛选胶囊 |
| 数据源不可用（结果筛选/团队归属/出勤） | `EmptyState tone="unavailable"` + `NoticeBar tone="warn"` 说明"为何不可用" |
| 字段缺失/NULL | 统一 `—`，不显示 `undefined`/`null`/`test-id` 占位 |
| 真实测试数据（test） | 如实显示 + 来源说明；不脱敏、不隐藏 |
| 加载失败 | `AsyncState error` + 重试胶囊 |

---

## 8. 验收口径

### 8.1 功能等价（必须全过）
- 所有页面仍可加载、筛选、搜索、分页、打开详情/流转、审核通过/退回、上传；交互逻辑不变。
- 深链 `/org/person/:id` 与旧 `?person=` 仍可打开；`?view=` 兼容入口行为符合 §3.6 决策。
- 服务端分页 `total` 与本地过滤分页 `total` 语义未被混用。

### 8.2 视觉与 IA（逐屏核对 §4 对照表）
- 10 问题每条的"必达验收点"全部满足。
- 无硬编码色值/像素（令牌化）；无 🕒/裸状态文字/裸跳转文字。

### 8.3 无障碍与实现质量
- `aria-*`/`role`/`data-testid` 保留；`focus-visible` 焦点环；`prefers-reduced-motion` 收敛。
- `pnpm` 前端构建/lint/测试通过（具体命令在实施任务中按项目脚本确定）。
- `git status` 干净、无密钥/真实地址/个人信息入库。

### 8.4 数据真实性
- 测试服核对：通知区为"近期消息"；`test` 数据如实呈现；NULL 字段显示 `—`；无前端造假。

---

## 9. 待用户审核确认的决策点（硬停止）

1. **通讯录视图切换**（§3.6）：采用"聚焦模式"还是"直接移除三个视图切换、只保留单一三栏主从"？（推荐后者，最简且消除并存矛盾）
2. **审批批量**（§3.4）：确认"去多选、仅逐行办理"（推荐）还是保留多选并明确"逐条打开"语义？
3. **分页 pageSize**（§6）：全站统一 20，还是保留文档/文件 10、名册/账号 20 的差异？
4. **通知区命名**（§3.1/3.2）：确认"近期消息"命名是否符合产品语义（真实来源为即时消息表）。
5. **测试数据呈现**（§7）：确认 `test`/`test-id` 在测试服如实显示 + 来源说明即可（脱敏/过滤不在本次范围）。

> **未经用户对以上方案与决策点的明确批准，不得进入实施、部署测试服或独立审计任务。**

---

## 10. 涉及文件清单（实施阶段范围，本阶段不修改）

- 视图：`WorkbenchToday.vue`、`WorkbenchTodo.vue`、`ApprovalTodo.vue`、`ApprovalDoneView.vue`、`MessageCenterView.vue`、`OrgDirectoryView.vue`、`PersonDetailView.vue`、`AccountManagementView.vue`、`MyTeamView.vue`、`ContentDocumentsView.vue`、`ContentChannelsView.vue`、`ContentReviewView.vue`、`ContentFilesView.vue`（均在 `oa4rust/frontend/apps/desktop/src/views/`）
- 共享：`oa4rust/frontend/packages/ui/src/theme/`（tokens.css + 新增 table/list/button.css）、`oa4rust/frontend/packages/ui/src/components/`（复用现有，必要时增 `formatTaskTitle`）
- 不修改：任何 Rust 后端、迁移、端点契约。
