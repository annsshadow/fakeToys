# oa4rust 三端多轮重构方案（审计成稿）

- 文档类型：审计汇总与重构路线图（本轮只成稿，不改代码、不提交 git）
- 适用对象：PC Vue3（oa4rust/frontend/apps/desktop）、uni-app 移动端（oa4rust/mobile）、后端（oa4rust/backend）
- 证据口径：以 t1-t6 六份当前代码审计产出为准，逐条保留 file:line；不采信记忆库中“双前端重构已 PASS 89/100”的结论，因为用户反馈核心页仍粗糙、缺板块、难用，且当前代码与真实点击链路存在多处阻断/高风险证据。
- 证据快照：2026-12-07。实施前如代码已变化，需按同一 file:line 复核后再动工。
- 范围：PC 实有 96 个 .vue（t1 全量覆盖）、移动端 pages.json 注册 19 页（t5 逐页覆盖）、后端约 80 crate 链式 merge（oa4rust/backend/src/lib.rs:94-197）。

## 0. 结论摘要

当前系统的主要矛盾不是“视觉不好看”单点问题，而是四层错位叠加：

1. 数据契约与 UI 展示脱节：排序字段、状态枚举、详情域、列表域、人员范围、日志字段等未按真实 API 契约消费。
2. 领域端点缺失与旧路径堆积：前端五领域门面与后端竖切三层前缀错位，文件/日志/审核/负责人等能力没有稳定聚合门面。
3. 新旧页面未收敛：通讯录三视图、文件三视图、日志双入口、我发起的双挂载、设计器多入口并存，用户与第三方都无法判断唯一入口。
4. 契约测试偏静态与粒度失衡：大量测试锁定字面锚点，却没有覆盖提交后失效、真实上传、二次确认、跨端可达、权限服务端校验等行为与业务正确性。

因此重构顺序必须是：先修阻断业务闭环与审计守护红线，再做菜单路由收敛，再做领域门面与后端兼容层，最后做视觉与全量页面一致性。直接先改样式或先删旧路径，都会放大风险。

## 1. 问题清单与根因（按严重度排序）

严重度定义：
- Blocker：核心业务链路不可用、数据造假或删除后破坏第三方审计消费，必须在后续实施第一轮前置处理。
- High：核心页面语义错误、关键流程断点、跨端能力缺失或管理侧信息架构明显混乱。
- Medium：局部体验、可维护性、冗余入口、兼容性或性能问题。
- Low：设计令牌、文案、响应式、样式一致性等交付品质问题。

### 1.1 Blocker

| 编号 | 问题 | 证据 | 根因 | 影响 |
|---|---|---|---|---|
| B1 | 内容文件页上传是假闭环，只传 name 与 folderId，无文件二进制/FormData，提示成功但服务器无文件 | oa4rust/frontend/apps/desktop/src/views/ContentFilesView.vue:58-69、:63 | 领域端点缺失，UI 先于 API 契约实现；契约未覆盖真实上传字节 | 用户丢失文件，业务数据失真；移动端 doc.vue 与 PC FileManager 已有真实实现，PC 内容页反而退化 |
| B2 | 待办→详情→审批提交→返回列表不刷新，待办不消失、计数不减、已办显示异常 | oa4rust/frontend/apps/desktop/src/views/ApprovalTaskDetail.vue:168-169；ApprovalTodo.vue:69；WorkbenchTodo.vue:68、:79；移动端 oa4rust/mobile/src/pages/process/process.vue:279 已正确 loadFirst() | 提交后只失效 [r5,approval,detail,id]，未失效 [r4,approval,todo] 与 [r14,workbench,todo] | 审批闭环不可用，用户重复审批；PC 落后于移动端 |
| B3 | 内容审核列表来自 document 域，详情走 article 域，字段 categoryId/authorId/createTime 与 category/editor/updateTime 不一致，详情可能 404 或显示破折号；通过/退回实为发布/撤销发布 | ContentReviewView.vue:10-12、:39、:143、:11、:86；ContentDetailView.vue:21、:61-63；oa4rust/frontend/packages/apis/src/domainFacades.ts:88 | 审核对象没有稳定领域模型，列表/详情/动作分别消费不同后端对象；审核语义与发布语义混淆 | 内容审核不可信，审核动作与状态无法回溯 |
| B4 | 若重构直接删除或改名 /api/log/list，将破坏第三方独立审计系统与 MCP 工具调用链 | oa4rust/frontend/apps/desktop/src/views/R55.logViewer.contract.test.ts:103-113、:131-141；oa4rust/backend/crates/cms_assemble_control/src/routes.rs:462-467；oa4rust/backend/crates/mcp_server/src/generated_routes.rs:5747、:5787；oa4rust/backend/scripts/gen_mcp_tools.py:6-26 | 无独立 audit crate，第三方通过 OpenAPI + MCP generated_routes 消费契约；缺乏删除红线门禁 | 第三方审计能力不可用，属于目标级保护失败 |

### 1.2 High

| 编号 | 问题 | 证据 | 根因 | 影响 |
|---|---|---|---|---|
| H1 | 我的待办默认按 dueTime 排序，但端点无真实 dueTime 列，排序恒空；详情固定跳 /app/approval/detail/:id，与聚合待审批/待阅/抄送声明不匹配；仅取 20 条无分页 | WorkbenchTodo.vue:7、:32、:63、:72、:95、:68 | 数据/UI 契约脱节，聚合来源未建模 | 待办排序错误、非审批类跳错配，量大时看不到全量 |
| H2 | 我的团队调用 listUsers() 全量名册当“我的团队”，无主管/部门过滤；部门显示 unitId 原值；出勤异常为静态占位 | MyTeamView.vue:8、:26、:32-35、:56 | 缺少 team/member/attendance 领域端点，前端自造语义 | 用户看到错误团队数据，管理判断失真 |
| H3 | 通讯录三视图并存：/app/directory 旧页有假部门列表和 7 个 tab，/app/org/directory 真页三栏无响应式且部门搜索与姓名搜索互斥，人员详情双轨 query 与深链 | OrgDirectoryApp.vue:46、:123、:136-140；OrgDirectoryView.vue:54、:123-124、:145-147、:157、:162；PersonDetailView.vue:59-83；main.ts:59-63、:179-195 | 新旧页未收敛，详情路由未统一 | 用户不知道去哪里找人，移动端与 PC 结构不一致 |
| H4 | 内容审核只认 status draft/空串，其他状态直接空列表；栏目/提交人显示原始 ID；审核动作无二次确认与意见，一点即发布/撤销；固定 50 条无分页 | ContentReviewView.vue:49、:71-91、:139-140、:154、:156-157；R15.contentReview.contract.test.ts:108 | 状态机与审核模型缺失，契约只锁条数不锁交互 | 审核不可审计，误操作不可逆 |
| H5 | 文件主列表 1519 行，用户文件/可清理/共享/回收四栏并列，测试性“新建可清理文件”暴露给真实用户，CRUD 跨 assemble/control 与 core/entity 多套路径；分享为空实现 | FileManager.vue:17、:22-118、:81、:443、:801、:913、:930、:1019、:1050、:935 | 页面承担探针/用户工具双重职责，后端文件资源未统一 | 维护成本高，用户误用测试入口，文件路径契约脆弱 |
| H6 | PC 双导航重叠：员工侧五域 pcPrimaryNav.ts 与管理侧 6 组 52 项 adminNav.ts 同时存在，58 个子路由中 6 项被裁剪；日志审计双入口命名不一 | pcPrimaryNav.ts:12-18、:64-113；adminNav.ts:20-107，注释 :4-5；main.ts:287-636；adminNav.test.ts:51、:85-91；pcPrimaryNav.ts:109→main.ts:243-245 vs adminNav.ts:102 | 菜单不是单一信息架构源，管理端路由全量但侧栏手工裁剪 | 菜单重复、深处功能不可发现、用户认知负担高 |
| H7 | 后端路径碎片化：file 域拆到 4+ 裸前缀，裸 GET /api/file/{id} 被 cms 占用；general_assemble_control 99 条双动词，organization 113+，cms article/column 多套前缀 | file_assemble_control/routes.rs:266-267；general_assemble_control/routes.rs:17-20；cms_core_entity/src/lib.rs:885-887、:890-945 | 缺少领域聚合门面，历史端点直接暴露给 UI | 前端换端点困难，第三方工具名与路径耦合 |
| H8 | 日志/审计能力分散在 cms、console、attendance 三处，无独立 audit crate；菜单“日志与审计”仅暴露 /api/log/list | cms/routes.rs:462-467、:696-698；console/routes.rs:20；attendance/routes.rs:31；pcPrimaryNav.ts:109；index.ts:404-406 | 审计是目标级保护概念而非独立子系统，能力散落 | 二级菜单冗余、分类不清，第三方只能靠 OpenAPI/MCP 消费 |
| H9 | 移动端内容审核完全缺失，apis 注册表中无 contentCenter 门面；我的团队完全缺失；tabBar 无团队/审核/独立文件页 | t5：pages.json:3-21、:28-40；MyTeamView.vue:5-35；services/index.ts:631-651 | 跨端能力未统一建模，移动端只搬运部分页面 | 外勤场景无法完成审核与团队管理 |
| H10 | 移动端外勤打卡 URL 字面含空格；登录页无验证码 UI 但 authApi.captcha 已存在 | mobile/services/index.ts:286、:37；login.vue:62-70 | 客户端请求拼接与登录流程未做契约校验 | 打卡请求失败，验证码能力不可用 |
| H11 | 管理端仅前端守卫，catch-all 重定向 login，后端/路由权限未形成闭环 | main.ts:710、:714-726 | 权限只做展示层控制 | 越权可见/可直达风险，审计链不完整 |
| H12 | LogViewer 存在遗留变量无定义风险，且日志查看器直连 api.get('/api/log/list')，菜单别名与页头语义需保持严格兼容 | LogViewerApp.vue:109-120；R507.borderColorFix.contract.test.ts；R23.logViewerSections.contract.test.ts:41-87、:94；R55:103-168 | 静态契约锁字面但运行时变量未完全治理；审计守护需冻结端点 | 日志页可能出现运行时错误，修复时易破坏第三方契约 |

### 1.3 Medium

| 编号 | 问题 | 证据 | 根因 | 影响 |
|---|---|---|---|---|
| M1 | StartedWorkView 双挂载 /app/workbench/started 与 /app/approval/started | main.ts:137-141、:161-165 | 历史入口保留但无 canonical 决策 | 缓存键与页面状态分裂 |
| M2 | 设计器中心多入口，6 个子页 redirect 到 /app/admin/*；⌘K 快捷键三处冲突；命令索引平铺无分组 | pcPrimaryNav.ts:117-133；main.ts:257-285；globalSearchShortcut.ts:12-21；main.ts:409-413 | 入口层未做权限与场景分层 | 高级功能干扰普通用户，快捷键不可预测 |
| M3 | 多层重定向链、label 漂移、跨端 tabBar 不一致 | main.ts:643-701；R49.pcLabels.contract.test.ts:33-35；pcPrimaryNav.ts 与 mobile pages.json:28-40 | 路由治理缺少定期收敛 | 深链脆弱，测试维护成本高 |
| M4 | 内容文件页无分页/删除/下载/预览，筛选仅客户端；FileManager 内含约 500 行探针区 | ContentFilesView.vue:40-46、:58-69；FileManager.vue:267-620 | 用户页与探针页混杂 | 文件体验不完整，页面体积大 |
| M5 | 回收站存在三套删除路径；探针 API 泛滥；分享空实现 | file_assemble_control/routes.rs:184、:192、:252；FileManager.vue:433、:935；RecycleApp.vue:175；mobile/services/index.ts:511 | 资源模型与动作语义未统一 | 行为不一致，难以回归 |
| M6 | 日志无导出；审核/删除等操作无二次确认；内容详情返回错误列表 | LogViewerApp.vue:14、:91-97；ContentReviewView.vue:71-91；ContentDetailView.vue:75 | 交互契约只验证静态结构，不验证操作后果 | 审计取证不便，误操作风险 |
| M7 | 移动端审批筛选、通讯录部门树缺失，局部触控目标不足 44px | t5：bbs.vue:130-136；process.vue:315-318、:473-479；App.vue:208-211 | 全局令牌有规范，局部未逐页落实 | 外勤操作效率低 |
| M8 | 注册不等于挂载历史缺陷，generated_tests 与 generated_routes 体量大 | backend/tests/mount_coverage_guard.rs:4-21；generated_tests.rs:201-236、:5133-5146；mcp_server/src/generated_routes.rs:33243、:34308、:34316 | 后端模块注册与 HTTP 挂载未统一校验 | 新端点可能“写了不生效” |

### 1.4 Low

| 编号 | 问题 | 证据 | 根因 | 影响 |
|---|---|---|---|---|
| L1 | 51 个页面使用 modern 版式、61 页硬编码色、24 页内联 style，与 o2-design.css 令牌不一致 | o2-design.css:9、:14-15；t1 全量统计 | 设计系统落地晚于页面建设 | 视觉不统一，响应式差 |
| L2 | 硬编码色与令牌冲突：#4f46e5 品牌色被 #4c8bf5 等覆盖；padding 20px 与 --spacing-page 32px 冲突；radius 10px 与 --radius-card 16px 冲突 | WorkbenchTodo.vue:113-121；ContentReviewView.vue:173-175；MyTeamView.vue:70、:74；o2-design.css:9、:14-15 | 同类问题重复手工修 | 视觉粗糙感持续复现 |
| L3 | 通讯录三栏无响应式断点；部门树 tab 只隐藏详情不是真架构视图 | OrgDirectoryView.vue:54、:162 | 组件语义与视觉表现不一致 | 小屏不可用，tab 名不实 |
| L4 | 出勤异常、部门名称等静态/原始值展示 | MyTeamView.vue:26、:32-35；ContentReviewView.vue:139-140 | 缺少显示名解析层 | 页面显得 unfinished |

### 1.5 根因归类

| 根因 | 描述 | 对应问题 |
|---|---|---|
| R1 数据/UI 契约脱节 | 页面字段、排序、状态、详情来源与后端真契约不一致 | B1-B3、H1-H4、L4 |
| R2 领域端点缺失 | 团队、审核、文件、审计只读等没有稳定门面，前端直连或猜实现 | B1、B4、H2、H5、H7、H8 |
| R3 新旧页未收敛 | 旧页与新页并存，双入口、双轨详情、多挂载 | H3、H5、H6、M1-M3 |
| R4 契约轻交互安全 | 测试锁字面与锚点，不锁提交后刷新、确认、权限、真实字节 | B2、H4、H11、M6 |
| R5 断言粒度失衡 | 一部分断言过细导致重构困难，一部分关键行为无断言 | B4、H12、M8、L1-L3 |

## 2. 菜单/路由/模块分类重构建议

### 2.1 总体原则

1. 单一信息架构源：员工侧以 pcPrimaryNav.ts 为唯一权威，管理侧以 adminNav.ts 为唯一权威；两者不得互相重复展示同一功能。
2. 旧路径永久兼容，新增 canonical 路径默认一层 redirect；不直接删除 URL、不直接改 route name。
3. 菜单标签与 meta.title 同源；R49.pcLabels.contract.test.ts:42-49、:55-65 锁定的九项 label 与零路由变更在菜单收敛期不得破坏。
4. 日志与审计保持单一入口：/app/admin/logs 为 canonical，/app/admin/audit/logs 作为只读别名；admin 侧 log-viewer 项隐藏或折叠，但保留路由与别名。
5. 设计器中心保持受控入口，不进入普通员工五域；6 个子页 redirect 保留一层。
6. 移动端 tabBar 与 PC 一级域对齐到 5 项：工作台、审批、通讯录、内容/文件、我的；团队与审核作为二级入口补齐，不盲目扩 tab 到 7 项。

### 2.2 员工侧旧→新映射

| 旧菜单/路径 | 新菜单/路径 | 处理 | 兼容策略 |
|---|---|---|---|
| 我的工作台/今日概览 /app/workbench/today | 工作台/概览 /app/workbench/today | 保留 | name 不变 |
| 我的待办 /app/workbench/todo | 工作台/我的待办 /app/workbench/todo | 保留，修内容 | 缓存键 [r14,workbench,todo] 不变 |
| 我发起的 /app/workbench/started | 审批任务/我发起的 /app/approval/started | 设为 canonical | /app/workbench/started 一层 redirect；消除双挂载 |
| 消息 /app/workbench/messages | 工作台/消息 /app/workbench/messages | 保留 | 无 |
| 待我审批/已办/我发起/抄送我 /app/approval/* | 审批任务同名二级项 | 保留 | 详情 /app/approval/detail/:id 保留，按 source 解析目标 |
| 组织通讯录 /app/org/directory | 组织人员/人员目录 /app/org/directory | 保留为真页 | /app/directory 旧页一层 redirect 到真页；旧假部门和 7 tab 删除前先隐藏 |
| 人员档案 /app/org/person/:id | 组织人员/人员档案 /app/org/person/:id | 唯一详情深链 | 取消 query?view=detail&person 双轨 |
| 我的团队 /app/org/team | 组织人员/我的团队 /app/org/team | 保留，补真实数据 | 移动端新增对应入口 |
| 内容中心/文档/频道/内容审核/文件空间 | 内容文件/文档、频道、内容审核、文件空间 | 保留路径，统一二级命名 | review 与 files 优先修真闭环 |
| 文件管理 /app/file | 内容文件/文件空间 /app/content/files | 用户能力收敛到 /app/content/files | /app/file 一层 redirect；测试性可清理入口迁到管理端或隐藏 |
| 系统管理/运行概览 /app/admin/operations | 系统运维与审计/运行概览 | 保留 | 入口经 WorkbenchToday.vue:135 可达，保持不变 |
| 系统管理/日志与审计 /app/admin/logs | 系统运维与审计/日志与审计 | 唯一入口 | /app/admin/audit/logs 只读别名；adminNav 原 log-viewer 路由保留 |
| 系统管理/通知与推送 /app/admin/notifications→jpush | 系统运维与审计/通知与推送 | 保留 alias | 一层 redirect 保留 |
| 系统管理/程序与部署 /app/admin/programs | 系统运维与审计/程序与部署 | 保留 | 无 |
| 设计器中心 /app/studio + 6 子页 | 高级工具/设计器中心 | 受控入口 | 6 子页 redirect 保持一层 |

### 2.3 管理侧六组映射

| 旧组 | 新组 | 主要变化 | 兼容 |
|---|---|---|---|
| 组织与权限 adminNav.ts:20-28 | 组织与权限 | role/three-member/appinfo 保留 | 路由名不变 |
| 内容管理 adminNav.ts:29-50 | 内容资产与表单 | 16 项按“文档资产/栏目模板/表单设计器”三段折叠 | 原路径保留；fileinfo 归入内容资产，不改 URL |
| 流程管理 adminNav.ts:51-64 | 流程与表单 | 8 项保留 | 与内容表单设计器交叉项通过菜单分组解决，不改路由 |
| 查询中心 adminNav.ts:65-80 | 查询与报表 | 10 项保留 | 查询导入设计器等 PRUNED 项不直接删路由 |
| 门户管理 adminNav.ts:81-91 | 门户与集成 | 5 项保留 | 无 |
| 系统运维 adminNav.ts:92-107 | 系统运维与审计 | control-panel/design-center/program/server/config-designer/deployment/log-viewer/jpush/pdf-viewer/common | log-viewer 与员工侧日志入口合并为一项，路由保留 |
| 6 项 PRUNED（adminNav.test.ts:51） | 高级工具/设计器折叠区 | find-designer/cms-module/query-importer-designer/service-invoke-designer/process-script-designer/portal-script-designer | 不删除路由；通过显式“高级工具”进入 |

### 2.4 路由兼容策略

1. 所有旧 URL 至少保留一个发布周期；用户侧旧页改为一层 redirect 到 canonical，管理侧旧路由保持可访问。
2. redirect 只允许一层，禁止 main.ts:643-701 那类多层链继续扩散。
3. route name 与 query 参数形状冻结；详情页统一 id 路径参数，旧 query 形式读取一次后 redirect。
4. 菜单 label 改动必须同步 main.ts meta.title 与 R49 契约；契约未更新前不改 label 字面。
5. 移动端 tabs 与 PC 一级域做语义对齐，但不要求路径一一相同；内容审核与我的团队使用二级入口。

## 3. 核心五页及其他逐页内容与交互优化方案

### 3.1 核心五页

| 页面 | 当前问题 | 优化方案 | 验收要点 |
|---|---|---|---|
| 我的待办 WorkbenchTodo.vue | dueTime 假排序、聚合详情跳错配、20 条无分页、硬编码样式 | 后端补真实 dueAt/source/status 字段；按 source 路由到审批/待阅/抄送详情；服务端分页、排序、状态筛选；空/错/加载三态；统一 o2-design.css 令牌；提交后失效 [r14,workbench,todo] | 真实 dueAt 排序正确；三类来源分别跳对；翻页与筛选可用；审批后计数-1且列表消失 |
| 我的团队 MyTeamView.vue | 全量用户当团队、unitId 原值、静态出勤、无搜索分页 | 新增 team/member/attendance 门面；按主管/部门过滤；部门显示 name，保留 id 仅作 key；出勤异常来自真实数据；搜索+部门筛选+分页；空态说明“暂无团队成员” | 成员范围与组织架构一致；切换部门可查；无静态假数据；样式令牌一致 |
| 通讯录 OrgDirectoryView/OrgDirectoryApp/PersonDetailView | 三视图重名、旧页假部门、7 tab、部门与姓名互斥、详情双轨、无响应式 | /app/org/directory 为唯一真页；旧 /app/directory redirect；部门树 tab 改为真架构视图；部门筛选与姓名搜索可组合；详情统一 /app/org/person/:id；三栏在窄屏折叠为抽屉；删除假部门与直连 api | 任何入口搜索路径一致；深链唯一；手机窄屏可用；无假部门 |
| 内容审核 ContentReviewView.vue | 状态过滤只认 draft、原始 ID、无审核意见与确认、通过/退回语义错配、50 条固定 | 建立审核领域模型与状态机；列表/详情/动作同 id 同域；显示栏目名/提交人名；通过/退回需必填意见+二次确认；发布与审核动作拆分命名；服务端分页和状态筛选；审计日志写入 x_cms_log | 所有状态可筛选；审核后列表状态更新；意见可追溯；无误点发布 |
| 文件 FileManager/ContentFiles/FileInfo | 三页职责重叠、假上传、测试入口暴露、路径分裂、分享空、无分页/预览/下载 | /app/content/files 为用户文件唯一页；真实二进制上传；统一资源门面；文件夹树/列表/上传/预览/下载/删除/恢复/分享闭环；测试可清理入口迁到管理端；/app/file redirect；FileInfo 保留管理分类 | 上传后服务器可见且可下载；所有动作同对象；无测试入口；跨端一致 |

### 3.2 其他页面与全量页面分层

PC 96 个 .vue 与移动端 19 页全部进入“逐页改造登记册”，字段固定为：页面路径、一级域、真实数据来源、交互动作、状态机、缓存键、权限、跨端等价、设计令牌、契约测试、回归脚本、负责人、验收人。按优先级分层：

| 页面族群 | 代表页面/证据 | 优化方向 |
|---|---|---|
| 工作台与审批 | WorkbenchToday.vue、ApprovalTodo.vue、ApprovalCcView.vue、ApprovalTaskDetail.vue | 统一列表状态机；提交后失效相关列表与计数；详情按 source 解析；empty/error/loading 一致 |
| 组织与账号 | OrgDirectoryView.vue、MyTeamView.vue、PersonDetailView.vue、AccountsView | 部门/团队/人员三层模型；显示名解析；深链唯一；账号管理与权限矩阵对齐 |
| 内容与栏目 | ContentDocumentsView.vue、ContentChannelsView.vue、ContentDetailView.vue、cms-column/* | 文档域统一；栏目与文档关系用 id→name 映射；详情返回来源正确 |
| 文件与资产 | FileManager.vue、ContentFilesView.vue、FileInfoApp.vue | 用户文件与管理资产分层；统一 CRUD；真实上传下载；回收站恢复 |
| 日志与审计 | LogViewerApp.vue、SystemOperationsView.vue | 保持 R23/R55/R88 契约；三段四态六列；只读；新增可选导出但不新增写端点 |
| 管理与设计器 | AdminLayout.vue 下 58 路由、designer/* | 六组信息架构；高级工具折叠；双动词端点标主次 |
| 移动端 19 页 | pages.json:3-21、tabBar:28-40 | 审批/通讯录/文档对齐 PC；补团队与内容审核；打卡 URL 修正；验证码 UI；触控 44px 局部整改 |

### 3.3 逐页交互模板

每个页面统一执行下列交互基线：
1. 数据来源必须写明真实 endpoint 或门面；禁止用前端猜测字段。
2. 列表必须有服务端分页、筛选、排序；20/50 条固定上限不得留在用户页。
3. 详情必须从列表同一对象 id 进入；字段命名采用真列，禁止显示原始 id 给用户。
4. 写操作必须有确认、失败回滚提示、审计留痕；提交后失效所有相关列表缓存。
5. 空态、加载态、错误态、权限不足态四态齐全；错误态提供重试。
6. 视觉只用 o2-design.css 令牌；新页面禁止内联颜色、padding、radius。
7. 移动端同页面触控目标至少 44px，输入场景避免键盘遮挡。

## 4. 后端路径与模块调整方案

### 4.1 调整原则

1. 不改外部 URL 字面，不删除旧端点；以“新增 canonical 门面 + 旧别名兼容”推进。
2. 前端 domainFacades.ts:14-110 的五领域门面继续作为 UI 唯一入口；views 直连 api 的场景只保留在审计冻结页面与过渡期。
3. 后端双动词端点标记 primary/secondary；secondary 保留但返回 Deprecation 响应头。
4. 禁止启用裸 GET /api/file/{id}，该路径已被 cms 占用（file_assemble_control/routes.rs:266-267）。
5. 每次路径或 schema 变化后必须重跑 backend/scripts/gen_mcp_tools.py:6-26 与 gen_openapi_paths.py:6-12，核对 tool_name→path、4739 path items/32 tags。
6. 注册不等于挂载：新增模块必须通过 backend/tests/mount_coverage_guard.rs:4-21 与 /mcp 独立挂载验证（main.rs:129-138、:219-234）。

### 4.2 模块分类与路径策略

| 领域 | canonical 门面建议 | 兼容旧路径 | 关键约束 |
|---|---|---|---|
| 工作台 | /api/workbench/todos、/api/workbench/summary | 保留现有 workbench/approval 旧路径 | dueAt/source/status 真字段；聚合来源可解析 |
| 审批任务 | /api/workflow/tasks/** | 保留 processplatform /api/task/{id}/complete、reject 与现有 approval 列表 | 提交后失效列表缓存；状态机统一 |
| 组织人员 | /api/org/directory、/api/org/teams/:id/members、/api/org/persons/:id | 保留 organization 旧前缀 | 团队按主管/部门过滤；人员深链唯一 |
| 内容审核 | /api/content/reviews、/api/content/reviews/:id/approve、reject | 保留 document/article/cms 旧路径 | 列表详情同域同 id；审核意见与审计日志 |
| 文件 | /api/file/assemble/control/** 为权威资源前缀 | core/entity 与旧 assemble 路径兼容 | 真二进制上传；禁止裸 /api/file/{id} |
| 日志审计 | /api/audit/logs 只读门面 | 必须保留 /api/log/list、/api/console/logs/{type} | 不新增写端点；字段 operation_type/create_time 不变 |
| 系统运维 | /api/admin/operations、/api/admin/programs/** | 保留 control-panel/design-center/deployment 等旧路径 | 管理权限服务端校验 |

### 4.3 迁移步骤

1. 以当前 OpenAPI 与 generated_routes 为基线，冻结所有对外路径与响应形状。
2. 新增领域门面，门面只做转发和命名规范化，不改动词、不改响应形状、不改字段大小写。
3. UI 分批切到门面；旧端点继续服务第三方和深链。
4. 双动词端点标记主次，secondary 保留至少一个发布周期。
5. 生成物重跑并 diff；若 tool_name 变化，保留旧 tool_name 到新 path 的映射。
6. /mcp 与常规 HTTP 共用 body limit、timeout、权限与审计层；避免第三方调用绕过门禁。
7. 删除任何端点前必须满足：无 UI 调用、无 generated_routes 引用、无 audit 契约引用、第三方确认。

## 5. 第三方独立审计系统功能完整性保障

### 5.1 边界如实界定

仓库内不存在名为“第三方独立审计系统”的独立 crate、表或菜单。其真实落点是：
1. 日志只读家族：GET /api/log/list、x_cms_log 表、LogViewerApp.vue、SystemOperationsView.vue 日志摘要。
2. 审计报告语料库：backend/docs/audits/*。
3. 写门禁脚本：backend/scripts/audit_write_gating.mjs:1-12。
4. OpenAPI + MCP generated_routes 消费链：第三方通过契约工具调用，不依赖前端菜单文案。

不得虚构独立子系统，也不得把 three-member 误认成第三方审计（t6 I3）。

### 5.2 不可变契约与红线

| 编号 | 契约 | 证据 | 保障动作 |
|---|---|---|---|
| C1 | 双信封 ApiResponse<T> 与 ActionResult 解包链 r?.data?.data ?? r?.data ?? [] | R55.logViewer.contract.test.ts:103-120、:131-141 | 禁止改响应形状；禁止单层解包回退；日志加载零 POST |
| C2 | 字段真名 operation_type/create_time，禁 operation/createTime | R88.systemOpsLogFields.contract.test.ts:22、:109-123、:126-141 | 真列硬断言 STRICT=true 保留 |
| C3 | 日志查看器三段语义区、四态互斥、六列按名 | R23.logViewerSections.contract.test.ts:41-87、:90-115 | 分区顺序、v-model search、@click=loadData、按名取值不得改成位置索引 |
| C4 | 五领域门面冻结，只包裹字面端点 | domainFacades.ts:4-8、:97-110；R39/R43/R46/R47/R91 | 不改门面动词/路径/响应形状 |
| C5 | /api/log/list 六变体与 /api/log/{id} 保留 | cms/routes.rs:462-467；R55:104-106 | 禁止删除、禁止改名、禁止转 POST |
| C6 | x_cms_log 十列与只读语义 | migrations/023_create_cms_assemble_tables.sql:103-114；lib.rs:6112-6118、:11708 | 不新增写端点；已有 3 条 POST 过滤须继续审计 |
| C7 | 菜单路由别名不变 | adminNav.test.ts:44-47、:53-64；R49:55-65 | /app/admin/operations 隐藏入口经 WorkbenchToday.vue:135 可达 |

### 5.3 验证门禁

1. V1：定向运行 R23、R55、R88、R49、R507 契约测试，必须全绿。
2. V2：真库 001→112 迁移顺序可重复，x_cms_log 十列存在。
3. V3：E2E 两跳链“运行概览→日志中心→日志详情”可用，日志摘要显示真值。
4. V4：audit_write_gating.mjs 与 gen_openapi_paths/gen_mcp_tools 产出一致，generated_routes 中 /api/log/list 与 tool_name 映射不丢。
5. V5：typecheck + build 全过，且 /mcp 独立挂载的 body limit、timeout、审计层与 HTTP 一致。

## 6. 真实页面点击业务流程可用性改造

### 6.1 F1–F23 逐条映射表（流程 / 当前断点 file:line / 改造方案 / 严重度 / 归属轮次 / 回归重点）

下表逐条登记 t3 全量 F1–F23，无产品签字豁免不得删项；严重度沿用 t3 口径，归属轮次与第 7 节一致。此表是第 7.1 节退出条件第 1 条“F1–F23 全绿”的唯一判定依据。

| 流程 id | 流程 | 当前断点（file:line） | 改造方案 | 严重度 | 归属轮次 | 回归重点 |
|---|---|---|---|---|---|---|
| F1 | 待办→详情→审批→返回 | ApprovalTaskDetail.vue:168-169 仅失效 [r5,approval,detail,id]，未失效 [r4,approval,todo]/[r14,workbench,todo] | 提交成功后一并失效列表与计数键；按 source 返回来源列表 | 高 | R1 | 待办消失、计数-1、已办出现、重复点击不产生二次审批 |
| F2 | 审批列表→详情→提交→返回 | ApprovalTodo.vue:69、:100-103 [r4,approval,todo] 未失效 | 与 F1 共用失效服务；参照移动端 process.vue:279 | 高 | R1 | 待我审批/已办/抄送我三态正确 |
| F3 | 内容审核→详情→通过/退回 | ContentReviewView.vue:10-12、:39、:143；ContentDetailView.vue:21、:61-63；domainFacades.ts:88 列表 document 域/详情 article 域字段不一致 | 同 id 同域；审核意见必填；确认弹窗；状态回写列表并写审计日志 | 高 | R1 | 各状态可打开详情；审核后列表更新；意见可追溯 |
| F4 | 内容文件页上传 | ContentFilesView.vue:58-69、:63 只传 {name,folderId} 无 FormData | 真实二进制上传 + 进度/失败重试；服务端可见 | 阻断 | R1 | 上传后可预览/下载；移动端 doc.vue 真实现不退化 |
| F5 | 文件列表 CRUD | FileManager.vue:801、:913、:930、:1019、:443 assemble/control 与 core/entity 路径分裂 | 统一文件资源门面，列表/打开/详情/下载/删除/新建同对象 | 高 | R1 | 任一入口进入的文件操作一致 |
| F6 | 文件分享 | FileManager.vue:935 shareFile() 仅注释空实现 | 定义分享模型/权限/有效期/撤销；无能力则隐藏入口 | 中-高 | R2 | 分享链接可创建/撤销；无空按钮 |
| F7 | 日志筛选→导出 | LogViewerApp.vue:14、:91-97 无时间/级别筛选、无分页、无导出 | 只读导出 CSV + 时间/级别筛选；不改响应形状、不加写端点 | 中-高 | R2（导出）/R5（守护） | R23/R55/R88 零回归 |
| F8 | 审核/删除二次确认 | ContentReviewView.vue:71-91 一点即 POST 改状态 | 二次确认 + 意见必填；危险动作标注影响 | 中 | R2 | 取消不生效；确认才生效 |
| F9 | 审核详情返回 | ContentDetailView.vue:75 固定 push /app/content/documents | 从来源路由返回；无来源回内容列表 | 中 | R2 | 返回后筛选和页码保持 |
| F10 | 通配路由吞未知路径 | main.ts:710 catch-all→/login | 未知路由显示 404，仅登录态失效才跳登录 | 中 | R2 | 深链错误不误跳 |
| F11 | admin 前端-only 守卫 | main.ts:714-726 仅 roles 含 admin 放行 | 服务端二次权限校验 + 前端展示收口 | 中 | R2（前端）/R9（服务端） | 直输 URL 无权限被拒 |
| F12 | 伪批量处理 | ApprovalTodo.vue:32、:100-103 openFirstSelected 仅跳第一项 | 真多选 + 批量动作确认与逐项结果回执 | 中 | R3 | 选中多项全部处理；部分失败有提示 |
| F13 | 待办数据降级 | WorkbenchTodo.vue:8、:68-72 无应用名/活动名/截止时间，列恒 — | 补齐领域字段或隐藏无数据源列；服务端分页 | 中 | R3 | 不再显示无意义破折号；字段有真值或明确隐藏 |
| F14 | 附件死链 | ApprovalTaskDetail.vue:140-154 fileUrl() 无 url 且无 id 返回 "#" | 真附件下载/预览链接；无附件则不渲染入口 | 中 | R3 | 附件可打开；无 "#" 死链 |
| F15 | 我的团队语义错配 | MyTeamView.vue:8-9、:34、:56 listUsers() 全量未按主管过滤，出勤永久空态 | 接入 team/member/attendance 领域端点；范围裁剪 | 中 | R3 | 团队数据按主管范围；出勤有真值或明确占位说明 |
| F16 | PC 人员详情无联系入口 | PersonDetailView.vue:81-82 仅刷新+返回；对照 mobile/contacts.vue:155-170 startChat | 补发消息/拨号入口，复用移动端会话能力 | 中 | R3 | PC 通讯录→单聊链路可达 |
| F17 | 移动端回收站无恢复 | mobile/services/index.ts:508-513 recycleApi 无 resume；PC RecycleApp.vue:158 与后端 file_assemble_control/routes.rs:185 已存在 | 移动端 recycleApi 补 resume 方法 + 页面恢复按钮 | 中 | R3 | 移动端删除后可恢复 |
| F18 | FileManager 探针 API 泛滥 | FileManager.vue:267-620 500+行 revXXX，:46-50、:254、:270 并发只读仅 toast | 探针区迁出用户页到管理端/测试工具；主列表只消费真数据 | 中 | R3 | 用户页无探针入口；列表数据一致 |
| F19 | 回收站三套删除路径 | RecycleApp.vue:175；FileManager.vue:433；mobile/services/index.ts:511；后端 file_assemble_control/routes.rs:184、:192、:252 | 归一为单一权威删除端点，其余标兼容别名 | 中 | R3 | 三入口删除结果一致；数据互通 |
| F20 | 内容文件页无下载/删除 | ContentFilesView.vue:118-130 仅三列展示 | 补下载/删除/预览动作 + 确认 + 审计留痕 | 中 | R3 | 上传文件可下载/删除 |
| F21 | 通讯录双入口重叠 | OrgDirectoryView.vue:46、:49、:54、:113、:123-124、:157 | 合并单一权威路由；部门内可搜人；详情深链统一 | 中 | R3 | 无重名入口；部门内搜索可用 |
| F22 | 日志“查看全部”重定向链 | SystemOperationsView.vue→/app/admin/logs→redirect /app/admin/log-viewer（main.ts:243-244） | 一层 redirect 直达权威路由；保留旧别名 | 低 | R4（IA 收敛）/R5 | 查看全部一跳可达；旧书签不破 |
| F23 | 文档列表/详情字段不一致 | ContentDocumentsView.vue:112-113 vs ContentDetailView.vue:61-63 | 统一字段模型与显示名解析 | 低 | R4 | 列表字段与详情一致，无破折号 |

### 6.2 跨端与移动端补充改造（无独立 flow id 的主题项）

| 主题 | 改造 | 关联 flow |
|---|---|---|
| 移动端内容审核 | services/index.ts:631-651 注册 contentCenter 门面；新增审核列表/详情/动作页；tab 或二级入口可达 | F3 |
| 移动端我的团队 | 复用 /api/org/teams/:id/members；团队卡片、成员搜索、出勤摘要 | F15 |
| 移动端通讯录 | 部门树真视图；部门内搜人；详情深链统一 | F21 |
| 外勤打卡 | services/index.ts:286 URL 去空格，契约测试锁字面 | — |
| 登录验证码 | login.vue:62-70 接入 authApi.captcha（services/index.ts:37） | — |
| 回收站/删除 | 三套删除路径归一；恢复动作补齐；确认与审计留痕 | F17/F19 |
| 触控目标 | bbs.vue:130-136、process.vue:315-318 等局部提升到 44px，App.vue:208-211 全局令牌保持 | — |
| 探针 API | 测试性新建可清理文件、500 行探针区迁到管理端/测试工具，用户页不可见 | F18 |

## 7. 多轮迭代路线图

轮次不设上限：R0-R11 为当前已识别的优先级队列；每轮结束后按验收数据重排剩余 Backlog，新增 R12、R13... 直到退出条件全部满足。禁止把“测试数量增加”当成业务闭环完成。

| 轮次 | 目标 | 任务 | 验收标准 | 风险 | 回归重点 |
|---|---|---|---|---|---|
| R0 基线与冻结 | 固化证据与红线 | 复核 t1-t6 file:line；冻结 R23/R55/R88/R49/R507；记录 96+19 页登记册；冻结 OpenAPI/MCP 基线 | 契约测试全绿；路径清单工具名映射基线可复现；不改业务代码 | 代码快照过期 | 审计守护契约、生成物一致性 |
| R1 P0 业务闭环 | 删除假实现与修复审批链路 | B1 真上传；B2/B3 缓存失效与审核同域；F4/F1/F2/F3 | 上传可下载；审批后列表/计数正确；审核详情同对象 | 门面缺失导致临时直连 | 上传、审批、审核全链路 E2E |
| R2 核心五页体验 | 五页可用且不粗糙 | H1-H4 修数据契约、状态机、分页、详情路由、确认意见；H5 收敛文件入口；H12 清理 LogViewerApp.vue:109-120 未定义变量并复核 R507.borderColorFix.contract.test.ts:40-42 / R23 契约 | 五页无假字段/原始 ID；服务端分页；确认与意见齐全 | 字段改名影响旧契约 | 五页逐页快照与交互脚本 |
| R3 IA 与路由收敛 | 菜单唯一、旧路径兼容 | 员工五域→六域；admin 六组折叠；日志双入口合一；/app/directory、/app/file、/app/workbench/started 一层 redirect | 菜单无重复；深链一层可达；R49 不破 | label 漂移、多层 redirect | 菜单点击遍历、深链遍历 |
| R4 后端门面与兼容层 | 领域门面稳定 | 新增 workbench/workflow/org/content/file/audit 门面；双动词标主次；禁止裸 /api/file/{id} | UI 直连只剩审计冻结页；旧端点可用；Deprecation 头可见 | generated_routes/tool_name 变化 | OpenAPI/MCP diff、双动词矩阵 |
| R5 审计守护 | 第三方能力零退化 | /api/audit/logs 只读门面；保留 /api/log/list；导出；H12 复核 R507/R23 契约与端点字面不变；V1-V5 门禁 | R23/R55/R88/R49/R507 全绿；x_cms_log 无写端点；两跳链路可用 | 误删旧端点 | 日志页、运行概览、MCP 调用 |
| R6 管理后台收敛 | 管理侧可用 | 58 路由六组；PRUNED 高级工具折叠；表单设计器入口分层；权限服务端校验 | adminNav.test.ts 锚点通过；直输 URL 无权限拒绝 | 隐藏功能不可发现 | 管理菜单全量点击、越权测试 |
| R7 移动端补齐 | 外勤场景完整 | 内容审核门面+页面；团队页；打卡 URL；验证码；tab 语义对齐 | 19 页登记册更新；核心五页跨端差异收敛到可接受清单 | 移动端 API 注册遗漏 | 真机/模拟机流程、跨端差异矩阵 |
| R8 全量页面一致性 | 96+19 页设计令牌与四态 | 消 hard-coded color/inline style；modern 版式收敛；空错加载权限四态；响应式 | 61 页硬编码色、24 页内联 style、51 页 modern 版式清单清零或有豁免 | 大范围样式回归 | 设计令牌扫描、快照测试 |
| R9 权限与安全 | 服务端闭环 | admin/审核/文件/分享权限矩阵；审计日志写入；危险动作二次确认 | 权限矩阵测试通过；无前端-only guard；无空实现 | 权限过严影响流程 | 角色矩阵 E2E |
| R10 性能与数据规模 | 大数据下可用 | 所有列表服务端分页/排序；索引与查询计划；缓存失效策略统一 | 核心列表万级数据可打开；无 20/50 硬上限 | 分页参数兼容 | 性能基线、慢查询 |
| R11 企业级验收 | 交付退出 | 更新文档、回归全量、第三方审计签字、回滚预案演练 | 满足下方退出条件 | 遗留豁免未关闭 | 全量回归、生成物一致、审计门禁 |
| R12+ 持续迭代 | 处理新增 Backlog | 按剩余问题严重度重新排序，继续同类结构轮次 | 每轮仍有目标/任务/验收/风险/回归 | 范围漂移 | 同 R0-R11 模板 |

### 7.1 企业级交付退出条件

必须全部满足，缺一不可：

1. 功能闭环：B1-B4 与 H1-H12 清零；核心五页 P0/P1 问题为 0；F1–F23 全绿（逐条见第 6.1 节映射表，未登记项须产品签字豁免归档），无假上传、无空按钮、无错配详情。
2. 信息架构：员工侧与管理侧各只有一个菜单权威源；日志审计单一入口；旧路径一层 redirect；/app/directory、/app/file、/app/workbench/started 不再双轨；R49 九项 label 与 meta.title 一致。
3. 数据契约：列表字段、排序、状态、详情 id 与后端真契约一致；所有用户可见 ID 都有显示名解析；服务端分页覆盖核心列表。
4. 后端与第三方：旧端点零删除；新门面可回滚；gen_mcp_tools.py/gen_openapi_paths.py 重跑后 tool_name→path 映射无丢失；R23/R55/R88/R49/R507 全绿；第三方审计调用链可复现。
5. 跨端：19 个移动页全部登记；内容审核与我的团队可达；外勤打卡 URL 无空格；登录验证码 UI 可用；核心五页跨端差异清单关闭或有产品签字豁免。
6. 视觉与交互：96 个 PC 页与 19 个移动页通过设计令牌扫描；无硬编码色/内联 padding/radius 新增；四态齐全；危险操作二次确认。
7. 权限与安全：管理、审核、文件分享有服务端权限校验；catch-all 不误跳登录；日志只读家族零新增写端点；审计写入可追溯。
8. 工程验证：typecheck、build、契约测试、E2E、生成物一致性、写门禁全部通过；无跳过的测试；回滚预案演练通过。
9. 文档与治理：菜单/路由/模块分类、API 兼容矩阵、逐页登记册、回归清单、第三方边界说明齐备；所有变更有 file:line 证据链接。
10. 用户验收（可度量）：核心五页 + 日志审计的真实点击 checklist（覆盖第 6.1 节 F1–F23 中相关项）通过率 = 100%，每条须有用例名、通过/失败状态与截图或录屏编号；验收问题单全部关闭（open=0）；用户签字确认记录（含日期、签字人角色、验收范围）写入 backend/docs/audits 或同级审计目录并可检索。“粗糙/缺板块/难用”等主观反馈仅作补充信号，不作为判据。

## 8. 本轮边界

- 本轮只完成审计汇总与方案成稿，未修改任何业务代码，未运行重构，未提交 git。
- 所有 file:line 为审计时源码快照；后续实施轮次须先复核再变更。
- 方案中的“新增门面/新路径/redirect”均先兼容后切换，严禁以重构名义直接删除第三方审计依赖的端点或工具名。
