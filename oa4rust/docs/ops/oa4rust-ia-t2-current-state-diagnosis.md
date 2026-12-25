# oa4rust IA 100 轮重构 — t2 现状诊断（角色×场景×任务）

> 团队：oa4rust-ia-100rounds（专用序列，与旧 opt1000 系列 R658 台账不同）。
> 基线锚点：基线 HEAD 2555327e09c492abc36d03ed0ad900d0d094be44；开工台账 `docs/ops/oa4rust-ia-100rounds-baseline.md`（CAS revision `53f57e9fe4c1924044177e88144ad28c7997db5735c00fc5b32693319d84ae89`）；专用分支 `ia-business-rebuild-100r`。
> 文档状态：现行（2026-12-23 复核，仍可作现状参考）；基线 HEAD 为诊断时快照，后续以 t3 蓝图与现行代码为准。
> 本诊断只描述现状与问题，不提出最终 IA 方案；方案由 t3 蓝图承接。所有证据来自 OPS 工具读取源码、路由、菜单、页面与既有审计文档，不写真实域名/IP/凭据。

## 一、目的与判据

本轮把“系统有什么页面”还原成“谁在什么场景下要完成什么任务”。诊断目标：

1. 说明 86 条路由、6 组 58 项管理菜单、移动 19 页 5 tab 的杂糅根因；
2. 定义普通员工、主管、管理员、IT 运维四类角色及其高频任务场景；
3. 形成痛点地图和可验证成功判据，供 t3 蓝图按用户任务聚类，而不是按后端 crate 分组；
4. 显式回应 captain 前置情报的五条证据，并把后端五个任务领域边界映射到用户任务视角。

判据：每条痛点必须有源码/审计证据；每个建议方向都必须能落到“角色 + 场景 + 任务”，且不要求破坏旧 URL 与既有契约。

## 二、第一手结构证据

### 2.1 路由层：86 条路由的平铺

`oa4rust/frontend/apps/desktop/src/main.ts` 中 path 定义/redirect 共 139 行，实质路由约 86 条：

- 员工区约 15 条：`/dashboard`、`/org`、`/directory`、`/process/work`、`/process/task-center`、`/im`、`/personal`、`/settings`、`/calendar`、`/file`、`/bbs`、`/meeting`、`/attendance`、`/recycle`、`/bam`、`/note`、`/search` 等；
- `/app/admin` 下 58 条：组织权限（role/three-member/appinfo）、内容管理（document/category/hotpic/template/collect/form/view/fileinfo 及 cms-* 系列）、流程管理（process-designer/form-designer/process-task-center/process-manager 及 process-form-designer/process-dict-designer/process-script-designer/process-xform/process-application）、查询中心（query 及 query-statement-designer/query-table-designer/query-view-designer/query-stat-designer/query-importer-designer/find-designer 等）、门户管理（portal 及 portal-*-designer）、系统运维（program/server/log-viewer/jpush/config-designer/deployment/control-panel/design-center/common/pdf-viewer）。

路由层已存在旧 URL 兼容：大量 `{ path: 'X', redirect: '/app/admin/X' }` 以及 `{ path: '/:pathMatch(.*)*', redirect: '/login' }` 兜底。IA 重构必须保留这些 redirect 与既有契约，新增任务视角路由只做“入口收敛”，不删除旧路径。

### 2.2 菜单层：6 组 58 项的“技术结构即菜单”

`oa4rust/frontend/apps/desktop/src/adminNav.ts` 六组 58 项，注释自述 R298，label 与 meta.title 由 `adminNav.test.ts` 双向校验：

| 分组 | 项数 | 典型条目 | 用户感知问题 |
|---|---:|---|---|
| 组织与权限 | 3 | role / three-member / appinfo | 与员工通讯录割裂，身份/授权/组织散落 |
| 内容管理 | 17 | document / category / hotpic / template / collect / form / view / fileinfo + cms-column/cms-index/cms-dict-designer/cms-form-designer/cms-view-designer/cms-script-designer/cms-xform/cms-module | 同一内容对象的 CRUD 被拆成 9 个平级页（R340 审计） |
| 流程管理 | 10 | process-designer / form-designer / process-task-center / process-manager + 5 个 process-*-designer/xform/application | “我要审批”与“我要设计流程”混在一个菜单 |
| 查询中心 | 12 | query / queryview / query-query / query-explorer / query-manager-deep / query-designer + SQL 语句设计器/表格/视图/统计/导入/查找设计器 | 数据库建模工具内部功能直接摊给普通用户；R342 审计发现 QueryManagerDeep 63 个写端点分 11 组 |
| 门户管理 | 6 | portal + 5 个 portal-*-designer | 面向运营的页面搭建与面向开发的脚本/控件设计器并列 |
| 系统运维 | 10 | control-panel / design-center / program / server / config-designer / deployment / log-viewer / jpush / pdf-viewer / common | ControlPanel 混设计器中心和最近应用，设计态与运行态混杂 |

菜单名沿用实现模块名（query-*-designer、cms-*-designer），说明后端 crate/前端模块的技术边界直接泄漏成用户信息架构。

### 2.3 页面层：职责混杂与巨型页面

- `Dashboard.vue`（约 470 行）同屏塞入欢迎栏、统计卡、快捷入口、待办、日程、公告，任何人进来都看到所有角色的信息；
- `ProcessWork.vue`（约 3258 行）集中承载流程任务、表单、流转与动作，单页承担列表/详情/执行多个职责；
- `QueryManager.vue` 顶部暴露 4 个调试按钮，开发态工具泄漏进业务态；
- `ControlPanelApp.vue` 混合“设计器中心”和“最近应用”两种任务；
- R316 深度功能审计指出 BAM 周期明细、通知已读、工作流已办、日程新建、搜索均存在“功能存在但未闭环”问题，Playwright headless 非物理真机验证需继续补真浏览器走查。

### 2.4 API 调用热点（ops_grep 口径）

`oa4rust/frontend/apps/desktop/src/views` 下 OPS grep 命中数（近似调用密度）：ProcessWork.vue 786、OrgViewer.vue 397、ProgramCenterApp.vue 350、FileManager.vue 236、CmsIndexApp.vue 233、AttendanceApp.vue 230、ProcessManagerApp.vue 225、ProcessTaskCenterApp.vue 188、QueryViewApp.vue 173、BBSForum.vue 159、Personal.vue 143、MeetingApp.vue 131。captain 情报补充：FileManager 236、CmsIndexApp 232、AttendanceApp 229、BBSForum 159、MeetingApp 131、OrgDirectoryApp 约 130、IMChat 82。

热点说明：视图层直接调用 `@oa4rust/sdk` 的具体 api 字面路径；`oa4rust/frontend/packages/apis/src/index.ts:10` 自述“桌面端视图实际直接经 @oa4rust/sdk 的 api 调字面路径，本包当前无视图消费方”——业务 API 门面空置，是前后端解耦的天然切入点。

### 2.5 移动端现状

`oa4rust/frontend/h5/src/pages.json` 共 19 页：index / message / chat / process/list / process/start / attendance / doc / contacts / meeting / calendar / bbs/list / bbs/topic / bbs/new / collect / browse / search / recycle / mine / login；tabBar 5 个：工作台 / 消息 / 审批 / 考勤 / 我的。开发文档 `docs/mobile-frontend-development.md` 明确“与桌面端 6+15+58 菜单对齐，路由路径基本一致”，即移动端复制桌面端技术划分而非按移动场景重组。19 页中审批被拆成列表/发起两个页，BBS 被拆成列表/主题/发帖三页，桌面端的“查询中心/设计器”在移动端缺位——两端信息架构不一致但契约耦合。

## 三、显式回应 captain 五条前端证据

1. **API 门面空置**：确认 `frontend/packages/apis/src/index.ts:10` 自述，视图直连 SDK 字面路径；领域门面缺失导致每个页面各自拼装多个 crate 的 endpoint，是“后端 96 crate 几乎 1:1 映射前端菜单”的前端侧成因。t3 蓝图须把领域门面（而非 crate 列表）作为前后端解耦落点。
2. **86 路由与 58 管理菜单**：main.ts 约 86 条路由、/app/admin 下 58 条；adminNav 六组 58 项。“查询中心”12 条把 SQL 语句设计器/表格/视图/统计/导入/查找设计器摊给普通用户；“内容管理”17 条把同一对象 CRUD 拆成 9 个平级页。t3 须按任务聚类收敛，禁止按 crate 名平铺菜单。
3. **巨型混杂页面**：Dashboard 470 行同屏统计/快捷/待办/日程/公告；ProcessWork 3258 行；QueryManager 顶部 4 个调试按钮；ControlPanel 混设计器中心+最近应用。t3 应按“列表→详情→动作”拆职责，把开发态工具移入受控入口。
4. **API 调用热点**：FileManager 236、CmsIndexApp 232、AttendanceApp 229、BBSForum 159、MeetingApp 131、OrgDirectoryApp 约130、IMChat 82 与 OPS grep 实测一致；热点集中在跨领域拼装页面，佐证需要领域门面聚合。
5. **96 crate 1:1 映射前端菜单**：后端 96 crate 与 create_app 平铺挂载，路由热点 processplatform surface 948 / cms 480 / program_center 346 / attendance 233（backend-architect 核实），技术结构直接泄漏成用户信息架构，是 IA 重构核心病灶。t3 菜单必须以用户任务领域命名，不暴露 crate。

## 四、显式回应后端五领域情报（映射为用户任务）

后端建议的五个服务边界，按用户任务视角翻译如下；t3 蓝图应让 IA 菜单板块与这五域形成清晰映射：

| 用户任务领域（面向角色） | 对应领域门面（后端） | 现有碎片入口 | 聚合后的用户任务 |
|---|---|---|---|
| 我的工作台 | WorkbenchService | Dashboard 混杂卡片、通知、待办、日程、ControlPanel 最近应用 | 一屏看到“与我相关”的待办/待阅/我发起/通知摘要，按角色裁剪 |
| 审批与任务 | ApprovalTaskService | ProcessWork(3258 行)、ProcessTaskCenter、process-form/dict/script-designer、service-invoke-designer | 列表→详情→表单附件→流转→动作在同一任务上下文完成；设计态入口单独收起 |
| 组织与人员 | OrgPersonService | directory / org / role / three-member / appinfo / OrgViewer(397) | 部门树 + 人员 + 身份 + 授权 + 搜索，用 `?view=directory|orgchart|detail` 收敛平级页 |
| 内容中心 | ContentCenterService | document / category / hotpic / template / collect / form / view / fileinfo + 9 个 cms-* 平级页 + FileManager(236) | 按“内容对象”组织：文档/栏目/模板/站点 + 文件目录，消除 9 个平级 CRUD 页 |
| 系统管理 | SystemAdminService | program/server/config-designer/deployment/log-viewer/jpush/common/control-panel/design-center | 字典/配置/日志/缓存/推送/程序中心只读概览 + 受控操作；设计态默认隐藏 |

这五域是“任务领域”，不是 crate 分组；命名面向用户，服务/门面是解耦落点。旧 URL 与既有契约保留，redirect 作为兼容层。

## 五、四类角色 × 场景 × 任务与痛点地图

### 5.1 普通员工

- 高频场景：早上打开工作台看到今天要做什么；处理审批；查同事与通讯录；打卡/请假；查文件与公告；移动端快速处理。
- 任务与痛点：
  - “我今天要处理哪些审批” → 待办散在 Dashboard、ProcessWork、ProcessTaskCenter，入口不唯一；
  - “我要找到某位同事/部门” → directory、org、OrgViewer、role 多入口，缺少统一组织人员视图；
  - “我要打卡/查考勤” → AttendanceApp(230) 与移动 attendance tab 契约不一致；
  - “我要看通知/日程/公告” → Dashboard 同屏堆叠，无法按角色裁剪；
  - “移动端处理审批” → 19 页中 process/list 与 process/start 分离，任务上下文割裂。

### 5.2 主管（部门负责人 / 流程审批人）

- 高频场景：审批团队提交；查看团队考勤与绩效；查看部门内容/门户；处理待阅。
- 任务与痛点：
  - “批量审批与查看流转历史” → ProcessWork 单页 3258 行，列表/详情/动作混杂；
  - “查团队出勤异常” → 考勤、BAM、通知三处数据不聚合；
  - “审核内容/门户变更” → 内容管理 17 项与门户 6 项按对象类型分页，主管需跨页拼装；
  - “待阅与已办” → R316 指出工作流已办/通知已读未闭环。

### 5.3 管理员（业务管理员 / 内容运营 / 流程设计者）

- 高频场景：配置组织权限；维护内容与栏目；设计流程与表单；搭建门户；维护查询/统计。
- 任务与痛点：
  - “维护内容对象” → 9 个平级 CRUD 页（R340 审计同构），无对象级聚合；
  - “设计流程/表单/脚本/xform” → 流程管理 10 项把设计态与业务态并列；
  - “配置查询与统计” → 查询中心 12 项含 SQL 设计器等开发态工具，普通管理员误入；QueryManagerDeep 63 写端点（R342）暴露过深；
  - “搭建门户” → portal 6 项脚本/控件设计器与页面搭建混列；
  - “给角色授权” → role/three-member/appinfo 与员工通讯录割裂。

### 5.4 IT / 运维

- 高频场景：看服务状态与日志；部署与配置；缓存/推送/程序中心；系统监控。
- 任务与痛点：
  - “查看日志/缓存/部署状态” → log-viewer / deployment / program / server 散落系统运维 10 项；
  - “配置与推送” → config-designer / jpush / common 平铺；
  - “设计器中心与最近应用” → ControlPanel 把开发态入口混入运维首页；
  - “后端 96 crate 对应前端菜单” → 运维菜单成为技术清单，缺少“运行态概览 + 受控操作”视角。

## 六、可验证成功判据（供 t3 蓝图承诺、后续轮次验收）

1. 菜单从“6 组 58 项技术清单”收敛为“五用户任务领域 + 少量设计/运维受控子入口”，普通员工默认视图不出现 query-*-designer / cms-*-designer 等技术命名；
2. Dashboard 按角色裁剪：员工、主管、管理员、IT 首屏任务不同，不再同屏堆叠全部卡片；
3. ProcessWork 类巨型页按“列表→详情→动作”拆分，审批任务在同一上下文完成；
4. 9 个同构 CRUD 页收敛为对象级内容中心入口；查询中心 12 项中的开发态设计器移入受控入口；
5. 移动端 19 页 5 tab 与桌面端五任务领域对齐，审批列表/发起不再割裂；
6. 旧 URL redirect 与既有 API 契约零破坏：t1 基线 HEAD 上的 adminNav.test.ts 双向校验与 redirect 行为在后续轮次保持通过/等价；
7. 五个领域门面（Workbench / ApprovalTask / OrgPerson / ContentCenter / SystemAdmin）成为视图调用 entry，视图不再直连 SDK 字面路径；门面以兼容方式包裹既有 API，不要求后端 96 crate 重命名。

## 七、风险与边界

- 诊断不承诺删除任何既有路由；“收敛”指入口与默认视图，旧路径通过 redirect 继续可用；
- 涉及`@oa4rust/sdk` 字面路径的调用改造必须保持请求/响应形状不变；
- 真浏览器走查需遵守发布纪律：真实测试服地址只从 `.local.keys`/环境变量读取，台账与文档只写占位符；
- 本诊断是 t3 蓝图输入，最终 IA 决策以 t3 文档与后续独立评审为准。

## 八、变更文件

- 新增：`oa4rust/docs/ops/oa4rust-ia-t2-current-state-diagnosis.md`（本文件，CAS expectedRevision=`absent`）。
