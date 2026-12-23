# oa4rust IA 100 轮重构 — t4 后端领域服务与 API 重组方案

> 文档类型（t267 补录）：本文为 t4 方案文档，非修复台账；§三/§六 为改动方案，§八/§九 为验证与验收计划，§十 为遗留与未决。
> 历史快照（t267）：§五「96 crate 归属总表」与分支 `ia-business-rebuild-100r` 信息为当时状态；当前 `oa4rust/backend/crates` 为 74 个 crate 目录，本地无该分支。

- 元数据补录（t267）：任务 t4 ｜ attempt 未记录（方案文档未记录） ｜ 执行主体 backend-architect（:5 作者署名） ｜ 日期 2026-12-02（文件名） ｜ 父提交 未记录（方案文档未声明交付提交） ｜ 判定 未记录（方案文档无 PASS/FAIL）

> 状态：t4 方案交付物（未提交，分支 ia-business-rebuild-100r）
> 依赖：t1 基线台账、t2 现状诊断、t3 目标 IA 蓝图（oa4rust/docs/ops/oa4rust-ia-t3-target-ia-blueprint.md）
> 作者：backend-architect ｜ 面向 t5（UX 契约）/ t6（PC IA）/ t7（移动 IA）的下游输入

---

## 一、结论摘要（TL;DR）

1. 领域边界按用户任务，不按技术分层：确立五大领域服务 WorkbenchService / ApprovalTaskService / OrgPersonService / ContentCenterService / SystemAdminService，另设受控设计器子域 /app/studio（不计入一级导航）。96 个后端 crate 全部归入七个桶（五领域 + 基础设施 + 设计器），无遗漏、无重复（校验 96/96）。
2. 三阶段解耦，本阶段只做阶段 1：阶段 1 在前端 @oa4rust/apis 新增领域门面文件，以 Object.assign 追加新键，包裹既有 SDK 端点（形状不变）；阶段 2 逐页把字面路径调用换成门面；阶段 3 才在后端新建 BFF crate 下沉聚合端点。本轮不改任何后端 crate 路由。
3. 静态契约零改动：62+ 平铺导出、R313/R315 drift 锚点、forwarders-shape 5+15、coverage-generated 逐方法签名一律不动；@dead 端点不纳入门面；三层旧 URL redirect 原样保留。
4. 一页一门面：蓝图每个 PC 页与移动 M1–M14 的数据需求均由单一领域门面的方法满足，杜绝一页调 6 个无关接口。

---

## 二、设计原则与边界

| 原则 | 落地约束 |
|---|---|
| 任务导向 | 门面方法名对齐 getTodaySummary() / listTodo() 等用户任务语义，不暴露 _assemble_control 等技术分层词 |
| 形状不变 | 阶段 1 门面只是 Promise.all fan-out 现有 @oa4rust/sdk 调用，请求参数与响应 JSON 形状与直连完全一致 |
| 只追加不覆盖 | 新门面挂到 apis 对象的新键；apis.general === generalApi 等既有键恒等关系不变 |
| @dead 隔离 | 源码中标注 @dead 的方法（如 orgApi.groupSub / groupSup、jpushApi.templateUpdate）不得被门面引用 |
| 占位符纪律 | 文档与测试只出现路径与占位符（<YOUR_TEST_DOMAIN> / ${VAR_NAME}{VAR_NAME}），不写真实域名/IP/口令 |

### 领域边界定义

- WorkbenchService：一屏回答“我今天要做什么”——待办/待阅数字、通知摘要、日程、会议、社区主题、打卡卡。只做聚合与裁剪，不承载审批动作。
- ApprovalTaskService：审批任务的唯一闭环——列表（待办/已办/我发起/抄送）→详情→表单附件→流转时间线→动作。替代 3258 行 ProcessWork 巨页。
- OrgPersonService：找人与看组织——通讯录搜索、部门树、我的团队、人员详情、账号与授权。考勤在此只作为出勤异常摘要，明细仍走原契约。
- ContentCenterService：以内容对象（文档/栏目/文件）而非 CRUD 类型组织——我的文档、栏目站点、内容审核、文件空间、内容详情。收编 9 个平级 Cms 表导航。
- SystemAdminService：IT 一屏看健康——运行概览、字典配置、日志审计、推送任务、程序部署。
- Studio（受控）：query/cms/process/portal 设计器，退出默认视图、仅从一级导航显式进入，不设门面（设计态直连保留）。

---

## 三、五领域服务契约（核心交付）

下列底层端点均为已通过 ops_grep .route 在后端 routes.rs 核实的真实注册路径；@oa4rust/apis 既有方法名已逐行读取 index.ts 核实。阶段 1 门面 = 对这些既有方法的包裹/fan-out，不新建字面路径。

### 3.1 WorkbenchService（工作台）

覆盖页：P1-01~04 + 移动 M1/M7/M11/M12/M13。

| 门面方法（建议签名） | 语义 | 底层既有方法 / 真实端点（已核实） | 视图模型 |
|---|---|---|---|
| getTodaySummary(): Promise<WorkbenchSummary> | 今日一屏，按角色裁剪 | fan-out：processApi.taskList(1,5)（surface/task/list/my/paging）、messageApi.conversationList()（im/conversation/list/my）、calendarDeepApi.calendarList()、meetingControlApi 会议列表、attendanceControlApi 统计（/api/attendance/assemble/control/statistics/list） | { todoCount, unreadCount, startedCount, noticeDigest, schedule[], meetingCount, attendanceAbnormal? } |
| getNoticeDigest(): Promise<NoticeDigest[]> | 通知摘要 | messageApi.conversationList() + /api/message/unread/count | { id, source, title, unread, time }[] |
| getMyTodos(page, size): Promise<PagedResponse<TodoItem>> | 我的待办 | processApi.taskList(page,size) | { id, title, source, deadline, status }[] |
| getMyStarted(page, size): Promise<PagedResponse<WorkItem>> | 我发起的 | processApi.workList(page,size) | { id, title, currentNode, status }[] |
| getNotices(page, size): Promise<PagedResponse<Notice>> | 消息与通知 | messageApi.conversationList(page,size) / messageApi.msgHistory() | { id, unread, source, time }[] |
| markRead(id): Promise<void> | 标记已读 | messageApi.markRead(id)（im/conversation/{id}/read；后端另有 mark_read/{id} POST，择一保持形状） | void |
| getSchedule(): Promise<ScheduleItem[]> | 我的日程 | calendarDeepApi.calendarList() / calendarCoreApi | { id, title, start, end }[] |
| getMeetings(): Promise<Meeting[]> | 会议列表 | meetingControlApi（/api/meeting/assemble/control/meeting/list/applied/processing） | { id, title, time, canJoin }[] |
| getForumTopics(): Promise<Topic[]> | 社区主题 | bbs 后端 /api/bbs/assemble/control/forum/list + topic 列表 | { id, title, forum, replies }[] |

### 3.2 ApprovalTaskService（审批与任务）

覆盖页：P2-01~05 + 移动 M2/M3/M4。

| 门面方法 | 语义 | 底层既有方法 / 真实端点（已核实） | 视图模型 |
|---|---|---|---|
| listTodo(page, size) | 待我审批 | processApi.taskList(page,size)（surface x_task） | { id, title, source, deadline, selected? }[] |
| listDone(page, size) | 我已办理 | processApi.completedList(page,size)（surface/taskcompleted/list/my/paging） | { id, title, result, handledAt }[] |
| listStarted(page, size) | 我发起的审批 | processApi.workList(page,size)（surface/work/list/my/paging） | { id, title, currentNode }[] |
| listCc(page, size) | 抄送我的 | processApi.readList(page,size)（surface/read/list/my/paging） | { id, title, from, readAt }[] |
| getDetail(id) | 任务概要 | processApi.workDetail(id)（surface/work/{id}） | { id, title, status, currentNode, applicant } |
| getForm(id) | 表单与附件 | processApi.formView(id) + processApi.workData(id) + processApi.attachmentList(id) | { form, data, attachments[] } |
| getTimeline(id) | 流转时间线 | processApi.recordList(id) + processApi.worklogList(id) | { node, actor, time, action }[] |
| startProcess(data) | 发起审批 | processApi.workStart(data)（processing/work POST；后端 /api/work/{id}/start） | { workId } |
| handle(taskId, action, data) | 同意/驳回/转办/评论 | processApi.taskHandle(taskId, action, data)（/api/task/{id}/complete|reject） | void |

后端热点 processplatform_assemble_surface（948 .route）与 processplatform_service_processing（184）均归此域；门面只暴露上述 9 个任务方法，948 个技术端点不对视图泄露。

### 3.3 OrgPersonService（组织与人员）

覆盖页：P3-01~05 + 移动 M5/M6/M14。

| 门面方法 | 语义 | 底层既有方法 / 真实端点（已核实） | 视图模型 |
|---|---|---|---|
| searchPeople(q) | 按姓名/部门找人 | orgApi.personSearch(q)（organization/assemble/control/person/list/like）；后端 /api/person/list 备选 | { id, name, department, avatar }[] |
| getDepartmentTree(flag?, count?) | 组织架构树 | orgApi.groupList(flag,count)（group/list/{flag}/next/{count}） | { flag, name, count, children[] } |
| getMyTeam(page, size) | 我的团队 + 出勤异常摘要 | orgApi.personList(page,size) + attendanceControlApi 统计 | { members[], attendanceAbnormal[] } |
| getPerson(id) | 人员详情 | orgApi.personDetail(id)（organization/assemble/control/person/{id}） | { id, name, identity[], duties[], contact } |
| listAccounts(page, size) | 账号列表 | orgApi.personList(page,size)（返回 {count,page,size,data}，非 PagedResponse） | { count, page, size, data[] } |
| assignRole(personId, roleData) | 角色分配 | orgApi.empowerCreate/empowerUpdate 或 roleApi（授权写操作） | void |

排除：orgApi.groupSub / groupSup 已标 @dead（后端未注册 group/{flag}/sub|sup/nested），门面不得引用；组织架构树只用 groupList。

### 3.4 ContentCenterService（内容中心）

覆盖页：P4-01~05 + 移动 M8/M9/M10。

| 门面方法 | 语义 | 底层既有方法 / 真实端点（已核实） | 视图模型 |
|---|---|---|---|
| listDocuments(params?) | 我的文档/公告/收藏 | documentApi.list(params)（GET /api/document/list，R313 锚点保留） | { id, title, column, updater, updatedAt, favorite }[] |
| getChannels() | 栏目与站点树 | cmsApi（/api/cms/assemble/control/dict/list、/api/cms/assemble/control/form/list、/api/cms/assemble/control/view/list、/api/cms/assemble/control/xform/list） | { id, name, type, children[] } |
| listForReview() | 待发布审核列表 | cmsApi.documentSearch（/api/cms_assemble_control/document/search）+ 审核状态过滤 | { id, title, submitter, status }[] |
| review(id, action) | 审核动作 | cms 审核写端点（同域，保留原形状） | void |
| listFiles(folderId) | 文件空间 | fileApi.fileList(folderId)（GET /api/file/assemble/control/file/list/{id}） | { id, name, size, updatedAt }[] |
| upload(formData) | 上传 | fileApi.fileUpload(formData)（POST /api/file/assemble/control/file/upload） | { id, url } |
| getContent(id) | 内容详情 | documentApi.detail(id) + /api/document/{id}/view/count | { id, body, metadata[], column } |

热点 cms_assemble_control（480）、file_assemble_control（159）归此域；9 个平级 Cms 设计页收敛为 getChannels() 一个资源入口，设计态留在 Studio。

### 3.5 SystemAdminService（系统管理）

覆盖页：P5-01~05 + 移动 M14 管理员入口。

| 门面方法 | 语义 | 底层既有方法 / 真实端点（已核实） | 视图模型 |
|---|---|---|---|
| getRuntimeOverview() | 运行概览 | fan-out：generalControlApi.status（/api/general/assemble/control/status）、consoleApi、programCenterApi.applicationList（/api/program_center/application/list） | { services[], cache, programs[], recentDeployments[] } |
| getSettings() | 字典与配置 | generalApi.dictList()（GET /api/general/dict/list）+ configApi | { dicts[], configs[] } |
| updateSetting(data) | 配置编辑 | 字典/配置写端点（保持 R313 dictCreate→POST /api/general/dict/create 形状） | void |
| queryLogs(params?) | 日志与审计 | logApi.list()（GET /api/log/list） | { id, level, time, message }[] |
| listPushTasks() | 通知与推送 | jpushApi 列表方法（deviceList 等） | { id, title, status, schedule }[] |
| listPrograms() | 程序与部署 | programCenterApi.applicationList() / /api/program/applications | { id, name, deployStatus }[] |

排除：jpushApi.templateUpdate 带 @dead 注释、R315 fixture 钉死 '/api/jpush/core/entity/template/{}': ['GET']，门面不得引用该写方法。

---

## 四、视图模型（ViewModel）设计

1. 统一分页语义：后端人员列表返回 { count, page, size, data }（count 是 COUNT(*)，不是 total），门面原样透传，禁止套 PagedResponse 导致 total === undefined；其余 surface 端点返回 PagedResponse<T>，两类分别用不同 TS 类型标注（见 orgApi.personList 现有注释）。
2. 角色裁剪在门面：getTodaySummary() 接收当前用户角色（从 authApi.who()），按 t3 §3.2 只返回对应区块：员工=待办/待阅/我发起/通知/日程；主管=+团队待办摘要/团队出勤异常；管理员=+待审内容数；IT=+服务状态。裁剪不新增端点，只在 fan-out 结果上过滤字段。
3. 稳定 id 语义：详情 id 在 PC /app/approval/detail/:id 与移动 M3 完全一致；view 参数（directory/orgchart/detail）在 P3-01/02/04 与 M5/M6 一致。
4. 形状不变：所有门面方法返回 Promise<原 SDK 响应>，只在 getTodaySummary / getMyTeam 等聚合方法上构造新对象，字段来源逐项可追溯到上表。

---

## 五、96 crate 归属总表

校验结果：全部 96 个 crate 恰好归入一类，零重复、零遗漏。

| 归属桶 | 数量 | crate 清单 | 归属依据 |
|---|---|---|---|
| Workbench（工作台） | 23 | bbs, bbs_assemble_control, bbs_core_entity, calendar, calendar_assemble_control, calendar_core_entity, meeting, meeting_assemble_control, meeting_core_entity, message, message_assemble_communicate, message_core_entity, mind, mind_core_entity, portal, portal_assemble_surface, portal_core_entity, query_assemble_surface, query_core_entity, query_core_express, query_express, query_service, query_service_processing | M1/M7/M11/M12/M13 所需通知、日程、会议、社区与门户表面 |
| Approval（审批与任务） | 8 | process_bam, process_express, process_surface, processplatform_assemble_bam, processplatform_assemble_surface, processplatform_core_entity, processplatform_core_express, processplatform_service_processing | 948+184 .route 热点，P2-01~05 / M2~M4 单一闭环 |
| OrgPerson（组织与人员） | 12 | attendance, attendance_assemble_control, attendance_core_entity, empower, organization_assemble_authentication, organization_assemble_control, organization_assemble_express, organization_assemble_personal, organization_core_entity, organization_core_express, personal, personal_extend | 通讯录/组织树/授权/团队；考勤仅摘要 |
| Content（内容中心） | 19 | cms_assemble_control, cms_control, cms_core_entity, cms_core_express, cms_express, component, component_assemble_control, component_core_entity, correlation, correlation_core_entity, correlation_core_express, correlation_service_processing, file, file_assemble_control, file_core_entity, hotpic, hotpic_assemble_control, hotpic_core_entity, search | 480 路由热点 + 文件空间，9 平级页收敛 |
| Admin（系统管理） | 16 | ai, ai_assemble_control, ai_core_entity, console, control, general, general_assemble_control, general_core_entity, jpush, jpush_assemble_control, jpush_core_entity, mcp_server, program_center, program_center_core_entity, program_init, sms | 346 路由热点 + 日志/配置/推送/部署 |
| Studio（受控设计器） | 5 | portal_assemble_designer, process_designer, processplatform_assemble_designer, query_assemble_designer, mind_assemble_control | 设计态，不设门面、退出默认视图 |
| Infra（基础设施） | 13 | auth, base, base_core_project, captcha_store, express, ldap, openapi, orm, parity, preview, realtime, shared, signature | 横切支撑，不对应任何业务菜单 |

注意：portal_assemble_designer 归 Studio，portal_assemble_surface 归 Workbench——同一业务族按设计态/业务态拆分，正是 crate→菜单 泄漏的修复点。

---

## 六、迁移路径（三阶段，逐轮可验证）

### 阶段 1：门面壳（本方案落地点，不触碰后端）

- 新增 oa4rust/frontend/packages/apis/src/domains.ts：
  - import { apis, processApi, orgApi, messageApi, fileApi, documentApi, generalApi, programCenterApi, logApi, ... } from './index.js'
  - 定义 workbenchService / approvalTaskService / orgPersonService / contentCenterService / systemAdminService 五个对象，方法体为对既有方法的包裹与 Promise.all fan-out；
  - Object.assign(apis, { workbenchService, approvalTaskService, orgPersonService, contentCenterService, systemAdminService }) —— 只追加新键。
- oa4rust/frontend/packages/apis/src/export.ts 末尾追加 export { workbenchService, ... } from './domains.js'（具名领域门面导出）。
- index.ts 一个字符不改：62+ 平铺导出、R313/R315 锚点、forwarders-shape、coverage-generated 全部免疫。
- 契约测试：新增 api-domain-facades.contract.test.ts，断言五门面存在、方法可调用、fan-out 命中正确底层端点（RED→GREEN）。

### 阶段 2：视图改调门面（后续轮次，每轮 1–2 页）

- 按 t3 §3/§4 逐页把 api('字面路径') 替换为门面方法；热点页优先：ProcessWork → ApprovalTaskService、OrgViewer → OrgPersonService、FileManager → ContentCenterService、CmsIndexApp → ContentCenterService、Dashboard → WorkbenchService。
- 迁移期门面与直连并存，旧视图不强制一次改完；每页迁移后用真浏览器走查 + adminNav.test.ts label/meta.title 双向校验锁定。

### 阶段 3：后端 BFF 下沉（门面稳定后）

- 新建 oa4rust/backend/crates/bff_aggregate（第 97 个 crate，聚合层，不删除任何旧 crate），路由前缀 /api/bff/{domain}：
  - GET /api/bff/workbench/today、GET /api/bff/approval/todo|done|started|cc、GET /api/bff/org/tree|search、GET /api/bff/content/documents|channels|files、GET /api/bff/admin/overview|logs|programs；
  - 每个 handler 在 Rust 侧调用既有 crate 的 service（不复制 SQL），返回阶段 1 门面同形视图模型。
- 在 oa4rust/backend/src/lib.rs 的 create_app / create_app_with_sea_orm 追加 .merge(crate::bff_aggregate::router(...))；仿 tests/mount_coverage_guard.rs 新增 BFF 挂载守卫测试。
- 前端门面内部把 fan-out 换成单次 BFF 调用；旧 SDK 平铺端点继续保留（不删、不改），实现新门面 → 新 BFF → 旧端点三级兼容。

---

## 七、向后兼容策略（硬约束）

| 契约 | 保护动作 |
|---|---|
| 62+ 平铺导出 | index.ts 不改；新门面只在 domains.ts 定义并 Object.assign 追加新键；apis.general === generalApi 等恒等关系不变 |
| R313 drift | documentApi.create→POST /api/document、documentApi.update→POST /api/document/{id}/update、programCenterApi.dictCreate→POST /api/program_center/dict、generalApi.dictCreate→POST /api/general/dict/create 原样保留；门面只调用不改字面路径 |
| R315 drift | generalApi.dictItemCreate→POST /api/general/dict/item/create（body 含 dictId）、queryViewApi.search→POST /api/queryview/search（body.key）、queryViewApi.importModelList→POST /api/queryview/importmodel/list/{query}/{flag}、programCenterApi.moduleInvoke→POST /api/program_center/invoke/{flag}/execute、jpushApi.templateUpdate 的 @dead 注释与 fixture 均保留 |
| forwarders-shape | editorApi.list / uuidApi.random / exportDetailApi.appInfo / importDetailApi.appInfo / appConfigApi.get('app-1') 五方法 + processplatformSurfaceApi 15 方法动词与路径不动 |
| coverage-generated | 逐模块逐方法实跑断言（401/404 也算覆盖）不删不改；阶段 1 新增门面在独立文件，不进入该生成器扫描的 index.ts 导出集合 |
| @dead 端点 | orgApi.groupSub/groupSup、jpushApi.templateUpdate 等不纳入任何门面 fan-out |
| 旧 URL redirect | t3 §5.1 现有 58 条 X→/app/admin/X、AppShellHome→/app/dashboard、通配 →/login 原样保留；§5.2 新增业务路径 redirect 按蓝图执行；§5.3 设计器旧路径保留可达并在 /app/studio/* 提供新入口 |

---

## 八、契约测试计划（RED→GREEN）

1. 新增 oa4rust/frontend/packages/apis/src/api-domain-facades.contract.test.ts（mock @oa4rust/sdk 的 api）：
   - RED：断言 apis.workbenchService.getTodaySummary 等五门面方法 toBeDefined，初始失败；
   - GREEN：阶段 1 domains.ts 落地后通过；每个方法断言 fan-out 命中上表底层端点（动词+路径+body）。
2. 回归：apiWrapperDrift.R313.contract.test.ts、apiWrapperDrift.R315.contract.test.ts、api-forwarders-shape.test.ts、api-coverage-generated.test.ts 全量通过（现有断言不变）。
3. 守卫：阶段 3 新增 oa4rust/backend/tests/bff_mount_guard.rs，断言 BFF router 已 .merge 到 create_app 与 create_app_with_sea_orm。
4. 命令（在 oa4rust/frontend/packages/apis 下）：pnpm vitest run src/api-domain-facades.contract.test.ts src/apiWrapperDrift.R313.contract.test.ts src/apiWrapperDrift.R315.contract.test.ts src/api-forwarders-shape.test.ts src/api-coverage-generated.test.ts；后端：cargo test -p bff_aggregate -- --nocapture（阶段 3）。

---

## 九、验收对照表（t4 description）

| t4 要求 | 本方案落点 |
|---|---|
| 基于 f3 把 96 crate 能力聚合为面向场景领域服务 | §三 五领域契约 + §五 96 crate 归属总表（96/96 校验） |
| 聚合端点 | §三 每门面方法表（含真实端点 fan-out）+ §六 阶段 3 /api/bff/{domain} 端点清单 |
| 设计视图模型 | §四 ViewModel 设计（分页语义、角色裁剪、id 语义、形状不变） |
| 允许新增 BFF | §六 阶段 3 bff_aggregate crate 与挂载方案 |
| 允许废弃旧平铺端点 | 本轮不删；§七 明确保留并渐进收敛，废弃只在阶段 3 后按依赖数据判定 |
| 给出 crate 归属与迁移路径 | §五 归属总表 + §六 三阶段迁移路径 |
| 不动静态契约 | §七 逐项保护清单与 §八 回归命令 |

---

## 十、风险与未决

1. 门面方法名为建议语义：t3 §8.5 已说明，最终签名以本方案 §三 为准；t5/t6/t7 写 UX 契约时须引用本表方法名，不得另起别名。
2. count vs total：人员列表字段差异若在视图层误用会静默空数据；已在 §四 显式标注，测试需覆盖。
3. fan-out 性能：getTodaySummary() 阶段 1 会并发 5 个请求；阶段 3 BFF 下沉后收敛为 1 个，过渡期需浏览器走查确认无竞态。
4. @dead 动态性：若后续后端补注册 group/{flag}/sub|sup/nested 或 jpush template 写端点，需先更新 @dead 注释与 fixture，再决定是否纳入门面；本轮不纳入。
5. 真实测试环境：所有走查地址从环境变量 / .local.keys 注入，本方案与台账只写占位符，不写真实域名/IP/口令。

---

## 十一、变更文件

- 新增：oa4rust/docs/ops/2026-12-02-oa4rust-t4-77ad69a4-ia-domain-services-plan.md（本文件，CAS expectedRevision=absent）。
- 阶段 1 待落地（下一轮实现）：oa4rust/frontend/packages/apis/src/domains.ts、oa4rust/frontend/packages/apis/src/api-domain-facades.contract.test.ts、oa4rust/frontend/packages/apis/src/export.ts（末尾追加导出）。
- 本轮不提交；不改变任何既有源码或测试文件。