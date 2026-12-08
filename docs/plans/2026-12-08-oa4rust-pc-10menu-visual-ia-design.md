<!--
Copyright (C) 2026 annsshadow
SPDX-License-Identifier: AGPL-3.0-or-later
-->

# OA4Rust PC 端 10 菜单视觉与 IA 设计方案（待用户审核）

- 状态：**待审核**。本文件是设计方案，审核通过后才能进入实施；本轮产出不含任何代码改动。
- 依据：t2《PC 端 10 菜单现状盘点》、t3《10 菜单业务实际流程梳理》，并以代码事实为准核对：
  - 路由唯一权威 `oa4rust/frontend/apps/desktop/src/main.ts`（`createWebHistory('/oa4rust/')`，`/admin/*` 受 `isAdmin` 守卫）。
  - 导航唯一数据源 `oa4rust/frontend/packages/ui/src/components/pcPrimaryNav.ts`（六域、一功能一 canonical 路径，详情 drill-down 不进菜单）。
  - 全局样式唯一来源 `oa4rust/frontend/apps/desktop/src/styles/o2-design.css`（101 行，含完整语义令牌与 dark 覆盖）。
  - 流程契约 `oa4rust/frontend/apps/desktop/src/pcIa.uxFlow.contract.test.ts`（TF-NAV-1~4 / TF-ROUTE-1 / URL-ALIAS-1 / URL-FALLBACK-1）。
- 本轮定位（队长硬约束）：**纯前端视觉 / IA / 流程梳理**——统一 o2 令牌、抽取共享组件、去硬编码与内联 style、收敛双视觉体系、诚实降级；与上一轮核心 OA 裁剪风格一致。禁止以美化掩饰功能缺口，不新增后端能力，不假装实现需要后端的页面。

---

## 1. 设计原则（约束优先级从高到低）

1. **诚实优先于美观**：数据源没有的字段一律显示 `—` 并附常驻说明条；不可用的筛选保持显式禁用态；假成功提示必须改为「服务端未确认」；没有归属数据的页面不得自称团队。
2. **一功能一 canonical 路径**：10 菜单路径不变，详情 `/org/person/:id`、`/approval/detail/:id`、`/content/detail/:id` 仍不进菜单；不新增兼容别名（契约 URL-ALIAS-1 要求别名数为 0）。
3. **令牌单一来源**：所有颜色、间距、圆角、阴影、动效只取 `o2-design.css` 已定义令牌；`@theme` 与 `:root` 两层已是权威，不再引入第二套变量。
4. **共享组件收敛**：搜索表单、空态、加载/错误态、数据表格、分页、确认对话框全库各一份；视图只写业务差异，不再逐页重造。
5. **禁用态优于造假占位**：宁可让控件灰掉并解释原因，也不做假数据、假流转、假成功。

---

## 2. 设计语言与令牌规范

### 2.1 唯一令牌源与页面骨架

唯一来源：`oa4rust/frontend/apps/desktop/src/styles/o2-design.css`。

现有可用令牌（直接复用，不新增同名令牌）：

| 类别 | 令牌 |
| --- | --- |
| 画布/表面 | `--canvas`, `--surface`, `--surface-2`, `--bg-subtle`, `--bg-elevated` |
| 文字 | `--ink`, `--ink-secondary`, `--ink-muted`, `--text-primary`, `--text-secondary`, `--text-muted` |
| 品牌/语义 | `--brand`, `--brand-strong`, `--brand-soft`, `--success`, `--danger`, `--border-subtle`, `--border-active`, `--hairline`, `--overlay` |
| 间距 | `--space-1`…`--space-10`（4/8/12/16/24/32/48/64px）, `--spacing-page`（32px）, `--space-section-gap` |
| 圆角/阴影 | `--radius-sm`(6), `--radius-md`(10), `--radius-lg`(16), `--radius-xl`(24), `--radius-card`(16), `--shadow-elev-1..3` |
| 动效 | `--duration-fast`(140ms), `--duration-normal`(220ms), `--ease-out` |

统一页面骨架（所有 10 页一致）：

```text
.o2-page  (padding: var(--spacing-page); display: grid; gap: var(--space-section-gap))
 ├─ PageHeader        标题 / 说明 / 常驻说明条(NoticeBar) / 右上角操作区
 ├─ SearchForm        查询表单（唯一入口，含"前端筛选"标注位）
 ├─ AsyncState        加载骨架 / 错误+重试 / 空态（共享，不逐页手写 .state）
 ├─ DataTable 或 主从 workbench   列表主体
 └─ Pagination        分页（共享）
```

栅格规范：
- 列表页：单列 `minmax(0, 1fr)`，表格容器 `overflow-x: auto`。
- 主从页（通讯录、文档）：`grid-template-columns: minmax(220px, 280px) minmax(0, 1fr)`；视口 < 1100px 折叠为单列，侧栏变为可展开区块。
- 概览卡：`repeat(auto-fit, minmax(200px, 1fr))`，不使用固定 3/4 列写死。

### 2.2 双视觉体系收敛映射表（重点整改项 S1/S2/S4）

现状存在两套体系：`o2-design.css` 的 `--canvas/--ink/--brand/--surface` 语义体系，与 `packages/ui/theme/*` 的 `--color-primary/--bg-glass`+玻璃拟态/霓虹体系（`--brand` 与 `--color-primary` 同为 #4f46e5，属同值异名）。收敛规则：**PC 端一律以 o2 令牌为准，旧类只做一次性映射后删除，不保留双写**。

| 现状写法（需清除） | 目标写法 | 说明 |
| --- | --- | --- |
| `.glass-card`, `.ai-panel`, `.modern-page`, `.ai-page-b5` | `.o2-card`：`background: var(--surface); border: 1px solid var(--hairline); border-radius: var(--radius-card); box-shadow: var(--shadow-elev-1)` | 玻璃拟态/霓虹全去掉，改实心卡片 |
| `.ai-page`（全库无定义，空 class） | `.o2-page` | 删除无效 class，避免假挂载 |
| `var(--color-primary)` | `var(--brand)`（hover `--brand-strong`，浅底 `--brand-soft`） | 同值异名统一 |
| `var(--color-success)` / `var(--color-danger)` | `var(--success)` / `var(--danger)` | 语义色统一 |
| `var(--color-canvas)` / `var(--color-bg-glass)` / `backdrop-filter` | `var(--canvas)` / `var(--surface)`，移除毛玻璃 | 对比度与性能更稳 |
| `var(--line, #ddd)`、`#fff`、`#f5f5f5`、`#333` 等兜底/硬编码 | `var(--hairline)`、`var(--surface)`、`var(--surface-2)`、`--ink` | 无兜底硬编码，dark 主题自动跟随 |
| `style="color:var(--color-primary)"` 等内联样式 | `.u-brand` / `.u-success` / `.u-danger` 工具类 | 消灭内联 style |
| `window.confirm` / `prompt` / `confirmMsg` | `ConfirmDialog` / `FormDialog`（共享） | 消除原生对话框，统一焦点语义 |
| 手写 `.state` / `.modern-empty` / `.sk` / 分页 | `AsyncState` / `EmptyState` / `Pagination` | 共享组件替换 |

Dark 主题：因全部走令牌，`html.dark` / `:root.dark` / `[data-theme="dark"]` 覆盖自动生效；禁止视图内写死颜色破坏 dark。

---

## 3. 共享组件规范（新建于 `packages/ui/src/components`，共 6 个）

> 现状该目录只有 `AppShell.vue` / `LoginScreen.vue` / `OrganizationSelector.vue` 及契约测试，无以下组件；抽取后各视图只保留业务差异。

| 组件 | Props / Emits | 关键行为 |
| --- | --- | --- |
| `PageHeader.vue` | `title: string`, `description?: string`, `eyebrow?: string`；slot `#actions`, `#notice` | 标题 h1 唯一；`notice` 槽放 `NoticeBar`（常驻说明条，`--brand-soft` 底，`role="note"`），不得以 toast 代替 |
| `NoticeBar.vue` | `tone: 'info' \| 'warning' \| 'unavailable'`, `text: string` | 诚实降级专用：缺字段、禁用筛选、只读、路线 A 说明均用它；`role="note"`，不可关闭 |
| `SearchForm.vue` | `fields: SearchField[]`（text/select/toggle）, `loading?: boolean`；emit `submit(values)`, `reset` | 统一 label、栅格间距 `--space-3`、禁用态 `--ink-muted + aria-disabled + title 说明`；`#extra` 放"前端筛选"标注 |
| `EmptyState.vue` | `title`, `description?`, `tone: 'empty' \| 'unavailable' \| 'error'`, `actionLabel?`；emit `action` | 区分"暂无数据"与"数据源暂不可用"（后者用 unavailable，图标+灰调），不空壳 |
| `DataTable.vue` | `columns: Column[]`（key/label/width/align/tone）, `rows`, `rowKey`, `loading`, `emptyText`；slot `#cell-{key}`, `#empty` | 缺失字段统一 `—` 并加 `title="数据源暂不提供"`；禁用操作渲染 disabled tag 而非伪链接；响应式 `overflow-x:auto` |
| `ConfirmDialog.vue` / `FormDialog.vue` | `open`, `title`, `message`, `confirmText`, `danger?`, `busy?`；emit `confirm`, `cancel` / `submit(values)` | 复用现有 `focusTrap.ts`；危险写操作 `danger` 红色二次确认；`prompt` 输入改带校验表单 |

配套 `Pagination.vue`（`page/pageSize/total` → `update:page/update:pageSize`）、`AsyncState.vue`（骨架+错误重试）与 `StatusTag.vue`（draft/pending/published/canceled → tone 映射）一并抽取，避免 10 页重复。

---

## 4. 10 菜单逐页改造前后对照

> 说明：每页均执行 §2.2 全局映射（去玻璃类、去内联 style、去原生对话框、令牌化），下表只列各页特有改造与诚实降级口径。路由与菜单标签不变。

### 4.1 我的待办 `/workbench/todo` · `WorkbenchTodo.vue`（P1）
- **改造前**：`todo-hero ai-panel glass-card` + 手写 `workbench-todo-filter` + `ul/state/pagination`，应用名/活动名/截止时间均以 `—` 占位；仅审批类有详情链接，其余标"暂无详情入口"；筛选仅前端标题匹配；`ai-page` 空 class。
- **改造后**：PageHeader + NoticeBar「数据源暂不提供应用名称/活动名称/截止时间，相关列以 — 显示；当前仅审批类待办提供详情入口」+ SearchForm（关键字 + 排序，`#extra` 标注"前端标题筛选"）+ DataTable（标题/来源/截止/状态/创建时间，缺值统一 `—` + title）+ 操作列（详情链接或禁用 tag「暂无详情入口」）+ Pagination。
- **双待办入口处理**：保留 `/workbench/todo`（跨类型聚合）与 `/approval/todo`（待我审批）两个 canonical 路径不合并；在 PageHeader 说明中互链"待我审批请前往『审批与任务』"，避免用户误认为重复入口。
- **验收**：无 `ai-page/glass-card`；缺字段 `—` + 常驻说明条；非审批行无 `router-link`（只有禁用 tag）；搜索/空态/分页走共享组件；1450/1024/768 三档无横向滚动。

### 4.2 已办 `/approval/done` · `ApprovalDoneView.vue`（P0）
- **改造前**：结果筛选 `disabled` 但样式与普通控件无差别；说明文案内嵌在筛选表单；`查看流转` 打开只读区但 id 不同域无法映射；行内 `glass-card`。
- **改造后**：SearchForm 中结果筛选保持 `disabled` 并显式 `aria-disabled + title + --ink-muted + cursor:not-allowed`；NoticeBar 常驻「数据源暂不提供办理结果，结果筛选暂不可用」。列表改 DataTable；「查看流转」用只读抽屉，抽屉内明示「已办记录 id 与流转 job id 属不同域，暂无法映射」，无记录时 `EmptyState tone="unavailable"`，**不绘制假流转图**。
- **验收**：禁用态可访问性属性齐全；流转区空态文案与 t3 一致且无伪造流程图；无玻璃类。

### 4.3 我发起的 `/approval/started` · `StartedWorkView.vue`（P0）
- **改造前**：`works-table` 当前节点 `—`；催办按钮仅本地 `role=status` 提示（假成功）。
- **改造后**：当前节点列 `—` + NoticeBar「数据源暂不提供当前节点名称」；催办点击先 `ConfirmDialog` 二次确认，提交后状态文案统一改为 **「服务端未确认」**（带 `role="status"`），**全页禁止出现"催办成功/已催办"字样**；失败时保留错误态与重试入口。
- **验收**：grep 无 `催办成功`；确认框为共享组件；缺节点 `—` + 说明条；写失败不显示成功。

### 4.4 通讯录 `/org/directory` · `OrgDirectoryView.vue`（P2，最完整页）
- **改造前**：部门树→名册→详情主从完整，深链 `/org/person/:id`，兼容 `?view=`；但卡片样式与全局令牌不统一，表格/分页自写。
- **改造后**：保留主从交互与深链；侧栏部门树 `.o2-card`，名册用 DataTable + SearchForm + Pagination，详情面板令牌化；窄屏主从折叠为单列；前端过滤在 `#extra` 标注「当前为前端筛选，未上服务端」。
- **验收**：深链与 `?view=` 兼容入口保持可用；部门树键盘可达；无玻璃类与自写分页。

### 4.5 我的团队 `/org/team` · `MyTeamView.vue`（P0）
- **改造前**：标题「组织人员名册」+ 长段自述「全量名册视图…绝不冒充」；出勤异常摘要空壳；实为 `GET /users/list`。
- **改造后**：菜单标签保留「我的团队」，PageHeader 加 `eyebrow="团队归属数据源待接入"`；NoticeBar（warning）常驻「本页当前仅能读取全量组织人员名册（GET /users/list），尚无可用的『我的团队』归属数据源；以下为全量名册视图，非按主管归属过滤的团队列表，绝不冒充」。成员列表用 DataTable（缺字段 `—`），搜索标注前端；出勤异常改 `EmptyState tone="unavailable"`「数据源暂不可用」。
- **验收**：页面无「我的团队成员/我的团队共 N 人」等误标；NoticeBar 常驻不可关闭；出勤不是空壳；归属字段到位前不得改成真团队视图。

### 4.6 账号管理 `/org/accounts` · `AccountManagementView.vue`（只读诚实）
- **改造前**：已明示只读、无写端点、不提供增删改，返回通讯录卡；但与通讯录/团队三页同源展示名册。
- **改造后**：NoticeBar 常驻「无专用账号写端点，本页仅只读聚合组织人员账号，不提供增删改」；列表用共享 DataTable；「返回通讯录」改为 PageHeader `#actions` 统一按钮而非独立卡；与通讯录保持同一列表视觉语言。
- **验收**：无任何增删改按钮；说明条存在；返回链接可用；路由保留不删除。

### 4.7 文档 `/content/documents` · `ContentDocumentsView.vue`
- **改造前**：列表+搜索/栏目/收藏+同页详情较完整；`var(--line, #ddd)` 硬编码兜底；masters-detail 固定栅格。
- **改造后**：SearchForm（关键字/栏目/收藏 toggle）+ DataTable + 同页详情 `.o2-card`；`#ddd` → `var(--hairline)`；固定栅格 → §2.1 响应式主从；前端过滤标注。
- **验收**：无硬编码色值；窄屏主从堆叠；搜索/栏目/收藏组合行为不变。

### 4.8 内容审核 `/content/review` · `ContentReviewView.vue`（唯一真实写闭环）
- **改造前**：`PUT /document/publish/{id}` 与 `/{id}/cancel` 真实可用；审核意见必填但仅"本地留痕"；`window.confirm`。
- **改造后**：原生 confirm 全改 `ConfirmDialog danger + busy`（通过/退回二次确认）；NoticeBar「审核意见当前仅本地记录，后端未承载意见字段与审计留痕，不视为已持久化」；状态 `draft/pending/published/canceled` 用 `StatusTag` tone 映射；写失败显式错误态与回滚提示，**写闭环能力不因样式改造而削弱**。
- **验收**：无 `window.confirm`；意见说明条存在；发布/退回仍为真实写且成功/失败反馈准确。

### 4.9 文件 `/content/files` · `ContentFilesView.vue`
- **改造前**：目录树+文件列表+上传相对完整；搜索前端过滤。
- **改造后**：目录树 `.o2-card`+ DataTable + UploadZone（虚线边框用 `--border-subtle`，去硬编码）；SearchForm 标注前端筛选；空态/加载/错误走共享组件。
- **验收**：树与列表窄屏可用；无玻璃类与硬编码色；上传入口行为不变。

### 4.10 通知设置 `/admin/notifications` · `JPushApp.vue`（P0 错配，本轮走路线 A）
- **改造前（最严重偏离）**：实为 JPush 推送运维台，17 个裸按钮平铺（建/存/删推送、绑/解绑/注册设备、发消息、测试发送、微信模板测试等）；`prompt/confirmMsg` 原生对话框；stat-card 内联 `style="color:var(--color-primary)"`；混用 `ai-page-b5/ai-panel/glass-card/modern-page`。
- **改造后（路线 A 基线）**：**保留全部 JPush 真实写能力，只做视觉统一**——17 按钮按「设备管理 / 推送模板 / 消息与测试 / 推送配置」分 Tab 组，写操作统一 `ConfirmDialog danger`、输入统一 `FormDialog`（带校验）；stat-card 内联样式改工具类；去全部玻璃类与空 class；菜单副标题注明运维用途（见 §6）。`/admin/*` 的 `isAdmin` 守卫保持不变。
- **路线 B（后续需求，本轮不实现）**：重建真正的「用户通知偏好设置页」（按用户订阅渠道/开关读写）需后端提供用户级通知偏好 API，当前不存在；依赖后端排期后再立独立任务与路由，**本轮不预设路由、不假装实现**。
- **验收**：无 `prompt/confirm` 原生调用与内联 style；菜单副标题存在；17 项写操作仍真实可用（不因美化失效）；admin 守卫契约通过；页面显著标注「JPush 推送运维（管理员）」。

---

## 5. 全局样式治理清单（跨 10 页一次性执行）

1. 删除所有 `.ai-page` / `.glass-card` / `.ai-panel` / `.modern-page` / `.ai-page-b5` 挂载，替换为 `.o2-page` / `.o2-card`（§2.2 映射表）。
2. 清除全部内联 `style=` 颜色声明，改工具类；清除 `#ddd/#fff/#333/#f5f5f5` 等硬编码与 `var(--line, #ddd)` 兜底。
3. 以 `packages/ui/src/components/focusTrap.ts` 为对话框焦点基础，替换 `window.confirm` / `prompt` / `confirmMsg`。
4. 抽出 6 个共享组件后，各视图 `<style scoped>` 只保留布局与业务特化，不再重复定义搜索/空态/表格/分页。
5. 不改动路由表、导航数据源、菜单标签与任何后端接口；契约测试 TF-NAV-1~4 / TF-ROUTE-1 / URL-ALIAS-1 / URL-FALLBACK-1 必须保持通过。

---

## 6. P0/P1 四项归属结论（明确责任边界）

| 缺口 | 归属结论 | 本轮前端动作 | 外部依赖 |
| --- | --- | --- | --- |
| 已办办理结果缺失（P0） | **后端待排期** | 保留结果筛选禁用态+常驻说明条，缺值 `—`，流转只读不伪造 | 后端补 `taskStatus` 字段与「已办 id → job id」映射 |
| 催办假写（P0） | **前端已修（提示语义）+ 后端待排期（真实端点）** | ConfirmDialog 二次确认；提示改「服务端未确认」；失败不显示成功 | 后端提供真实催办写端点 |
| 我的团队归属缺失（P0） | **后端待排期** | 诚实降级为全量名册视图，NoticeBar 常驻，不冒充团队 | 后端新增团队/主管归属端点（`u2_router.rs` 现无 team/leader 路由） |
| 通知设置错配（P0） | **路线 A 本轮落地 + 路线 B 后续** | 路线 A：JPush 运维台视觉统一 + 菜单副标题「JPush 推送运维（管理员）」；保留写能力 | 路线 B 需后端用户级通知偏好 API，另立任务 |

另：我的待办字段缺失（P1）归属 **后端待排期**（`PP_C_WORK` 表已存 `xapplicationName/xactivityName/xactivityArrivedTime`，属 SELECT 投影未带出）；本轮前端只做 `—` + 说明条与列收敛。账号管理只读能力缺失归属 **本轮保持诚实表述**，不新增写端点。

---

## 7. 验收口径（审核通过后按此逐条验收）

**视觉与令牌**
- 10 页 grep 无 `ai-page|glass-card|ai-panel|modern-page|ai-page-b5|var(--color-primary)|var(--line,` 残留。
- 无内联 `style="color:` 等硬编码；颜色/间距/圆角/阴影/动效全部引用 `o2-design.css` 令牌。
- dark 主题切换下 10 页文字与背景对比度可读（正文 ≥ 4.5:1）。

**组件与布局**
- 6 个共享组件被 10 页实际引用；各视图不再自定义搜索/空态/表格/分页。
- 1440 / 1024 / 768 三档视口无横向滚动，主从页窄屏折叠为单列。

**诚实降级（不得掩饰）**
- 缺字段统一 `—` + `title="数据源暂不提供"` + 常驻说明条；禁用筛选有 `aria-disabled` 与原因说明。
- 全库无「催办成功/已催办」字样，催办结果为「服务端未确认」。
- 我的团队无真团队误标；账号管理无增删改按钮；审核意见标注为本地记录；通知页标注运维用途与路线 A。

**流程与契约**
- `pcIa.uxFlow.contract.test.ts` 全部用例通过；路由与菜单路径一一对应；深链 `/org/person/:id` 与 `?view=` 兼容入口保持。
- 内容审核 `PUT /document/publish/{id}` 与 cancel 写闭环仍真实可用；JPush 17 项写操作仍真实可用。
- `/admin/*` 守卫不变，普通用户不可见通知运维台。

**可访问性**
- 所有表单控件有 label；对话框焦点陷阱生效；状态提示有 `role="status"`；错误有 `role="alert"`。

---

## 8. 用户审核清单（请逐项确认后再实施）

- [ ] 确认 §2.2 令牌映射：全量移除玻璃拟态/霓虹与 `packages/ui/theme/*` 双体系，PC 端只用 `o2-design.css`。
- [ ] 确认 §3 六个共享组件的范围与 API（PageHeader/NoticeBar/SearchForm/EmptyState/DataTable/ConfirmDialog+FormDialog）。
- [ ] 确认 10 页 `改造前→改造后` 对照与逐页验收口径（§4）。
- [ ] 确认「双待办入口」处理：保留两个 canonical 路径 + 说明互链，不合并路由（§4.1）。
- [ ] 确认诚实降级口径：缺字段 `—`+说明条、禁用态、催办「服务端未确认」、我的团队不冒充、账号管理只读（§4.2/4.3/4.5/4.6）。
- [ ] 确认通知设置走 **路线 A**（JPush 运维台视觉统一 + 菜单副标题），路线 B 列为后续需求、本轮不实现（§4.10/§6）。
- [ ] 确认 P0/P1 四项归属结论：后端待排期 / 前端已修 / 路线 B 后续的责任划分（§6）。
- [ ] 确认 §7 验收口径与三档视口要求。
- [ ] 确认实施顺序：令牌与组件基础 → P0/P1 诚实降级 → 10 页迁移 → 通知路线 A → 契约/a11y/回归 → 测试服部署。

> 审核通过后，由队长按上述顺序派发实施任务；本方案不含代码改动，不作为任何实现已完成的凭据。
