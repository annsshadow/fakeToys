# OA4rust PC 端全端视觉与 IA 设计方案 v2（全端推广 + 后端缺口协同）

> **文档状态**：待用户审核。审核通过后才放行 t11（前端实施）与 t12（后端实施）。本轮为只读盘点与设计，未修改任何代码。
> **版本关系**：v2 取代 v1（[`docs/plans/2026-12-08-001-oa4rust-pc-10menu-visual-ia-design.md`](docs/plans/2026-12-08-001-oa4rust-pc-10menu-visual-ia-design.md)）。v1 的 10 菜单逐页细节作为子集保留，本文扩展「全端推广」与「后端缺口一同实施」两块范围。

---

## 0. 本轮范围变更（用户四项决定）

| # | 决定 | v1 做法 | v2 做法 | 对方案的影响 |
|---|------|---------|---------|--------------|
| 1 | 推广范围 | 仅 10 个核心菜单 | **整个 PC 端**（26 个视图 + admin 共享组件） | 新增全端盘点、迁移清单、分批计划与风险/工作量评估（§2、§5） |
| 2 | 通知设置 | 路线 A（JPush 运维台视觉统一） | **维持路线 A**：保留 JPush 运维台，菜单副标题注明运维用途；路线 B 用户偏好页列为后续需求，**本轮不实现**，不新增通知偏好 API | §6.11、§7.3 |
| 3 | 双待办入口 | 保留 | **保留不合并**：`/workbench/todo` 与 `/approval/todo` 分属不同域，互链说明职责差异 | §1、§6.1、§6.2 |
| 4 | 后端缺口 | 仅标注「后端待排期」 | **一同实施**：阶段二补投影字段，阶段三补新能力；前后端协同顺序与字段契约写入方案 | §5、§7、§9 |

---

## 1. 设计原则（继承 v1，补充两条）

1. **诚实优先**：数据缺失显示「—」并附说明条，禁用态清晰可见，绝不以视觉包装掩盖功能缺口。
2. **一功能一 canonical 路径**：详情 drill-down 不进一级菜单；**双待办为例外**，两入口保留但互相说明职责（工作台待办＝跨类型任务聚合；待我审批＝审批域专用）。
3. **令牌单一来源**：PC 端只认 `apps/desktop/src/styles/o2-design.css`，其余主题文件不得在 PC 端视图直接引用。
4. **共享组件收敛**：查询表单、空态、加载态、表格、分页、确认/输入对话框统一为共享组件，禁止逐页重写。
5. **禁用态优于造假占位**：筛选无数据源时禁用并显示原因，而非给出可点却无效的下拉。
6. **【v2 新增】前后端协同不抢跑**：后端字段/端点未落地前，前端维持诚实降级与明确提示；后端落地后再切换为真实数据，验收分两段。
7. **【v2 新增】全端分批、重灾区单独排期**：2000 行级视图与原生对话框密集视图单独批次，避免一次性大爆炸式改动造成回归。

---

## 2. 全端现状盘点（只读证据）

### 2.1 视图清单（`apps/desktop/src/views`，26 个 .vue）

| 分组 | 视图 | 与 10 菜单关系 |
|------|------|----------------|
| 工作台 | `WorkbenchTodo.vue`、`WorkbenchToday.vue` | 前者＝菜单1；后者＝首页聚合 |
| 审批与任务 | `ApprovalTodo.vue`、`ApprovalDoneView.vue`、`StartedWorkView.vue`、`ApprovalCcView.vue`、`ApprovalTaskDetail.vue` | 菜单2/3；其余为专项/drill-down |
| 组织与人员 | `OrgDirectoryView.vue`、`MyTeamView.vue`、`AccountManagementView.vue`、`PersonDetailView.vue` | 菜单4/5/6；详情为深链 |
| 内容中心 | `ContentDocumentsView.vue`、`ContentReviewView.vue`、`ContentFilesView.vue`、`ContentChannelsView.vue`、`ContentDetailView.vue` | 菜单7/8/9；其余为配置/详情 |
| 系统管理 | `JPushApp.vue`、`Settings.vue`、`Personal.vue`、`AttendanceApp.vue`、`ScriptWorkbench.vue` | 菜单10＝JPush；其余为运维工具 |
| 日志与审计 | `LogViewerApp.vue`、`RecycleApp.vue`、`SearchApp.vue` | 非 10 菜单，纳入全端 |
| 公共/错误 | `MessageCenterView.vue`、`ListLoadError.vue` | 公共页 |

另有 `packages/ui/src/components/admin/{AdminFormSection,AdminPageHeader,AdminTable,AdminToolbar,EndpointFold,ModernUI}.vue` 带同类残留，纳入整端治理。

### 2.2 双体系残留统计（路径前缀 `oa4rust/frontend/apps/desktop/src`）

| 残留模式 | 文件数 | 出现次数 | 主要分布 |
|----------|--------|----------|----------|
| `glass-card` | 28 | 124 | AttendanceApp 16、JPushApp 7、Account/ApprovalCc/ContentChannels/MyTeam/PersonDetail 各 6、ScriptWorkbench 5 |
| `ai-page` | 27 | 67 | CalendarApp 22、AttendanceApp 7、LogViewerApp 7、SearchApp 3 |
| `--color-primary` | 15 | 71 | CalendarApp 19、AttendanceApp 8、Settings 8、JPushApp 6、Personal 5、AdminTable 4、EndpointFold 4 |
| `ai-panel` | 22 | 26 | RecycleApp 3、CalendarApp 2、JPushApp 2 |
| `ai-page-b5` | 7 | 17 | LogViewerApp 7、admin 四个组件各 2、ModernUI 1、JPushApp 1 |
| 原生对话框 | 5 | 171+ | AttendanceApp 92、Personal 48、JPushApp 17、CalendarApp 13、ContentReviewView 1；另有 ScriptWorkbench 用 `confirmMsg` |
| 内联 `style=`/`:style=` | 5 | 11 | CalendarApp 4、JPushApp 4、AdminTable 1、AttendanceApp 1、RecycleApp 1 |
| 硬编码 `#hex` | 16 | 36 | CalendarApp 5、RecycleApp 5、ListLoadError 4、SqlEditor 3、ApprovalTaskDetail 3、ApprovalDoneView 2、ApprovalTodo 2、JPushApp 2 |
| `var(--line, #ddd)` 兜底 | 1 | 1 | ContentDocumentsView |

### 2.3 重灾区（单独批次）

- **`AttendanceApp.vue`**（2012 行）：`modern-page`/`ai-page` 混用、16 处 `glass-card`、92 处原生对话框（多为 `prompt()` 输入式写操作，如 :507、:689-697、:705-725、:843-1000）。
- **`CalendarApp.vue`**（822 行）：`cal-header`/`view-header`/`glass-card`/`ai-panel`、22 处 `ai-page`、19 处 `--color-primary`、13 处原生对话框、4 处内联 style。
- **`JPushApp.vue`**（362 行）：17 个裸按钮/flat tabs、`prompt()`/`confirm()` 混用、`--color-primary` 与 `ai-page-b5` 并存。
- **`Personal.vue`**（48 处对话框）、**`ScriptWorkbench.vue`**（`confirmMsg` 38+ 次）、**`LogViewerApp.vue`**（`ai-page` 7 + `ai-page-b5` 7）。

### 2.4 样式源与构建边界

- 唯一 PC 端令牌源：`apps/desktop/src/styles/o2-design.css`（101 行，`@theme` + `:root` + `@layer base`）。
- 双体系另一套：`packages/ui/src/theme/{tokens,ai-tokens,dark,modern}.css`（玻璃拟态/霓虹，`--color-*`）。**共享包可能被其他端引用，改造需评估影响面，本轮只做 PC 端视图解绑，不删除共享包主题文件。**
- `dist/web/assets` 为构建产物，实施后需重建并在测试服验证，不作为源文件改动对象。
- 导航权威：`packages/ui/src/components/pcPrimaryNav.ts`（六域、19 一级菜单项、22 条 IA 路由，详情 drill-down 不进菜单）；路由权威：`apps/desktop/src/main.ts`（`/admin/*` 受 admin 守卫）；契约：`apps/desktop/src/pcIa.uxFlow.contract.test.ts`（TF-NAV-1~4 / TF-ROUTE-1 / URL-ALIAS-1 / URL-FALLBACK-1）。

---

## 3. 令牌规范与收敛

### 3.1 PC 端权威令牌（`o2-design.css`）

- 颜色：`--canvas` #f6f7f9、`--surface` #ffffff、`--surface-2` #f1f3f6、`--ink` #0b1220、`--ink-secondary` #475569、`--ink-muted` #64748b、`--brand` #4f46e5、`--brand-strong` #4338ca、`--brand-soft` rgb(79 70 229 / 12%)、`--success` #059669、`--danger` #dc2626、`--hairline` rgb(15 23 42 / 8%)。
- 空间：`--space-1..10` = 4/8/12/16/24/32/48/64 px；`--spacing-page` 32px；`--space-section-gap`。
- 圆角/阴影/动效：`--radius-sm/md/lg/xl` = 6/10/16/24 px、`--radius-card` 16px、`--shadow-elev-1/2/3`、`--duration-fast` 140ms、`--duration-normal` 220ms、`--ease-out`；`prefers-reduced-motion` 守卫。
- 深色：`html.dark` / `[data-theme=dark]` 覆盖，不新造暗色令牌。
- 工具类：`.o2-card` / `.o2-num` / `.o2-muted` / `.o2-brand` / `.o2-hairline` 已在 `@layer base` 定义，优先复用。

### 3.2 双视觉体系映射表（全端统一执行）

| 现状写法 | 目标写法 | 备注 |
|----------|----------|------|
| `.glass-card` / `.ai-panel` / `.modern-card` | `.o2-card` | 去玻璃/霓虹阴影，改 1px `--hairline` + `--shadow-elev-1` |
| `.ai-page` / `.ai-page-b5` / `.modern-page` / `.view-header` | `.page-shell` + `<PageHeader>` | `.ai-page` 当前全库无定义（空 class），直接清除 |
| `--color-primary` | `--brand` | 同值 #4f46e5，仅名称统一 |
| `--bg-glass` / `--bg-elevated` | `--surface` / `--surface-2` | 去透明玻璃背景 |
| `--text-primary` / `--text-secondary` / `--text-muted` | `--ink` / `--ink-secondary` / `--ink-muted` | 语义对齐 |
| `#ddd` / `#e5e7eb` 等硬编码边框 | `--hairline` | 含 `var(--line, #ddd)` 兜底清除 |
| 内联 `style=` / `:style=` 颜色值 | 令牌 class 或 scoped 样式 | 动态宽度类例外需注释说明 |
| `prompt()` / `confirm()` / `window.confirm` | `<FormDialog>` / `<ConfirmDialog>` | 见 §8 |

### 3.3 空间令牌冲突处理

`packages/ui/src/theme/tokens.css` 的 `--space-5=20px`、`--space-6=24px`、`--space-8=32px` 与 o2 的 `--space-5=24px`、`--space-6=32px`、`--space-8=48px` 数值不同。**结论：PC 端视图一律以 o2 为准**；迁移时不得直接沿用共享包同名令牌，避免间距错乱。共享包主题在 PC 端视图中被 import 的路径需改为不引入 `--space-*`（或局部重命名），实施前由 t11 逐文件核对。

---

## 4. 共享组件规范（落地于 `packages/ui/src/components`，PC 端统一引用）

| 组件 | 职责 | 关键 props | 替代的重复实现 |
|------|------|-----------|----------------|
| `PageHeader` | 标题、副标题、面包屑、操作区 | `title` / `subtitle` / `actions` / `notice?` | 各页自写 header、`view-header`、`cal-header` |
| `NoticeBar` | 数据缺口/降级说明条 | `tone`（info/warn/danger）、`text` | 各页手写提示 div |
| `SearchForm` | 查询条件区、重置、服务端/前端模式标识 | `fields` / `onSearch` / `serverSide?` | 10+ 页自写搜索表单 |
| `EmptyState` | 空数据/无权限/未配置 | `title` / `description` / `action?` | 各页空态文案与图标不一 |
| `DataTable` | 表格、列定义、缺字段列统一「—」、行操作插槽 | `columns` / `rows` / `loading` / `emptyText` | 26 页自写 table |
| `ConfirmDialog` | 危险/普通操作二次确认 | `tone`（danger/default）、`title` / `message` | `window.confirm` / `confirmMsg` |
| `FormDialog` | 带校验的输入式写操作 | `schema` / `onSubmit` / `loading` | `prompt()` 输入式写操作 |
| `Pagination` | 分页 | `page` / `size` / `total` | 各页自写分页 |
| `AsyncState` | 加载/错误/重试 | `loading` / `error` / `onRetry` | 各页 loading spinner |
| `StatusTag` | 状态标签 | `status` / `toneMap` | 手写 span 状态色 |

**组件 API 约定**：所有组件只消费 o2 令牌，不 import `packages/ui/theme/*`；`<DataTable>` 的空值单元格统一渲染「—」并支持 `column.notice` 挂说明条；`<ConfirmDialog>` / `<FormDialog>` 关闭时不得留下焦点陷阱，支持键盘 Esc 与 `prefers-reduced-motion`。

---

## 5. 全端分阶段迁移计划与协同顺序

### 阶段一｜前端基础 + 10 菜单（t11）
- 落地 §3/§4 令牌与组件；清理 `.ai-page` 空 class；10 菜单按 §6 改造。
- **工作量**：基础组件 10 个 + 10 视图改造；约中等。
- **风险**：组件 API 未稳导致返工 → 先冻结 API 再批量改视图。

### 阶段二｜后端投影字段补齐（t12）+ 前端接字段（t11 后续批次）
- 补齐待办 `applicationName/activityName/dueTime`、已办 `taskStatus`、我发起 `currentNode`；前端把「—」切换为真实值。
- **工作量**：3 处 SELECT 投影 + 前端列绑定；较小。
- **风险**：字段来源表已有列但投影未带出，需确认列名与类型（见 §7.1）。

### 阶段三｜后端新能力（t12）+ 前端写闭环（t11 后续批次）
- 团队归属端点、真实催办写端点（surface 暴露）、已办 id→job 映射、审核意见持久化与日志。
- **工作量**：1 个新端点 + 1 个 surface 代理 + 2 个投影/表；较大。
- **风险**：底层催办能力已存在但 surface 未暴露，需确认权限与状态回写；审核意见需新增审计表，涉及迁移。

### 阶段四｜全端剩余视图推广（t11 后续批次）

| 批次 | 范围 | 主要内容 | 风险/工作量 |
|------|------|----------|-------------|
| A 轻中度 | `Content*`、`Approval*`、`OrgDirectoryView`、`PersonDetailView`、`WorkbenchToday`、`MessageCenterView`、`Settings`、`Personal` | 令牌/组件替换、原生对话框首轮治理 | 中 |
| B 重灾区 | `CalendarApp`、`AttendanceApp`、`JPushApp` | 大文件拆分式改造、92+17+13 对话框迁移、裸按钮规范化 | 高，单独排期，逐页验收 |
| C 日志/审计/admin | `LogViewerApp`、`RecycleApp`、`SearchApp`、`ScriptWorkbench`、`SqlEditor`、`admin/*` | `ai-page-b5` 清理、`confirmMsg` 统一、共享组件影响面核对 | 中高 |

**协同顺序（文字版）**：
`阶段一前端诚实降级上线` → `阶段二后端补投影` → `前端接真实字段并撤说明条` → `阶段三后端补新能力` → `前端接写闭环并撤「服务端未确认」提示` → `阶段四全端推广（与二/三并行推进批次 A）`。
每阶段独立验收；后端未落地前不提前撤降级提示。

## 6. 10 菜单逐页改造前后对照与验收（v2 含后端依赖标注）

### 6.1 我的待办 `/workbench/todo`（`WorkbenchTodo.vue`，P1）
- **改造前**：应用名/活动名/截止时间显示「—」无说明；仅审批类有详情入口，其余标「暂无详情入口」；筛选仅前端标题匹配；与 `/approval/todo` 职责重叠。
- **改造后（前端）**：`<PageHeader>` + `<NoticeBar>` 说明三列来源缺失；`<DataTable>` 收敛为真实 6 列，缺值列「—」+ 说明；`<SearchForm>` 标明「当前为前端标题过滤」；加互链卡指向 `/approval/todo`。
- **后端依赖**：阶段二补 `applicationName/activityName/dueTime`（§7.1）。
- **验收**：三列缺值均有说明条；搜索标注过滤范围；互链可达；后端字段落地后「—」消失。

### 6.2 待我审批 `/approval/todo`（`ApprovalTodo.vue`）
- **改造前**：与本域审批列表重复呈现，且无与工作台待办的职责说明。
- **改造后**：保留入口（用户决定3），`<PageHeader subtitle="审批域专用，跨类型任务请前往工作台待办">`，互链 `/workbench/todo`；列/空态/分页用共享组件。
- **验收**：两入口不合并、互链成立、subtitle 文案准确。

### 6.3 已办 `/approval/done`（`ApprovalDoneView.vue`，P0）
- **改造前**：结果筛选禁用但无原因；流转区只读且「已办 id 与流转 job id 不同域」无映射；硬编码色值 2 处。
- **改造后（前端）**：禁用筛选清晰标注「数据源暂未提供办理结果」；流转区 `<EmptyState>` 说明不可映射；硬编码改 `--hairline`。
- **后端依赖**：阶段二 `taskStatus`；阶段三 id→job 映射（§7.1、§7.2）。
- **验收**：禁用态可访问（aria-disabled）；后端字段落地后筛选启用并可过滤。

### 6.4 我发起的 `/approval/started`（`StartedWorkView.vue`，P0）
- **改造前**：当前节点「—」；催办按钮本地 `role=status` 假成功提示。
- **改造后（前端）**：当前节点「—」+ 说明条；催办改 `<ConfirmDialog>` 二次确认，提交后提示 **「服务端未确认，请勿视为已催办」**，移除本地假成功态。
- **后端依赖**：阶段二 `currentNode`；阶段三真实催办写端点（§7.2）。
- **验收**：页面不再出现「已催办」伪状态；点击催办有二次确认；后端端点落地后改为真实成功/失败反馈。

### 6.5 通讯录 `/org/directory`（`OrgDirectoryView.vue`，P2）
- **改造前**：10 项中最完整（部门树→名册→详情、深链 `/org/person/:id`），但玻璃卡片与自写表格/分页。
- **改造后**：保留主从交互与深链；令牌/组件统一；`<DataTable>` + `<Pagination>`；`?view=` 兼容入口保留。
- **验收**：深链与 `?view=` 回归通过；契约 URL-ALIAS-1 不破。

### 6.6 我的团队 `/org/team`（`MyTeamView.vue`，P0）
- **改造前**：实为全量 `GET /users/list`，页面自述「绝不冒充团队」；出勤异常空壳。
- **改造后（前端）**：`<PageHeader subtitle="当前为组织名册视图，非按主管归属过滤的团队列表">`；`<NoticeBar>` 明确降级；出勤异常 `<EmptyState description="数据源暂不可用">`，不做假数字。
- **后端依赖**：阶段三团队归属端点（§7.2）。
- **验收**：页面任何位置不出现「我的团队真实成员」误导；后端端点落地后切换为归属视图并撤降级说明。

### 6.7 账号管理 `/org/accounts`（`AccountManagementView.vue`）
- **改造前**：无专用写端点、纯只读名册聚合，与通讯录/团队三页重复。
- **改造后**：保留只读诚实表述「本页为只读账号名册，新增/变更请走组织流程」；令牌/组件统一；不做增删改假按钮。
- **验收**：无伪造写操作；文案与 `/org/directory` 区分清楚。

### 6.8 文档 `/content/documents`（`ContentDocumentsView.vue`）
- **改造前**：列表+搜索/栏目/收藏+同页详情较完整；`var(--line, #ddd)` 兜底、固定栅格。
- **改造后**：兜底改 `--hairline`；栅格改响应式 `minmax`；`<SearchForm>`/`<DataTable>` 统一。
- **验收**：无硬编码兜底；窄屏下不下溢出。

### 6.9 内容审核 `/content/review`（`ContentReviewView.vue`）
- **改造前**：唯一真实写闭环（`PUT /document/publish/{id}` 与 cancel）；意见必填但本地留痕；`window.confirm`。
- **改造后（前端）**：`window.confirm` → `<ConfirmDialog>`；意见框标注「当前仅本地留痕，未写入审计」。
- **后端依赖**：阶段三意见持久化与日志（§7.2）。
- **验收**：无原生弹窗；后端落地后提示改为「意见已记录」。

### 6.10 文件 `/content/files`（`ContentFilesView.vue`）
- **改造前**：目录树+列表+上传齐备；搜索前端过滤。
- **改造后**：`<SearchForm>` 标明「当前为前端文件名过滤」；目录树/列表令牌统一。
- **验收**：过滤范围标注准确；上传交互不回退。

### 6.11 通知设置 `/admin/notifications`（`JPushApp.vue`，路线 A）
- **改造前**：实为 JPush 运维台（建/存/删推送、绑解绑设备、发消息、测试发送等十余写按钮），`prompt()`/`confirm()` 混用，内联 style 与玻璃卡片；admin 守卫普通用户不可见。
- **改造后（路线 A）**：保留运维台全部能力；菜单副标题注明「JPush 推送运维工具（运维用途，非个人通知偏好）」；17 个裸按钮改 `<PageHeader actions>` 与分组卡片；原生对话框改 `<FormDialog>`/`<ConfirmDialog>`；内联 style 清除。
- **明确不实施**：路线 B 用户偏好页及其 API（§7.3）。
- **验收**：运维功能不丢失；副标题展示；无裸 prompt/confirm；普通用户不可见仍由 admin 守卫保证。

---

## 7. 后端缺口协同明细（阶段二 / 阶段三）

### 7.1 阶段二：投影字段补齐（SELECT 投影，非新能力）

| 页面 | 字段 | 来源（已存在） | 现状 | 后端动作 | 前端动作 | 验收 |
|------|------|----------------|------|----------|----------|------|
| 我的待办 | `applicationName` / `activityName` / `dueTime` | `PP_C_WORK` 表 `xapplicationName` / `xactivityName` / `xactivityArrivedTime`（`processplatform_assemble_surface/src/lib.rs` SELECT 中已见同类列，如 :1208） | 投影未带出 | `my/paging` 与 started 投影补列并映射为契约字段名 | 列绑定真实值，撤说明条 | 三条记录有真实值；无新列迁移 |
| 已办 | `taskStatus` | 数据源列存在但 SELECT 未含（R16 注释） | 筛选长期禁用 | 已办列表投影补 `taskStatus` | 启用 `<SearchForm>` 结果筛选 | 可按结果过滤且计数正确 |
| 我发起的 | `currentNode` | 流程实例当前节点可由底层投影解析 | 显示「—」 | started 投影补当前节点字段 | 列绑定真实值，撤说明条 | 有流程实例时显示节点名 |

> 字段契约命名统一为 camelCase；后端补列前前端保持「—」+ 说明条，不得反向 mock。

### 7.2 阶段三：新能力

| 能力 | 现状证据 | 后端动作 | 前端动作 | 验收 |
|------|----------|----------|----------|------|
| 团队归属端点 | `organization_assemble_control/src/u2_router.rs:9` 仅 `/users/list`；`u2_org.rs:1214` 为全量清单；无 team/leader 生产路由 | 新增按当前主管/团队过滤的端点（含成员与出勤异常摘要） | `/org/team` 切真实端点，撤降级文案 | 仅返回归属成员；出勤异常有真实来源或明确空态 |
| 真实催办写端点 | 底层已有 `processplatform_service_processing/src/lib.rs:1249 task_id_urge`、`:2041 touch_urge`，写 `"urged"` 并记日志；`routes.rs:44-52` 未暴露 surface 路由 | surface 层暴露催办路由并回传确认状态（复用底层能力，权限校验） | `<ConfirmDialog>` 后调真实端点，按响应显示成功/失败 | 无「服务端未确认」残留；失败可重试且状态回退 |
| 已办 id→job 映射 | `lib.rs:4467` timer 生成 `job_id`、`:4471` 返回 `jobId`；handler 多以 `job_id` 为参数 | 已办投影补 `jobId` 映射字段 | 流转区可跳真实流转详情 | 已办记录可打开对应 job 流转 |
| 审核意见持久化与日志 | `ContentReviewView.vue` 意见仅本地留痕，门面 review 无字段 | 补意见字段与审计日志表（迁移脚本） | 审核提交附带意见；撤「仅本地留痕」提示 | 发布/撤回均可在审计中查到操作人与意见 |

### 7.3 明确不实施项：通知偏好 API（路线 B）

路线 B（将 `/admin/notifications` 重建为用户通知偏好配置页）需新增偏好存储与读写 API，属后续需求。**本轮不实现、不预留假入口、不假装已完成。** 如后续启动，需单独需求评审与排期。

### 7.4 后端未落地前的统一降级口径

- 缺字段 → 「—」+ `<NoticeBar tone="warn">` 说明来源缺失，不做空字符串/0 填充。
- 假写状态 → 明确「服务端未确认」，禁用伪成功态。
- 无归属数据 → 标明「组织名册视图，非团队列表」。
- 无审计 → 标明「仅本地留痕，未写入审计」。
- 任何降级提示随后端落地同步撤除，撤销动作纳入对应阶段验收。

---

## 8. 原生对话框迁移策略

| 文件 | 数量 | 现状 | 目标 | 特殊说明 |
|------|------|------|------|----------|
| `AttendanceApp.vue` | 92 | `prompt()` 输入式写操作 + `confirmMsg` 删除确认 | `<FormDialog>`（带校验）/`<ConfirmDialog tone="danger">` | 按 507/689-697/705-725/843-1000 等分段迁移，每 20 处一验收；不得改变后端调用 |
| `Personal.vue` | 48 | `prompt()`/`confirm()` | `<FormDialog>`/`<ConfirmDialog>` | 与设置页表单复用字段 schema |
| `JPushApp.vue` | 17 | 裸 `prompt()`/`confirm()` + 裸按钮 | `<FormDialog>`/`<ConfirmDialog>` + `<PageHeader actions>` | 路线 A 范围内，功能不删 |
| `CalendarApp.vue` | 13 | 原生对话框 | `<FormDialog>`/`<ConfirmDialog>` | 与 822 行样式治理同批 |
| `ContentReviewView.vue` | 1 | `window.confirm` | `<ConfirmDialog tone="danger">` | 阶段一完成 |
| `ScriptWorkbench.vue` | 38+ `confirmMsg` | 自研 toast 确认 | 统一 `<ConfirmDialog>`（保留 toast 反馈） | `confirmMsg` 非原生但视觉不一，纳入批次 C |

**总则**：PC 端视图中不得再出现裸 `window.prompt`/`window.confirm`/`confirm()`/`prompt()`；输入式写操作必须带字段校验与取消返回；删除类必须 danger 样式并明示对象名称。

---

## 9. P0/P1 四项归属结论

| 项 | 归属结论 | 本轮动作 | 后续依赖 |
|----|----------|----------|----------|
| 已办结果（`taskStatus`） | **后端待排期**（阶段二） | 前端禁用态清晰化 | t12 补投影后启用筛选 |
| 催办假写 | **前端本轮修文案 + 后端待排期**（阶段三） | 改「服务端未确认」，删伪成功态 | surface 暴露真实催办端点 |
| 我的团队归属 | **后端待排期**（阶段三） | 前端标明名册视图，不冒充团队 | 团队归属端点 |
| 通知错配 | **路线 A 本轮前端治理** | JPush 运维台视觉统一 + 菜单副标题 | 路线 B 为后续需求，不实施 |

---

## 10. 验收口径（v2 扩展为五类 + 全端 + 后端）

1. **视觉一致性**：PC 端 26 视图 + admin 组件中 `glass-card`/`ai-panel`/`ai-page`/`ai-page-b5`/`--color-primary`/硬编码色值/内联 style 清零（可保留的例外需书面注释）；`.ai-page` 空 class 全清。
2. **组件收敛**：10 个共享组件在全端落地；无逐页自写搜索/空态/表格/分页；`packages/ui/theme/*` 不再被 PC 端视图引用。
3. **功能诚实**：§7.4 降级口径逐条核对；无假成功、无假团队、无假写按钮；双待办互链与职责说明成立。
4. **交互与可访问性**：`confirm()`/`prompt()` 清零；对话框支持 Esc/焦点管理；`prefers-reduced-motion` 生效；禁用态 `aria-disabled`。
5. **构建与回归**：`pnpm build` 通过；`pcIa.uxFlow.contract.test.ts` 全绿；路由与 `?view=` 兼容回归；构建产物在测试服刷新后验证。
6. **后端契约（阶段二/三）**：字段命名与 §7.1 表一致；催办有真实响应；团队端点仅返回归属成员；审核意见可在审计查询；后端未落地前前端提示不撤除。
7. **分阶段门禁**：每阶段独立验收，阶段二/三后端未合入前不得进入对应前端「撤降级」批次。

---

## 11. 用户审核清单（v2）

- [ ] 确认推广范围扩至整个 PC 端（26 视图 + admin 组件），接受分批与重灾区单独排期（§2、§5）。
- [ ] 确认通知设置走路线 A，路线 B 与通知偏好 API 本轮不实施（§6.11、§7.3）。
- [ ] 确认双待办入口保留、互链说明职责（§1、§6.1、§6.2）。
- [ ] 确认后端缺口一同实施及阶段二/三拆分与字段契约（§5、§7）。
- [ ] 确认 PC 端空间令牌以 `o2-design.css` 为准，共享包同名令牌不沿用（§3.3）。
- [ ] 确认 10 个共享组件 API 与 `<DataTable>` 空值「—」规则（§4）。
- [ ] 确认原生对话框迁移策略，尤其 AttendanceApp 92 处分段迁移（§8）。
- [ ] 确认诚实降级口径与「后端未落地不撤提示」门禁（§7.4、§10.7）。
- [ ] 确认 P0/P1 四项归属结论（§9）。
- [ ] 确认验收口径与构建/测试服验证方式（§10）。
- [ ] 确认 v2 取代 v1，审核通过后才放行 t11/t12 实施。

**以上任一项未确认，实施（t11/t12）不得启动。**
