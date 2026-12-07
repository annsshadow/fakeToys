# oa4rust IA 100 轮重构 — t3 目标信息架构蓝图（PC + 移动）

> 团队：oa4rust-ia-100rounds（专用序列，与旧 opt1000 系列 R658 台账不同）。
> 基线锚点：基线 HEAD `2555327e09c492abc36d03ed0ad900d0d094be44`；开工台账 `docs/ops/oa4rust-ia-100rounds-baseline.md`；专用分支 `ia-business-rebuild-100r`。
> 输入：t1 开工门禁与基线固化、t2 现状诊断（`oa4rust/docs/ops/oa4rust-ia-t2-current-state-diagnosis.md`）、captain 前置侦察情报、backend-architect 五领域门面情报。本蓝图是 t4/t5 实现的唯一 IA 依据，后续轮次按独立评审 findings 迭代。
> **真实路径声明（遵循 captain 对齐要求③）**：本文所有源码引用统一使用真实工作区路径——桌面入口 `oa4rust/frontend/apps/desktop/src/main.ts`、侧栏数据 `oa4rust/frontend/apps/desktop/src/components/admin/adminNav.ts`、业务 API 门面 `oa4rust/frontend/packages/apis/src/index.ts`。t2 诊断 §2.1/§2.2 中写作 `oa4rust/frontend/desktop/src/...` 的引用为路径笔误，留待后续轮次顺手修正（本轮 in-scope 仅本蓝图，不改 t2 文档）。
> 保密：本文只描述结构，不含真实域名/IP/凭据；测试服地址从环境变量或 `.local.keys` 注入，文档仅写占位符。

---

## 一、设计原则与验收判据

### 1.1 五条设计原则

1. **角色×场景×任务驱动，不按 crate 分组**：一级导航以"我要完成什么"命名，不出现 query-*-designer、cms-*-designer 等实现模块名；后端 96 crate 与前端 6+15+58 菜单的 1:1 映射是病灶，必须打散。
2. **一页一职责**：列表页只列、详情页只呈现上下文、动作在详情上下文内完成；消灭 Dashboard 470 行混杂、ProcessWork 3258 行巨页。
3. **业务态与开发态物理分离**：设计器（流程/表单/查询/门户/内容/配置）收进「设计器中心」受控子入口，普通员工默认视图不可见；QueryManager 顶部 4 个调试按钮不得出现在业务页。
4. **视图只依赖领域门面**：五个领域门面（Workbench/ApprovalTask/OrgPerson/ContentCenter/SystemAdmin）是前后端解耦落点，视图不再经 `@oa4rust/sdk` 的 `api('字面路径')` 拼装；门面以兼容方式包裹既有端点，请求/响应形状不变。
5. **兼容层零破坏**：旧 URL redirect、既有 API 契约、`adminNav.test.ts` 的 label/meta.title 双向校验在重构后保持等价或转写为新契约；PC 与移动共用五领域语义，移动不是桌面的技术路径复制。

### 1.2 本蓝图承诺的验收判据（承接 t2 §6 七条）

| # | 判据 | 本蓝图的落点 |
|---|---|---|
| 1 | 菜单收敛为五用户任务领域 + 少量受控子入口 | §3.1 / §4.1 一级导航树，普通员工默认视图零技术命名 |
| 2 | Dashboard 按角色裁剪 | §3.2 P1-01 今日概览按四角色给差异化区块 |
| 3 | 巨型页按"列表→详情→动作"拆分 | §3.2 审批领域四页 + 详情 drill-down |
| 4 | 9 同构 CRUD 页收敛为对象级内容中心 | §3.2 内容中心四页 + §5.3 设计器收编 |
| 5 | 移动 19 页 5 tab 对齐五领域，审批不再割裂 | §4 全章 |
| 6 | 旧 URL redirect 与既有契约零破坏 | §5 全章分层策略 |
| 7 | 五门面成为视图调用 entry | §6 领域门面映射表 |

---

## 二、五用户任务领域总览（角色 × 任务 × 门面）

五领域是"用户任务领域"，不是技术 crate 分组。下表是整份蓝图的骨架：每个领域给出面向用户的命名、服务的角色高频任务、对应后端门面，以及被收编的现有碎片入口。

| # | 用户任务领域（一级导航名） | 面向角色与高频任务 | 后端领域门面 | 收编的现有碎片入口（现状） |
|---|---|---|---|---|
| 1 | **我的工作台** | 全员：早上看"与我相关"的待办/待阅/我发起/通知摘要；主管看团队待办摘要；IT 看系统运行摘要 | `WorkbenchService` | `/dashboard`、Dashboard.vue 混杂卡片、ControlPanel 最近应用、通知/日程/公告 |
| 2 | **审批与任务** | 员工/主管：待我审批→详情→表单附件→流转→动作；我发起的进度；抄送我的 | `ApprovalTaskService` | `/process/work`、`/process/task-center`、ProcessWork.vue(3258 行)、process-form/dict/script-designer（设计态移出） |
| 3 | **组织与人员** | 全员：查同事/部门；主管看我的团队；管理员维护身份与授权 | `OrgPersonService` | `/org`、`/directory`、OrgViewer.vue、role/three-member/appinfo |
| 4 | **内容中心** | 全员：查文档/公告/文件；主管与运营：栏目/站点、内容审核；管理员：模板/对象维护 | `ContentCenterService` | document/category/hotpic/template/collect/form/view/fileinfo + 9 个 cms-* 平级页 + FileManager.vue |
| 5 | **系统管理** | 管理员/IT：用户与授权、字典与配置、运行概览、日志审计、通知推送 | `SystemAdminService` | program/server/config-designer/deployment/log-viewer/jpush/common/control-panel |
| 受控 | **设计器中心**（默认隐藏） | 管理员/流程设计者/IT：流程、表单、查询、门户、内容建模、配置设计 | （各设计态门面，经 SystemAdmin 受控入口） | query-*-designer 6 项、cms-*-designer 6 项、process-*-designer 5 项、portal-*-designer 5 项、config-designer |

**命名纪律**：一级导航只出现上表 5 个中文任务名 + 1 个受控入口；二级页面名用业务语言（待我审批、通讯录、栏目与站点），不得出现 designer、viewer、crate 名或动词化的技术操作名。

---

## 三、PC 目标信息架构

### 3.1 一级导航树

```
我的工作台                        （全员可见，角色裁剪内容）
  ├─ 今日概览          /app/workbench/today
  ├─ 我的待办          /app/workbench/todo
  ├─ 我发起的          /app/workbench/started
  ├─ 消息与通知        /app/workbench/messages
审批与任务                        （全员可见）
  ├─ 待我审批          /app/approval/todo
  ├─ 我已办理          /app/approval/done
  ├─ 我发起的审批      /app/approval/started
  ├─ 抄送我的          /app/approval/cc
  └─ 审批详情          /app/approval/detail/:id   （由列表/概览 drill-down，不进一级菜单）
组织与人员                        （全员可见，授权区块按角色显示）
  ├─ 通讯录            /app/org/directory?view=directory
  ├─ 组织架构          /app/org/directory?view=orgchart
  ├─ 我的团队          /app/org/team              （主管/管理员可见）
  ├─ 人员详情          /app/org/person/:id?view=detail  （drill-down）
  └─ 用户与授权        /app/org/accounts          （管理员可见，从系统管理交叉链接）
内容中心                          （全员可见，审核/维护区块按角色显示）
  ├─ 我的文档          /app/content/documents
  ├─ 栏目与站点        /app/content/channels
  ├─ 内容审核          /app/content/review        （主管/运营可见）
  ├─ 文件空间          /app/content/files
  └─ 内容详情          /app/content/detail/:id    （drill-down）
系统管理                          （管理员/IT 可见）
  ├─ 运行概览          /app/admin/operations
  ├─ 字典与配置        /app/admin/settings
  ├─ 日志与审计        /app/admin/logs
  ├─ 通知与推送        /app/admin/notifications
  └─ 程序与部署        /app/admin/programs
──────────────── 受控子入口（默认隐藏，按角色授权） ────────────────
设计器中心            /app/studio               （仅管理员/设计者/IT）
  ├─ 流程设计 /app/studio/process
  ├─ 表单设计 /app/studio/form
  ├─ 查询设计 /app/studio/query
  ├─ 门户设计 /app/studio/portal
  ├─ 内容建模 /app/studio/content
  └─ 配置设计 /app/studio/config
```

**菜单收敛量化**：现状 6 组 58 项 → 新默认一级 5 项 + 二级约 22 项（其中 3 项为角色条件显示）+ 1 个受控入口（含 6 项设计器）。所有被移出的设计器旧路径仍可直达（见 §5.3），只是不再出现在普通员工默认视图。

### 3.2 页面清单与逐页契约

每个页面定义：唯一职责 / 区块内容 / 数据来源（门面方法）/ 主要操作 / 跳转。门面方法名为建议契约，落地时以 backend-architect 五门面实际签名为准，语义不变。

#### 领域 1 · 我的工作台（门面 `WorkbenchService`）

| 路由 | 唯一职责 | 区块内容 | 数据来源（门面） | 主要操作 | 跳转 |
|---|---|---|---|---|---|
| `/app/workbench/today` P1-01 今日概览 | 一屏回答"我今天要做什么"，按角色裁剪，绝不堆叠所有卡片 | 员工：待办数/待阅数/我发起进度/通知摘要/今日日程；主管：增加团队待办摘要/团队出勤异常；管理员：增加待审内容数；IT：增加系统运行摘要 | `WorkbenchService.getTodaySummary()`、`getNoticeDigest()` | 查看各卡片计数、点卡片进对应任务列表 | 待办→`/app/approval/todo`；通知→messages；日程→日程详情；异常→`/app/org/team` |
| `/app/workbench/todo` P1-02 我的待办 | 聚合"所有需要我处理的事"的唯一入口 | 待办任务列表（标题/来源/截止时间/状态） | `WorkbenchService.getMyTodos()` | 筛选、排序、点开处理 | 项→`/app/approval/detail/:id` |
| `/app/workbench/started` P1-03 我发起的 | 追踪我发起事项的进度，不含他人待办 | 我发起的流程/申请列表 + 当前节点 | `WorkbenchService.getMyStarted()` | 查看进度、催办 | 项→对应审批详情 |
| `/app/workbench/messages` P1-04 消息与通知 | 集中阅读通知与待阅，管理已读状态 | 通知列表（未读标记/来源/时间）、已读筛选 | `WorkbenchService.getNotices()`、`markRead(id)` | 标记已读、筛选未读 | 通知关联业务→目标详情 |

#### 领域 2 · 审批与任务（门面 `ApprovalTaskService`）

| 路由 | 唯一职责 | 区块内容 | 数据来源（门面） | 主要操作 | 跳转 |
|---|---|---|---|---|---|
| `/app/approval/todo` P2-01 待我审批 | 只做"待办列表"，不承担表单与流转 | 待审批任务列表 + 批量选择 | `ApprovalTaskService.listTodo()` | 筛选、批量勾选、点开处理 | 项→`/app/approval/detail/:id` |
| `/app/approval/done` P2-02 我已办理 | 查历史办理结果与流转历史 | 已办任务列表 + 办理结果/时间 | `ApprovalTaskService.listDone()` | 按结果/时间筛选、查流转 | 项→详情（只读流转） |
| `/app/approval/started` P2-03 我发起的审批 | 追踪我发起审批的当前节点 | 我发起列表 + 节点进度 | `ApprovalTaskService.listStarted()` | 查看、催办、撤回（有权限时） | 项→详情 |
| `/app/approval/cc` P2-04 抄送我的 | 只读查看抄送给我的审批 | 抄送列表 | `ApprovalTaskService.listCc()` | 筛选、阅读 | 项→详情（只读） |
| `/app/approval/detail/:id` P2-05 审批详情 | **在同一上下文完成详情→表单附件→流转→动作**，替代 ProcessWork 3258 行巨页 | ①任务概要 ②表单与附件 ③流转时间线 ④动作区（同意/驳回/转办/评论，按权限显示） | `ApprovalTaskService.getDetail(id)`、`getForm(id)`、`getTimeline(id)` | 同意/驳回/转办/评论、下载附件、查看流转 | 处理成功→返回来源列表并 toast；关联发起人→`/app/org/person/:id` |

#### 领域 3 · 组织与人员（门面 `OrgPersonService`）

| 路由 | 唯一职责 | 区块内容 | 数据来源（门面） | 主要操作 | 跳转 |
|---|---|---|---|---|---|
| `/app/org/directory?view=directory` P3-01 通讯录 | 按姓名/部门找人，一个视图收敛原 directory/org/OrgViewer 多入口 | 搜索框 + 部门筛选 + 人员卡片列表 | `OrgPersonService.searchPeople(q)` | 搜索、按部门筛选、点人 | 人→`/app/org/person/:id?view=detail`；切 `?view=orgchart` |
| `/app/org/directory?view=orgchart` P3-02 组织架构 | 看部门层级与汇报关系（同一页 view 切换，非新菜单项） | 部门树 + 节点人数 + 展开收起 | `OrgPersonService.getDepartmentTree()` | 展开/折叠、选部门看成员 | 部门→切 directory 视图并带部门筛选 |
| `/app/org/team` P3-03 我的团队 | 主管看本团队人员与出勤异常摘要 | 团队成员列表 + 出勤异常摘要 | `OrgPersonService.getMyTeam()` | 查看成员、看异常 | 人→人员详情；异常→考勤明细（契约保留） |
| `/app/org/person/:id?view=detail` P3-04 人员详情 | 展示单人身份、部门、联系方式、授权概况 | 基本信息 + 身份 + 任职 + 授权摘要 | `OrgPersonService.getPerson(id)` | 查看、复制联系方式；（管理员）进入授权 | 授权→`/app/org/accounts` |
| `/app/org/accounts` P3-05 用户与授权 | 管理员维护账号、角色与授权（从系统管理交叉链接，避免与通讯录割裂） | 账号列表 + 角色分配 + 授权编辑 | `OrgPersonService.listAccounts()`、`assignRole()` | 启停账号、分配角色 | 人→人员详情 |

> view 参数约定：`?view=directory|orgchart|detail` 三态收敛原平级页；改变 view 不改路由 path，保证旧书签兼容（见 §5.2）。

#### 领域 4 · 内容中心（门面 `ContentCenterService`）

| 路由 | 唯一职责 | 区块内容 | 数据来源（门面） | 主要操作 | 跳转 |
|---|---|---|---|---|---|
| `/app/content/documents` P4-01 我的文档 | 查文档/公告/收藏，按内容对象而非 CRUD 类型组织 | 文档列表（标题/栏目/更新人/时间）+ 收藏筛选 | `ContentCenterService.listDocuments()` | 搜索、按栏目筛选、收藏、点开 | 文档→`/app/content/detail/:id` |
| `/app/content/channels` P4-02 栏目与站点 | 运营维护栏目/站点树，一个页替代原 9 个平级 CRUD 表的导航层 | 栏目/站点树 + 选中栏目下内容概览 | `ContentCenterService.getChannels()` | 展开栏目、查看栏目内容、新建（有权限时） | 栏目→documents 带栏目筛选；模板/站点→受控设计器 |
| `/app/content/review` P4-03 内容审核 | 主管/运营集中审核待发布内容 | 待审列表 + 审核动作区 | `ContentCenterService.listForReview()`、`review(id, action)` | 通过/退回、查看内容 | 项→内容详情 |
| `/app/content/files` P4-04 文件空间 | 浏览/上传文件与目录，收编 FileManager 热点 | 目录树 + 文件列表 + 上传区 | `ContentCenterService.listFiles()`、`upload()` | 浏览、上传、下载、删除（有权限时） | 文件关联内容→内容详情 |
| `/app/content/detail/:id` P4-05 内容详情 | 只读呈现单篇内容与元数据 | 正文 + 元数据 + 所在栏目 | `ContentCenterService.getContent(id)` | 阅读、下载附件 | 栏目→channels |

#### 领域 5 · 系统管理（门面 `SystemAdminService`）

| 路由 | 唯一职责 | 区块内容 | 数据来源（门面） | 主要操作 | 跳转 |
|---|---|---|---|---|---|
| `/app/admin/operations` P5-01 运行概览 | IT 一屏看系统健康，替代 ControlPanel 混杂页 | 服务状态卡 + 缓存/程序中心只读概览 + 最近部署 | `SystemAdminService.getRuntimeOverview()` | 查看状态、下钻 | 日志→logs；程序→programs |
| `/app/admin/settings` P5-02 字典与配置 | 维护字典、配置与推送参数（运行态参数，非设计态脚本） | 字典表 + 配置项编辑 | `SystemAdminService.getSettings()`、`updateSetting()` | 编辑配置、改字典 | 脚本/高级设计→受控设计器（明确告示） |
| `/app/admin/logs` P5-03 日志与审计 | 查询运行日志与操作审计 | 日志列表 + 筛选 + 详情 | `SystemAdminService.queryLogs()` | 按级别/时间筛选、导出 | 日志关联用户→人员详情 |
| `/app/admin/notifications` P5-04 通知与推送 | 配置系统通知与推送任务 | 推送列表 + 新建/编辑 | `SystemAdminService.listPushTasks()` | 新建推送、启停 | 任务详情 |
| `/app/admin/programs` P5-05 程序与部署 | 程序中心与部署状态只读概览 + 受控操作 | 程序列表 + 部署状态 + 受控操作区 | `SystemAdminService.listPrograms()` | 查看状态、受控重启/部署 | 运行概览 |

#### 受控子入口 · 设计器中心（` /app/studio`）

默认不出现在普通员工导航；仅管理员/流程设计者/IT 可见，进入需二次确认"设计态"。子页沿用既有设计器能力，但**改由受控门面调用**，并去掉 QueryManager 顶部调试按钮对业务用户的暴露。

| 子页 | 唯一职责 | 数据来源 | 收编的旧路径（见 §5.3） |
|---|---|---|---|
| `/app/studio/process` 流程设计 | 设计流程定义 | 流程设计门面 | process-designer / process-form-designer 等 |
| `/app/studio/form` 表单设计 | 设计表单与 xform | 表单设计门面 | form-designer / process-xform |
| `/app/studio/query` 查询设计 | 设计 SQL/表格/视图/统计/导入/查找定义（开发态） | 查询设计门面 | query-*designer 6 项、find-designer |
| `/app/studio/portal` 门户设计 | 页面搭建与控件/脚本设计 | 门户设计门面 | portal-*-designer 5 项 |
| `/app/studio/content` 内容建模 | CMS 模型/字典/表单/脚本/xform 设计 | 内容设计门面 | cms-*-designer 6 项 |
| `/app/studio/config` 配置设计 | 高级配置脚本设计 | 配置设计门面 | config-designer |

---

## 四、移动目标信息架构

### 4.1 设计原则与 tabBar 重排

现状：`oa4rust/frontend/h5/` 侧（路径以 t2 记录的 19 页 5 tab 为准）19 页、tabBar 为 工作台/消息/审批/考勤/我的，复制桌面技术划分；审批被拆为 process/list 与 process/start 两页，任务上下文割裂。

目标：**5 tab 与五用户任务领域对齐**，移动不是桌面的路径镜像，而是"移动高频任务优先"的重组：

| 新 tab | 对应领域 | 相对现状的变化 |
|---|---|---|
| 工作台 | 我的工作台 | 保留；吸收原"消息"tab 的通知摘要，吸收原"考勤"tab 为工作台卡片（打卡/考勤是高频但不必独占 tab） |
| 审批 | 审批与任务 | 保留；**列表 + 发起 + 详情合并进一个 tab**：顶部"发起"按钮进入发起子页，列表项进详情，详情内完成动作，不再割裂 |
| 通讯录 | 组织与人员 | 新增（替代原"消息"tab 的位置，原消息并入工作台） |
| 内容 | 内容中心 | 新增：文档/公告/文件，替换原分散 doc/collect/browse 多页 |
| 我的 | 个人 + 系统管理入口 | 保留；管理员在我的页显示"系统管理"入口（轻量只读 + 受控操作） |

> 移动不做完整系统管理/设计器：设计态能力只在 PC 受控入口提供，移动 my 页对管理员仅暴露只读概览与告警处理，避免小屏做高危操作。

### 4.2 移动页面清单（19 → 约 14 页）

| 新页 | 唯一职责 | 区块内容 | 数据来源（门面，与 PC 共用） | 主要操作 | 跳转 / 对应旧页 |
|---|---|---|---|---|---|
| M1 工作台首页 | 移动一屏看今日任务与快捷动作 | 待办/待阅数字、通知摘要、打卡卡、日程 | `WorkbenchService.getTodaySummary()` | 打卡、点数字进任务 | 合并旧 index + attendance 入口 + message 摘要 |
| M2 待我审批 | 移动审批列表（拇指优先） | 待办列表 + 顶部"发起"按钮 | `ApprovalTaskService.listTodo()` | 筛选、点开、发起 | 合并旧 process/list + process/start 入口 |
| M3 审批详情 | 移动完成详情→表单→动作 | 概要 + 表单附件 + 流转 + 动作大按钮 | `ApprovalTaskService.getDetail(id)` | 同意/驳回/转办 | 新页（旧无完整详情闭环） |
| M4 审批发起 | 选模板→填表单→提交 | 模板选择 + 表单 + 提交 | `ApprovalTaskService.startProcess()` | 提交、暂存 | 由 M2 顶部"发起"进入（旧 process/start） |
| M5 通讯录 | 找人/找部门 | 搜索 + 部门树 + 人员卡 | `OrgPersonService.searchPeople()` | 搜索、点人 | 合并旧 contacts + org |
| M6 人员详情 | 单人信息 + 联系 | 基本信息 + 任职 + 联系 | `OrgPersonService.getPerson(id)` | 打电话/发消息 | 旧 contacts 详情 |
| M7 我的消息 | 通知列表与已读 | 通知列表 | `WorkbenchService.getNotices()` | 标记已读 | 由工作台通知摘要进入（旧 message） |
| M8 内容/文档 | 文档公告列表与阅读 | 文档列表 + 栏目筛选 | `ContentCenterService.listDocuments()` | 搜索、点开 | 合并旧 doc + collect + browse |
| M9 内容详情 | 读文档 | 正文 + 附件 | `ContentCenterService.getContent(id)` | 阅读、下载 | 旧 doc 详情 |
| M10 文件空间 | 移动查看/上传文件 | 目录 + 文件列表 + 上传 | `ContentCenterService.listFiles()` | 浏览、拍照上传 | 旧 browse/recycle 部分 |
| M11 日程 | 我的日程 | 日程列表 + 详情 | `WorkbenchService.getSchedule()` | 查看 | 旧 calendar |
| M12 会议 | 会议列表与加入 | 会议列表 + 加入 | `WorkbenchService.getMeetings()` | 加入会议 | 旧 meeting |
| M13 社区 | 论坛列表/主题/发帖合并 | 主题列表 + 详情 + 发帖入口 | `WorkbenchService.getForumTopics()` | 浏览、发帖 | 合并旧 bbs/list + bbs/topic + bbs/new |
| M14 我的 | 个人设置 + 管理员系统管理入口 | Profile + 设置 + 管理员入口 | `OrgPersonService.getPerson(self)`、`SystemAdminService.getRuntimeOverview()`（管理员） | 改资料、（管理员）看运行概览 | 旧 mine + settings |

**移动契约一致性**：M2/M3/M4 与 PC 审批领域共用 `ApprovalTaskService`，请求/响应形状一致，保证"PC 发起、移动审批"闭环；view 参数与详情 id 语义与 PC 相同。

---

## 五、旧 URL 重定向与契约保留策略

**总原则**：分层兼容，旧地址不 404、不静默改语义；所有 redirect 只做入口映射，不改后端契约。现状 `oa4rust/frontend/apps/desktop/src/main.ts` 已有大量 `{ path: 'X', redirect: '/app/admin/X' }` 别名与 `{ path: '/:pathMatch(.*)*', redirect: '/login' }` 兜底——**这些原样保留，零改动**。

### 5.1 第一层：现有 redirect 原样保留（零风险）

- main.ts 中约 58 条 `path: 'X' → /app/admin/X` 别名、AppShellHome 空路径 → `/app/dashboard`、通配兜底 → `/login` 全部保留；
- `adminNav.test.ts` 对 label/meta.title 的双向校验在迁移期以"旧标签→新标签"映射表转写，不直接删除断言。

### 5.2 第二层：旧业务路径 → 新任务路径（新增 redirect）

| 旧路径 | 新路径 | 说明 |
|---|---|---|
| `/dashboard` | `/app/workbench/today` | 旧工作台入口重定向到裁剪后的今日概览 |
| `/process/work` | `/app/approval/todo` | 旧流程工作区→待我审批 |
| `/process/task-center` | `/app/approval/started` | 旧任务中心→我发起的审批 |
| `/org` / `/directory` | `/app/org/directory?view=directory` | 两入口合并到通讯录视图 |
| `/file` | `/app/content/files` | 文件入口→内容中心文件空间 |
| `/document` | `/app/content/documents` | 文档入口→我的文档 |
| `/attendance` | `/app/workbench/today#attendance` | 考勤并入工作台卡片（移动同策略） |
| `/im` / `/bbs` / `/meeting` / `/calendar` | 保留并映射到对应移动 M7/M12/M13/M11 语义的 PC 等价页 | 不删入口，仅归位到领域菜单 |

### 5.3 第三层：设计器/开发态旧路径 → 受控入口（保留可达、退出默认视图）

- query-*-designer 6 项、cms-*-designer 6 项、process-*-designer 5 项、portal-*-designer 5 项、config-designer、find-designer 等旧路径：原 redirect（`X → /app/admin/X`）保留，使其**仍可直达**；同时在受控入口 `/app/studio/*` 下提供新路径，并从 `adminNav` 默认分组移出。
- 过渡期设计器旧组件内部硬编码链接仍指向 `/app/admin/X`，靠第一层 redirect 兜底，不要求一次性改完。
- QueryManager 顶部 4 个调试按钮从业务页移除，迁到 `/app/studio/query` 的"开发调试"折叠区（仅设计态可见）。

### 5.4 契约不变保证

- 所有领域门面以**包裹**方式调用既有 `@oa4rust/sdk` 端点：请求参数与响应 JSON 形状不变，后端 96 crate 无需重命名；
- 视图不再直接拼字面路径，但既有直连调用在迁移期继续工作（门面与直连并存，逐步收敛）；
- 移动端与 PC 共用门面，详情 id、view 参数语义一致。

---

## 六、五领域门面映射与前后端解耦路径

现状病根（t2 §2.4 / captain 情报①）：`oa4rust/frontend/packages/apis/src/index.ts:10` 自述"桌面端视图实际直接经 @oa4rust/sdk 的 api 调字面路径，本包当前无视图消费方"——业务 API 门面空置。本蓝图把 `@oa4rust/apis` 作为五领域门面的落包位置：

| 用户任务领域 | 前端门面（落 `packages/apis`） | 后端门面（backend-architect 建议） | 聚合的现有 crate 表面（热点依据） |
|---|---|---|---|
| 我的工作台 | `WorkbenchFacade` | `WorkbenchService` | Dashboard/通知/日程/公告 + ControlPanel 最近应用 |
| 审批与任务 | `ApprovalTaskFacade` | `ApprovalTaskService` | processplatform surface（948 路由热点） |
| 组织与人员 | `OrgPersonFacade` | `OrgPersonService` | OrgViewer(约 397)/OrgDirectory 调用热点、role/three-member |
| 内容中心 | `ContentCenterFacade` | `ContentCenterService` | cms（480 路由热点）、FileManager(236)、CmsIndexApp(232) |
| 系统管理 | `SystemAdminFacade` | `SystemAdminService` | program_center(346)、attendance(233)、日志/配置/推送 |

**解耦三步走**（每步对应后续迭代轮次，不在本蓝图实现）：
1. 建门面壳：五个 Facade 以兼容方式包裹现有点对点 api 调用，形状不变（RED→GREEN 用契约测试锁定）；
2. 视图改调门面：按 §3/§4 页面清单逐页把字面路径调用替换为门面方法，热点页优先（ProcessWork/OrgViewer/FileManager/CmsIndexApp/AttendanceApp）；
3. 门面内聚：在门面层做聚合与裁剪（如工作台按角色只取所需字段），后端 crate 保持不动，彻底切断"crate→菜单"泄漏。

---

## 七、四类角色×场景走查（验证 IA 符合用户心智）

| 角色 | 场景 | 目标 IA 下的任务路径（验证无跨领域拼装） |
|---|---|---|
| 普通员工 | 早上看今天要做什么并处理一条审批 | 打开 → 工作台今日概览（只看我的）→ 点待办 → 待我审批 → 点开详情 → 同意 → 返回列表，全程 4 步、零技术页 |
| 主管 | 批量审批 + 看团队出勤异常 | 审批与任务 → 待我审批（批量）→ 详情动作；组织与人员 → 我的团队看出勤异常，两领域各司其职 |
| 管理员 | 维护内容对象 + 设计一个查询 | 内容中心 → 栏目与站点/我的文档；需要设计时显式进入受控设计器中心 → 查询设计，业务态与设计态分离 |
| IT 运维 | 看日志与部署状态 | 系统管理 → 运行概览 → 日志与审计 / 程序与部署，一域内闭环，不再 10 项技术菜单里翻找 |

---

## 八、风险边界与后续轮次承接

1. 本蓝图是**目标结构**，不承诺一次性删除任何既有路由；"收敛"指默认入口与视图职责，兼容层见 §5。
2. `adminNav.test.ts` 与 label/meta.title 双向校验、main.ts redirect 行为必须在 t4/t5 以测试锁定后改动（test-first RED→GREEN）。
3. t2 诊断 §2.1/§2.2 的路径笔误（`oa4rust/frontend/desktop/src/...`）留后续轮次修正为 `oa4rust/frontend/apps/desktop/src/main.ts` 与 `oa4rust/frontend/apps/desktop/src/components/admin/adminNav.ts`；本轮 in-scope 仅本蓝图，不越界改 t2。
4. 真浏览器走查遵守发布纪律：真实测试服地址从环境变量/`.local.keys` 注入，台账与本文只写占位符。
5. 门面方法名（如 `getTodaySummary()`）为蓝图建议语义，落地签名以 backend-architect 五门面契约为准，需 t4 前对齐确认。
6. 后续每一轮若独立评审给出 findings，按 findings 修正本蓝图的对应页面契约或导航树，保持五领域与四角色心智不变。

## 九、变更文件

- 新增：`oa4rust/docs/ops/oa4rust-ia-t3-target-ia-blueprint.md`（本文件，CAS expectedRevision=`absent`）。
