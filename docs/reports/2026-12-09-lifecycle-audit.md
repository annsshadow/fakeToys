# oa4rust 数据生命周期与后端 API 消费审计

- 日期：2026-12-09
- 任务：t2（只读审计，未修改任何业务代码）
- 范围：`oa4rust/frontend/apps/desktop/src/**`、`oa4rust/mobile/src/**`、`oa4rust/backend/**`
- 方法：静态扫描源码。后端逐文件解析 Rust `.route(...)` 语句（多行/字符串感知）；前端解析 api 调用字面量、服务对象方法并回解到 `frontend/packages/apis/src/index.ts`、`domainFacades.ts`、`mobile/src/services/index.ts` 中的端点定义；路径按段匹配（`{}`/`:param` 视为通配）。
- 证据口径：file:line 指源码位置；端点写作 `METHOD /path`。

## 0. 结论摘要

- 后端注册面（axum + MCP legacy 表并集）共 **3270** 个 method+path；前端 API 层只定义了 **259** 个端点，理论上限消费率 259/3270 = 7.9%。
- 前端 API 层 259 个端点里：**160** 与后端精确匹配、**15** 路径存在但方法不一致、**84** 后端完全没有。
- 前端页面实际调用 136 个不同端点，135 个能在并集中找到；唯一完全缺失的是移动端收藏页的 `DELETE /program/collect/delete/{}`（`oa4rust/mobile/src/pages/collect/collect.vue:58`）。
- 严格只看 axum 注册表（不含 MCP legacy 表）时，移动端 `browse.vue` 的查询视图调用（`GET /queryview/execute/{view}/{id}`，`oa4rust/mobile/src/services/index.ts:382`）没有任何 HTTP 路由，只有 legacy 表条目 → 线上有 404 风险。
- 最大缺口集中在：queryview 查询视图族、portal 设计器、program 管理中心、消息 IM、组织导出/组成员、流程设计器。
- 后端仍有 fail-loud 的 501 面（文件配置族、转换/预览/PDF 字体），属于“前端可用而后端未实现”的能力，不是静默假成功。

## 1. 逐页面数据生命周期

### 1.1 桌面端（21 个页面，132 个调用点）

列说明：调用=去重后的 method+path；GET=读调用数；写=非 GET 调用数；生产路径=该页面写入的不同路径数；消费路径=该页面读取的不同路径数。

| 页面 | 调用 | GET | 写 | 写方法 | 生产路径 | 消费路径 | 代表端点 |
| --- | ---: | ---: | ---: | --- | ---: | ---: | --- |
| AccountManagementView | 1 | 1 | 0 | — | 0 | 1 | `/users/list` |
| ApprovalCcView | 1 | 1 | 0 | — | 0 | 1 | `/processplatform/assemble/surface/read/list/my/paging/{}/size/{}` |
| ApprovalDoneView | 2 | 2 | 0 | — | 0 | 2 | `/processplatform/assemble/surface/taskcompleted/list/my/paging/{}/size/{}`<br>`/processplatform/assemble/surface/worklog/list/workorworkcompleted/{}` |
| ApprovalTaskDetail | 6 | 3 | 3 | POST/PUT | 3 | 3 | `/processplatform/service/processing/task/{}`<br>`/processplatform/assemble/surface/attachment/list/work/{}` |
| AttendanceApp | 8 | 1 | 7 | POST | 7 | 1 | `/attendance/appeal/list`<br>`/attendance/appeal/audit` |
| CalendarApp | 40 | 17 | 23 | DELETE/PUT/POST | 23 | 17 | `/calendar_assemble_control/setting/list/all`<br>`/calendar_assemble_control/calendar/ismanager` |
| ContentChannelsView | 1 | 1 | 0 | — | 0 | 1 | `/cms/core/entity/column/list` |
| ContentDetailView | 1 | 1 | 0 | — | 0 | 1 | `/cms/article/{}` |
| ContentDocumentsView | 2 | 2 | 0 | — | 0 | 2 | `/cms/article/list`<br>`/cms/article/{}` |
| ContentFilesView | 3 | 2 | 1 | POST | 1 | 2 | `/file/folder/list/top`<br>`/file/assemble/control/file/list/{}` |
| ContentReviewView | 5 | 0 | 5 | POST/PUT | 5 | 0 | `/document/filter/list/1/size/50/manager`<br>`/document/publish/{}/review` |
| JPushApp | 31 | 19 | 13 | POST/DELETE | 12 | 19 | `/jpush_assemble_control/device/list/jpush`<br>`/jpush/template/list` |
| MessageCenterView | 3 | 2 | 1 | POST | 1 | 2 | `/message/unread/count/{}`<br>`/message/assemble/communicate/instant/list/currentperson/count/{}/desc` |
| MyTeamView | 2 | 2 | 0 | — | 0 | 2 | `/org/team/members`<br>`/departments/tree` |
| OrgDirectoryView | 4 | 1 | 3 | POST | 3 | 1 | `/departments/tree`<br>`/organization/assemble/control/person/list/filter/{}/size/{}` |
| PersonDetailView | 1 | 0 | 1 | POST | 1 | 0 | `/person/detail/{}` |
| RecycleApp | 6 | 1 | 7 | POST/DELETE | 5 | 1 | `/recycle/list`<br>`/recycle/resume/{}` |
| SearchApp | 3 | 0 | 3 | POST/PUT/DELETE | 3 | 0 | `/queryview/search`<br>`/ftsearch/save/0` |
| StartedWorkView | 3 | 2 | 1 | POST | 1 | 2 | `/processplatform/assemble/surface/work/list/my/paging/1/size/20`<br>`/processplatform/service/processing/get/{}` |
| WorkbenchToday | 5 | 4 | 1 | POST | 1 | 4 | `/processplatform/assemble/surface/task/list/my/paging/{}/size/{}`<br>`/message/unread/count/{}` |
| WorkbenchTodo | 1 | 1 | 0 | — | 0 | 1 | `/processplatform/assemble/surface/task/list/my/paging/{}/size/{}` |

### 1.2 移动端（14 个页面，59 个调用点）

移动端页面通过 `@/services` 的服务对象调用（`oa4rust/mobile/src/services/index.ts`），下表的调用点按 `<service>.<method> @行号` 记录。

| 页面 | 调用点 | 说明 |
| --- | ---: | --- |
| process/process.vue | 8 | attachments@72, records@73, worklogs@74, pendingList@177, completedList@179, startedList@180, completeTask@276, rejectTask@277 |
| attendance/attendance.vue | 7 | preCheck@36, check@56, checkFromOut@77, selfHolidayApply@103, myStatistic@134, myDetailList@135, myVersion@136 |
| contacts/contacts.vue | 7 | personSearch@42, unitList@86, groupList@86, personIdentities@117, personRoles@117, personByUnitDirect@150, personByUnitNested@152 |
| calendar/calendar.vue | 6 | create@80, coreEventCreate@117, coreEventRemove@149, myCalendars@194, eventsFilter@202, eventDetail@254 |
| process/start.vue | 6 | startableProcesses@58, getProcess@93, getForm@108, startWork@152, saveWorkData@163, fileApi.upload@239 |
| browse/browse.vue | 5 | portalApi.pageList@45, queryviewApi.viewList@47, cmsApi.columnList@48, portalApi.pageDetail@88, queryviewApi.execute@91 |
| doc/doc.vue | 5 | fileList@54, attachmentList@54, fileDownloadUrl@85, attachmentDownloadUrl@104, upload@128 |
| recycle/recycle.vue | 5 | list@29, remove@73, resume@103, detail@128, empty@158 |
| index/index.vue | 3 | processApi.pendingList@41, annApi.list@60, attendanceApi.preCheck@74 |
| collect/collect.vue | 2 | collectApi.list@28, collectApi.remove@58 |
| mine/mine.vue | 2 | pushApi.deviceCreate@66, authApi.changePassword@96 |
| login/login.vue | 1 | authApi.captcha@34 |
| search/search.vue | 1 | searchApi.global@34 |
| team/team.vue | 1 | orgApi.teamMembers@46 |

（合同测试文件中的调用未计入上表。）

### 1.3 孤儿数据（桌面端页面级静态分析）

- 生产路径（非 GET）**70** 个，消费路径（GET）**66** 个。
- **63** 条路径有生产无消费；**56** 条有消费无生产。
- 判读：“有生产无消费”最可疑（页面写入了但没有任何页面读取），逐条列在下面；“有消费无生产”可能来自种子数据、其他客户端或后台任务，不能直接判为 bug，列出供核对。

#### 1.3.1 有生产、无消费（63）

| 端点 | 生产方 | 消费方 |
| --- | --- | --- |
| `/task/{}/complete` | ApprovalTaskDetail | — |
| `/task/{}/reject` | ApprovalTaskDetail | — |
| `/processplatform/service/processing/data/work/{}` | ApprovalTaskDetail | — |
| `/attendance/appeal/audit` | AttendanceApp | — |
| `/attendance/assemble/control/attendanceappealInfo/audit` | AttendanceApp | — |
| `/attendance/assemble/control/attendanceappealInfo/check` | AttendanceApp | — |
| `/attendance/assemble/control/attendanceappealInfo/appeal/{}` | AttendanceApp | — |
| `/attendance/assemble/control/attendanceappealInfo/archive/{}` | AttendanceApp | — |
| `/attendance/assemble/control/attendancesetting/enable/type` | AttendanceApp | — |
| `/attendance/assemble/control/v2/detail/statistic/export/filter` | AttendanceApp | — |
| `/calendar_assemble_control/event/single/{}` | CalendarApp | — |
| `/calendar_assemble_control/event/after/{}` | CalendarApp | — |
| `/calendar_assemble_control/event/all/{}` | CalendarApp | — |
| `/calendar_assemble_control/event/update/single/{}` | CalendarApp | — |
| `/calendar_assemble_control/event/update/after/{}` | CalendarApp | — |
| `/calendar_assemble_control/event/update/all/{}` | CalendarApp | — |
| `/calendar_assemble_control/event/manage` | CalendarApp | — |
| `/calendar_assemble_control/calendar/{}` | CalendarApp | — |
| `/calendar_assemble_control/setting` | CalendarApp | — |
| `/calendar_assemble_control/message` | CalendarApp | — |
| `/calendar_assemble_control/calendar/list/filter` | CalendarApp | — |
| `/calendar_assemble_control/event/list/filter/sample` | CalendarApp | — |
| `/calendar_assemble_control/event/list/filter/sample/manager` | CalendarApp | — |
| `/calendar/calendar/create` | CalendarApp | — |
| `/calendar/core/entity/calendar/update` | CalendarApp | — |
| `/calendar/calendar/remove` | CalendarApp | — |
| `/calendar/core/entity/event/create` | CalendarApp | — |
| `/calendar/core/entity/event/update` | CalendarApp | — |
| `/calendar/core/entity/event/remove` | CalendarApp | — |
| `/calendar/event/create` | CalendarApp | — |
| `/calendar/event/update` | CalendarApp | — |
| `/calendar/event/remove` | CalendarApp | — |
| `/calendar_assemble_control/event/list/filter` | CalendarApp | — |
| `/file/assemble/control/file/upload` | ContentFilesView | — |
| `/document/filter/list/1/size/50/manager` | ContentReviewView, WorkbenchToday | — |
| `/document/publish/{}/review` | ContentReviewView | — |
| `/document/publish/{}` | ContentReviewView | — |
| `/document/publish/{}/cancel/review` | ContentReviewView | — |
| `/document/publish/{}/cancel` | ContentReviewView | — |
| `/jpush/create` | JPushApp | — |
| `/jpush/save/{}` | JPushApp | — |
| `/jpush/delete/{}` | JPushApp | — |
| `/jpush_assemble_control/device/bind` | JPushApp | — |
| `/jpush_assemble_control/device/admin/unbind/all/person` | JPushApp | — |
| `/jpush_assemble_control/device/unbind/{}/{}` | JPushApp | — |
| `/jpush/core/entity/device/create` | JPushApp | — |
| `/jpush_assemble_control/message/send` | JPushApp | — |
| `/jpush_assemble_control/message/test/send` | JPushApp | — |
| `/mpweixin/menu/test/send/to/{}` | JPushApp | — |
| `/jpush/assemble/control/device/bind` | JPushApp | — |
| `/message/mark_read/{}` | MessageCenterView | — |
| `/organization/assemble/control/person/list/filter/{}/size/{}` | OrgDirectoryView | — |
| `/person/detail/{}` | OrgDirectoryView, PersonDetailView | — |
| `/organization/assemble/control/person` | OrgDirectoryView | — |
| `/recycle/resume/{}` | RecycleApp | — |
| `/recycle/{}/delete` | RecycleApp | — |
| `/recycle/empty` | RecycleApp | — |
| `/recycle/0/delete` | RecycleApp | — |
| `/recycle/0/resume` | RecycleApp | — |
| `/queryview/search` | SearchApp | — |
| `/ftsearch/save/0` | SearchApp | — |
| `/ftsearch/delete/0` | SearchApp | — |
| `/processplatform/assemble/surface/work/list/my/paging/1/size/20` | StartedWorkView | — |

#### 1.3.2 有消费、无生产（56）

| 端点 | 消费方 |
| --- | --- |
| `/users/list` | AccountManagementView |
| `/processplatform/assemble/surface/read/list/my/paging/{}/size/{}` | ApprovalCcView |
| `/processplatform/assemble/surface/taskcompleted/list/my/paging/{}/size/{}` | ApprovalDoneView |
| `/processplatform/assemble/surface/worklog/list/workorworkcompleted/{}` | ApprovalDoneView, ApprovalTaskDetail |
| `/processplatform/service/processing/task/{}` | ApprovalTaskDetail |
| `/processplatform/assemble/surface/attachment/list/work/{}` | ApprovalTaskDetail |
| `/attendance/appeal/list` | AttendanceApp |
| `/calendar_assemble_control/setting/list/all` | CalendarApp |
| `/calendar_assemble_control/calendar/ismanager` | CalendarApp |
| `/calendar_assemble_control/setting/{}` | CalendarApp |
| `/calendar_assemble_control/setting/code/{}` | CalendarApp |
| `/calendar_assemble_control/setting/ismanager` | CalendarApp |
| `/calendar/assemble/control/calendar/detail/{}` | CalendarApp |
| `/calendar_assemble_control/calendar/follow/{}/cancel` | CalendarApp |
| `/calendar/core/entity/calendar/list/public` | CalendarApp |
| `/calendar/core/entity/calendar/list/my` | CalendarApp |
| `/calendar/core/entity/calendar/{}` | CalendarApp |
| `/calendar/core/entity/event/list/{}` | CalendarApp |
| `/calendar/calendar/list/my` | CalendarApp |
| `/calendar/calendar/list/public` | CalendarApp |
| `/calendar/calendar/{}` | CalendarApp |
| `/calendar_assemble_control/calendar/follow/{}` | CalendarApp |
| `/calendar_assemble_control/calendar/ismanager/calendar/{}` | CalendarApp |
| `/calendar/event/list/{}` | CalendarApp |
| `/cms/core/entity/column/list` | ContentChannelsView |
| `/cms/article/{}` | ContentDetailView, ContentDocumentsView |
| `/cms/article/list` | ContentDocumentsView |
| `/file/folder/list/top` | ContentFilesView |
| `/file/assemble/control/file/list/{}` | ContentFilesView |
| `/jpush_assemble_control/device/list/jpush` | JPushApp |
| `/jpush/template/list` | JPushApp |
| `/jpush/device/{}` | JPushApp |
| `/jpush/template/{}` | JPushApp |
| `/jpush/core/entity/template/{}` | JPushApp |
| `/jpush/device/list` | JPushApp |
| `/jpush_assemble_control/list/jpushs` | JPushApp |
| `/jpush_assemble_control/get/jpush/{}` | JPushApp |
| `/jpush/get/{}` | JPushApp |
| `/jpush/list` | JPushApp |
| `/jpush/core/entity/device/list` | JPushApp |
| `/jpush/core/entity/template/list` | JPushApp |
| `/jpush/assemble/control/config` | JPushApp |
| `/jpush_assemble_control/get/control/config` | JPushApp |
| `/jpush_assemble_control/list/control/apps` | JPushApp |
| `/jpush_assemble_control/device/check/{}/{}/{}` | JPushApp |
| `/jpush_assemble_control/device/unbind/new/{}/{}/{}` | JPushApp |
| `/jpush_assemble_control/device/config/push/type` | JPushApp |
| `/message/unread/count/{}` | MessageCenterView, WorkbenchToday |
| `/message/assemble/communicate/instant/list/currentperson/count/{}/desc` | MessageCenterView, WorkbenchToday |
| `/org/team/members` | MyTeamView |
| `/departments/tree` | MyTeamView, OrgDirectoryView |
| `/recycle/list` | RecycleApp |
| `/processplatform/service/processing/get/{}` | StartedWorkView |
| `/processplatform/service/processing/task/{}/urge` | StartedWorkView |
| `/processplatform/assemble/surface/task/list/my/paging/{}/size/{}` | WorkbenchToday, WorkbenchTodo |
| `/processplatform/assemble/surface/work/count/currentperson` | WorkbenchToday |

> 移动端未做端点级孤儿分析：页面调用的是服务方法，需先补齐服务层映射（见 5. 局限）。

## 2. 后端 API 消费清单

### 2.1 总量口径

| 来源 | 条目 | 去重 method+path |
| --- | ---: | ---: |
| axum 路由注册（616 个 .rs 文件） | 1679 | 1662（1408 个不同路径） |
| `crates/mcp_server/src/generated_routes.rs`（MCP legacy 工具表，自动生成） | 3244 | 3241 |
| 并集（报告采用的匹配基准） |  | **3270** |
| 前端 API 层定义（3 个文件） | 259 | 259 |
| 页面实际调用（去重） | 136 | 136 |

方法分布（axum）：GET 852 / POST 538 / PUT 168 / DELETE 120 / PATCH 1。

> 注意：`generated_routes.rs` 是 MCP 工具定义表，不必然参与 HTTP 分发；其中有 **1608** 条 method+path 不在 axum 注册表中。本报告用并集做匹配（对前端最宽松），并单列严格 axum 结论。

### 2.2 前端 API 层对后端的覆盖率

| 指标 | 数量 | 比例 |
| --- | ---: | ---: |
| API 层定义端点 | 259 | 100% |
| 精确匹配后端 | 160 | 61.8% |
| 路径存在但方法不一致 | 15 | 5.8% |
| 后端完全无对应路径 | 84 | 32.4% |
| 被前端触及的后端端点（并集） | 185 | 5.7%（185/3270） |

分母说明：后端有 3270 个端点而前端只定义 259 个，所以 5.7% 是“后端供给远大于前端消费”的度量，不代表前端质量；更可操作的是上面 61.8%/5.8%/32.4% 的三分。

严格 axum-only 复算（对 99 条非精确匹配记录）：仅 2 条匹配、7 条方法不一致、90 条无匹配 → API 层的大部分端点要么只存在于 MCP legacy 表，要么根本不存在。

### 2.3 未被消费的后端端点（按业务域，Top 20）

| 业务域前缀 | 未被消费 | 是否值得接 | 建议归属 |
| --- | ---: | --- | --- |
| processplatform/assemble | 932 | 否，按需（legacy 表单/流程设计面巨大，只接当前页面用到的） | backend-api |
| organization/assemble | 318 | 是，组织管理闭环优先（person/unit/group/identity/role） | org-admin |
| attendance/assemble | 227 | 部分是（打卡、统计、申诉） | backend-api |
| processplatform/service | 184 | 部分是（task/work 分页、待办已办） | backend-api |
| general/assemble | 98 | 部分是（附件、字典、系统参数） | backend-api |
| data/document | 55 | 是（内容中心文档/目录） | backend-api |
| surface/appdict | 51 | 部分（应用字典） | backend-api |
| message/assemble | 39 | 是（站内信、IM） | backend-api |
| person/list | 32 | 是 | org-admin |
| unit/list | 32 | 是 | org-admin |
| cms/core | 31 | 部分（栏目、文章） | backend-api |
| query/service | 31 | 部分（查询视图后端） | backend-api |
| cms/assemble | 24 | 部分 | backend-api |
| file/assemble | 24 | 是（文件/回收站） | backend-api |
| hotpic/assemble | 20 | 否 | backend-api |
| correlation/service | 18 | 否 | backend-api |
| appinfo/list | 17 | 否 | backend-api |
| group/list | 17 | 是（群组） | org-admin |
| identity/list | 14 | 是（身份） | org-admin |
| person/empower | 13 | 是（人员权限） | org-admin |

其余约 3000 条大多只在 MCP legacy 表中，属于 MCP 工具面而非 Web UI 目标，不建议逐个接。

### 2.4 方法不一致（15 条，前端调用 → 后端实际）

| 前端端点（file:line） | 后端已注册方法 |
| --- | --- |
| UPLOAD /attachment2/upload（index.ts:430） | GET/PUT/DELETE |
| POST /cache/commonscript/flush（index.ts:392） | GET |
| POST /cache/config/flush（index.ts:393） | GET |
| POST /correlation/core/express/sync（index.ts:371） | GET |
| DELETE /correlation/service/processing/delete/{}（index.ts:374） | POST |
| PUT /correlation/service/processing/save/{}（index.ts:376） | POST |
| DELETE /correlation/service/processing/unlink/{}/{}/{}/{}（index.ts:379） | POST |
| POST /document/batch（index.ts:587） | DELETE/GET |
| POST /document/draft/list/paging/{}/{}（index.ts:584） | PUT |
| UPLOAD /file/assemble/control/file/upload（index.ts:267） | GET/POST/DELETE |
| PUT /jpush/core/entity/template/{}（index.ts:358） | GET |
| POST /organization/assemble/control/export/export/all（index.ts:121） | GET |
| POST /organization/assemble/control/group/{}/add/member（index.ts:86） | PUT/GET |
| POST /organization/assemble/control/group/{}/delete/member（index.ts:88） | PUT/DELETE/GET |
| GET /organization/assemble/control/person/list/like（index.ts:116） | PUT/POST |

（`oa4rust/frontend/packages/apis/src/index.ts`。）

## 3. 前端需要但后端没有的能力

### 3.1 后端完全没有注册的能力（按业务域）

| 能力 | 前端证据 | 后端现状 | 优先级 | 归属 |
| --- | --- | --- | --- | --- |
| 查询视图执行/表格/统计 | `queryViewApi` 18 个端点，index.ts:486-506；移动端 browse.vue:91 调 execute | axum 只有 `POST /queryview/search`、`GET /queryview/flag/{view_flag}/definition/{query_flag}`（cms_assemble_control/src/routes.rs:235-236）；其余路径只出现在鉴权白名单 constants.rs:221-295 和 MCP legacy 表 | **P0** | backend-api |
| 门户设计器 | portalApi 8 个：page create/save/delete/list、script list、surface page/widget，index.ts:214-228 | 后端无 designer 路由（grep 0 命中） | P1 | backend-api |
| 程序管理中心 | programCenterApi 34 个：agent/appstyle/captcha/config/dict/market/schedule/deploy/module/错误日志/第三方登录码，index.ts:516-570 | 后端无对应注册 | P1 | backend-api |
| 流程设计器 | processApi 6 个：designer/process CRUD+export、bam/period，index.ts:194-201 | 后端无对应注册 | P1 | backend-api |
| 消息 IM | messageApi 3 个：会话列表/已读、发消息，index.ts:238-254；imApi 1 个 index.ts:316 | 后端无对应注册 | P1 | backend-api |
| 组织导出 | POST /organization/assemble/control/export/export/all（index.ts:121） | 后端只有 GET（方法不一致） | P1 | org-admin |
| 群组嵌套查询 | GET /organization/assemble/control/group/{}/sub/nested、sup/nested（index.ts:82,84） | 后端无匹配 | P1 | org-admin |
| 收藏删除 | 移动端 collect.vue:58 `DELETE /program/collect/delete/{}` | 后端无 `/program/collect` 路由（grep 0） | **P0** | mobile-fixer |
| 控制台/资源/导入/导出/匿名字典 | /console/list、/sysresource/list、/importmodel/id/{}/execute、/export/result/flag/{}、/anonymous/surface/appdict/{}（index.ts:399/411/417/423/437） | 后端无匹配 | P2 | backend-api |
| JPush 模板清单 | GET /jpush_assemble_control/template/list（index.ts:361） | 后端无匹配（另有 PUT /jpush/core/entity/template/{} 方法不一致） | P2 | backend-api |

### 3.2 后端存在但契约不一致（15 条）

见 2.4。重点：

- `UPLOAD` 类（attachment2、file、general）前端按 multipart 上传，后端注册的是 GET/POST/DELETE 组合 → 需统一为 POST multipart。
- `POST /cache/*/flush` 对后端 `GET`：如果前端改按 GET 调用，清缓存会变成可被预取/CSRF 的 GET 副作用 → **后端应改为 POST**（P1，backend-api）。
- `/correlation/*` 4 条：前端 DELETE/PUT，后端 POST。
- 组织 4 条：导出、加/删成员、人员模糊查询。

### 3.3 从按钮/表单/空态与 501 面推断的能力缺口

- `oa4rust/frontend/apps/desktop/src/views/Settings.real-config.test.ts:13` 断言源码不再含 `暂未启用（后端 501）` → 曾有后端 501 占位，已转真实消费。
- 后端当前仍显式返回 501 的 fail-loud 面（不是假成功）：
  - 文件配置族：`crates/file_assemble_control/src/lib.rs:5570`（注释：无配置存储引擎 → 显式 501 + warn）。
  - 转换/预览/发票/URL 拉取/批量打包：`crates/processplatform_assemble_surface/src/lib.rs:26258`；PDF 无 CJK 字体：同文件 :26453。
  - 统一错误映射：`crates/shared/src/response.rs:432`（AppError::NotImplemented → 501）、`crates/shared/src/error.rs:205`。
- 这些端点前端按钮/表单可用但后端必然 501 → 若要闭环，属于 backend-api 的待实现能力清单（P1/P2，按页面是否可达排序）。

## 4. 优先级与建议归属

### P0（阻断核心业务或线上 404）

1. queryview 执行族：补 axum 路由或改前端调用（移动端 browse.vue:91、queryViewApi 18 条）→ backend-api。
2. 收藏删除 `DELETE /program/collect/delete/{}`（移动端 collect.vue:58）→ mobile-fixer（后端无此路由；要么补，要么去掉按钮并给空态说明）。
3. 组织导出、群组成员加/删方法不一致 → org-admin。

### P1（核心业务未闭环）

4. `POST /cache/*/flush` 的 GET 副作用 → backend-api。
5. correlation 4 条、document 2 条、jpush 1 条方法不一致 → backend-api。
6. program 管理中心 34 条、portal 设计器 8 条、流程设计器 6 条、消息 IM 4 条 → backend-api（按桌面端是否有可达入口排序）。
7. 组织管理：person/unit/group/identity/role 闭环（318 条未消费中优先接核心 CRUD）→ org-admin。
8. 文件配置族与转换/预览的 501 面 → backend-api。

### P2（按需/清理）

9. 其余 legacy 端点不逐个接；在 MCP 工具表与 axum 注册表之间做一次差异收敛（1608 条只在 MCP 表）→ backend-api。
10. 63 条有生产无消费的写入端点：逐条判断是“死写入”还是“其他页面/客户端消费” → 各页面归属方。
11. 60 条有消费无生产的读取端点：确认数据来源（种子数据/后台任务/其他客户端）→ backend-api。
12. 移动端服务层映射补齐后重跑一次端点级孤儿分析 → mobile-fixer。

## 5. 局限与复现

- 纯静态分析，未启动服务做运行时验证；方法不一致可能被网关重写或后端兼容层吸收。
- axum 路由表对超大文件 `crates/processplatform_assemble_surface/src/lib.rs` 未能完整读取，另有 6 条 `.route(...)` 语句无法解析（attendance_assemble_control/src/routes.rs:11,13、calendar_assemble_control/src/routes.rs:156、shared/src/middleware/body_limit.rs:102、backend/src/lib.rs:92）→ axum 数字是下限。
- `generated_routes.rs` 是 MCP 工具表，是否参与 HTTP 分发需 backend-api 确认；本报告同时给了并集与 axum-only 两种口径。
- 服务对象到端点的回解是启发式的；移动端 `queryviewApi` 等定义在 `oa4rust/mobile/src/services/index.ts:377-391`。
- 中间产物（路由表 ndjson、页面端点 json、逐项匹配表）在 `Temp/lifecycle-audit/` 下，未入库。

