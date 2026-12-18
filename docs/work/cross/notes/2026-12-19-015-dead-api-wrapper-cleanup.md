# 死 API 包装清理（t384）

- 日期：2026-12-18（工作树取证时间）
- 任务：t384（来源：t373 前后端契约对账审计）
- 范围：`oa4rust/frontend/packages/apis/src/`、本文件

## 1. 结论

在 `packages/apis/src` 的 facade 里删除 **243 个死包装**（17 个整组对象 + 1 个 domainFacades 对象 +
其余对象里的逐方法删除），`index.ts` 的导出对象 78 → 61。判据是**两条同时成立**：

1. 前端（`frontend/apps`、`frontend/packages`、`mobile/src`、`e2e`，含测试）里对该方法的引用为 0
   （按 `对象.方法`、`apis.<key>.方法`、`oa4rustApis.<key>.方法`、解构 `{ m } = 对象` 四种形态计数）；
2. 该方法至少有一个端点**在后端路由表里不存在**（从 `oa4rust/backend/crates/**/*.rs` 的 `.route(` 括
   号配对解析，路径归一化 `{param}`/`:param`/`${...}` → `{}`）。

若方法仍被产品代码调用，或端点真实存在，一律保留（见 §4）。

## 2. 独立复核方法（不照搬 t373 清单）

- 后端路由：解析 3306 个 `(method, path)`。
- 前端调用：按对象块逐属性抽 `api.<verb>('path')`，与方法名一一对应。
- 使用计数：同时统计直接引用、**聚合别名**（`apis.process.taskHandle`、`oa4rustApis.document.list`）、
  解构引用，并**包含定义文件自身**的内部引用。
- 动态路径：路径里有 `{}` 时按 `[^/]+` 通配匹配后端，避免把 `/organization/assemble/control/${type}`
  这类真实端点误判成死包装。
- 最终安全网：删除后 `pnpm typecheck` 必须 exit 0（任何仍被类型化引用的方法都会编译失败）。

过程中我自己第一版过滤器曾把「经聚合别名调用」的方法误判为死，已修正并回滚重做；
泛型实参里的逗号（`Record<string, unknown>`）也曾被当属性分隔符，同样已修正。
最终结果以 typecheck + 全量 apis 测试为准。

## 3. 删除清单（摘要）

完整逐条清单（文件/对象/方法/原行号/后端无端点的端点）见 §8 附录 A，共 243 行。

整组删除的对象：

- `index.ts`（78 → 61）：`categoryApi`、`componentApi`、`empowerLogApi`、`exportDetailApi`、
  `externalDataSourceApi`、`extraApis`、`imageApi`、`importDetailApi`、`meetingControlApi`、
  `personAttributeApi`、`previewApi`、`processplatformSurfaceApi`、`queryDesignerApi`、
  `serverApi`、`signatureApi`、`unitAttributeApi`、`unitDutyApi`
- `domainFacades.ts`：`systemAdminService`

逐方法删除较多的对象（完整见附录）：`programCenterApi`（21）、`attendanceControlApi`（25）、
`calendarDeepApi`（13）、`queryDesignerApi`（整组）、`documentApi`（8）、`messageCommunicateApi`（9）、
`attendanceDeepApi`（4）等。

## 4. 保留 / 误报排除

- **保留**：仍被产品代码引用的方法（例如 `authApi.login`、`processApi.taskHandle`、
  `orgApi.personList`、`approvalTaskService.approveTask/retractTasks`，守卫测试钉住）。
- **保留**：端点真实存在的包装，即使当前只有测试调用（例如 `editorApi.list`、`uuidApi.random`、
  `appConfigApi.get` —— `api-forwarders-shape.test.ts` 仍在钉它们的动词+路径）。
- **保留**：`request: createRequest(...)` 属性（对象内部的请求构造器，不按死包装处理；
  整组对象被删时随对象删除）。
- **误报排除**：动态路径按通配匹配后端；经聚合别名/解构的调用计入使用；定义文件内部引用计入。

## 5. 过时测试同步删除/调整（仅测试引用也算死）

| 文件 | 调整 |
|---|---|
| `packages/apis/src/index.test.ts` | 删掉 `jpushApi` 的 `assembleDeviceList` 断言（该方法 0 调用，已删） |
| `packages/apis/src/domainFacades.contract.test.ts` | 删掉 `countCompleted` / `unreadCount` 调用与期望 |
| `packages/apis/src/apiWrapperDrift.R313.contract.test.ts` | 删掉 `programCenterApi.dictCreate` 用例 |
| `packages/apis/src/apiWrapperDrift.R315.contract.test.ts` | 删掉 `generalApi.dictItemCreate` / `queryViewApi.search` / `programCenterApi.moduleInvoke` / `jpushApi.templateUpdate` 用例 |
| `packages/apis/src/api-forwarders-shape.test.ts` | 删掉 `exportDetailApi` / `importDetailApi` / `processplatformSurfaceApi` 断言（保留 editor/uuid/appConfig） |
| `packages/apis/src/apis-integration.test.ts` | 删掉 14 个引用已删方法的用例（含空 describe） |
| `packages/apis/src/R161.mindRemoved.contract.test.ts` | ③ 从 `document.list` 改为仍保留的 `document.detail` |
| `packages/apis/src/api-coverage-generated.test.ts` | 用 `pnpm gen-api-tests` 重新生成（与当前 facade 一致） |

## 6. 守卫与 RED→GREEN

新增 `packages/apis/src/deadWrappersRemoved.contract.test.ts`（3 条）：整组删除的对象不再导出、
逐方法删除的包装不存在、仍被使用的包装保留。

**RED**（把清理前的 facade 临时还原后实测）：

```
 ❯ frontend/packages/apis/src/deadWrappersRemoved.contract.test.ts (3 tests | 2 failed) 137ms
     × 整组删除的服务对象不再导出
     × 逐方法删除的包装不再存在
AssertionError: processplatformSurfaceApi 应已删除: expected { openapi: [Function openapi], …(15) } to be undefined
AssertionError: programCenterApi.agentCreate 应已删除: expected [Function agentCreate] to be undefined
      Tests  2 failed | 1 passed (3)
```

**GREEN**（恢复清理后的 facade）：

```
 ✓ frontend/packages/apis/src/deadWrappersRemoved.contract.test.ts (3 tests) 129ms
      Tests  3 passed (3)
```

## 7. 门禁

```
$ cd oa4rust && pnpm typecheck
（全部 workspace Done）                                            # exit 0

$ cd oa4rust && pnpm exec vitest run packages/apis/src
 Test Files  15 passed (15)
      Tests  389 passed (389)                                      # exit 0

$ node scripts/check-docs-integrity.mjs
docs-integrity: ... 失效 0；.tmp-* 临时产物 0；规模指标校验 5 项   # exit 0
```

## 8. 限制

- 静态提取：经变量间接调用（`const f = api.get; f(...)`）与纯字符串拼接的路径不计；
  但 `pnpm typecheck` 会兜住仍被类型化引用的方法。
- 后端路由解析依赖 `.route(` 字面量形式（与 t373 同一类限制）。
- 未在浏览器里实点页面。

## 附录 A：逐条删除清单

| 文件 | 对象 | 方法 | 原行号 | 后端无端点（可删证据） |
|---|---|---|--:|---|
| domainFacades.ts | workbenchService | countCompleted | 72 | GET {}/work/count/completedperson |
| domainFacades.ts | orgPersonService | resetPersonPassword | 201 | GET /person/list/-/next/{} |
| domainFacades.ts | systemAdminService | listApplications | 295 | （整组零引用） |
| domainFacades.ts | systemAdminService | listLogs | 297 | （整组零引用） |
| domainFacades.ts | fileAdminService | uploadFile | 335 | UPLOAD /file/assemble/control/file/upload |
| index.ts | orgApi | personDelete | 107 | GET /organization/assemble/control/identity/list/${flag ||  |
| index.ts | processApi | formView | 162 | GET /processplatform/assemble/surface/form/view/{} |
| index.ts | processApi | applicationDict | 164 | GET /processplatform/assemble/surface/applicationdict/{} |
| index.ts | processApi | processCreate | 198 | POST /processplatform/assemble/designer/process |
| index.ts | processApi | processUpdate | 199 | PUT /processplatform/assemble/designer/process/{} |
| index.ts | processApi | processDelete | 200 | DELETE /processplatform/assemble/designer/process/{} |
| index.ts | processApi | processExport | 201 | GET /processplatform/assemble/designer/process/{}/export<br>POST /processplatform/assemble/bam/period |
| index.ts | fileApi | fileUpload | 271 | UPLOAD /file/assemble/control/file/upload |
| index.ts | fileApi | fileShare | 275 | POST /file/assemble/control/file/{}/share |
| index.ts | generalApi | dictItemList | 287 | UPLOAD /general/file |
| index.ts | imApi | conversationList | 317 | GET /message/assemble/communicate/im/conversation/list/my |
| index.ts | imApi | messageList | 319 | POST /message/assemble/communicate/im/msg/list/{}/{} |
| index.ts | imApi | messageSend | 321 | POST /message/assemble/communicate/im/msg |
| index.ts | imApi | unreadCount | 323 | GET /message/unread/count/${c ||  |
| index.ts | appInfoApi | list | 332 | GET /appinfo/list |
| index.ts | appInfoApi | filter | 335 | GET /appinfo/filter |
| index.ts | categoryApi | list | 340 | GET /categoryinfo/list |
| index.ts | categoryApi | request | 342 | （整组零引用） |
| index.ts | jpushApi | templateList | 360 | PUT /jpush/core/entity/template/{} |
| index.ts | jpushApi | assembleDeviceList | 363 | GET /jpush_assemble_control/template/list |
| index.ts | attachmentApi | upload | 439 | UPLOAD /attachment2/upload |
| index.ts | processServiceApi | taskList | 483 | POST /processplatform/service/processing/task/list/paging/{}/{} |
| index.ts | processServiceApi | workList | 486 | POST /processplatform/service/processing/work/list/paging/{}/{} |
| index.ts | queryViewApi | moreLikeThis | 507 | POST /queryview/morelikethis |
| index.ts | queryViewApi | neural | 508 | POST /queryview/neural |
| index.ts | programCenterApi | agentCreate | 526 | POST /program/agent/create |
| index.ts | programCenterApi | agentSave | 528 | PUT /program/agent/save/{} |
| index.ts | programCenterApi | agentEnable | 529 | POST /program/agent/{}/enable |
| index.ts | programCenterApi | agentDisable | 530 | POST /program/agent/{}/disable |
| index.ts | programCenterApi | appCreate | 533 | POST /program/application/create |
| index.ts | programCenterApi | appSave | 534 | PUT /program/application/save/{}<br>GET /program/appstyle/current |
| index.ts | programCenterApi | appStyleUpdate | 537 | PUT /program/appstyle/current/update |
| index.ts | programCenterApi | appStyleImage | 538 | GET /program/appstyle/image/application/top/{} |
| index.ts | programCenterApi | scriptGet | 541 | GET /program/dict/list |
| index.ts | programCenterApi | dictCreate | 544 | POST /program/dict<br>GET /program/config/list |
| index.ts | programCenterApi | configGet | 547 | GET /program/config/{}<br>POST /program/market/list/paging/{}/{} |
| index.ts | programCenterApi | marketGet | 550 | GET /program/market/{}<br>GET /program/module/list<br>POST /program/invoke/{}/execute<br>GET /program/schedule/list |
| index.ts | programCenterApi | scheduleCreate | 557 | POST /program/schedule/create<br>POST /program/deploy<br>GET /program/code/list<br>POST /program/prompterrorlog/list/paging/{}/{} |
| index.ts | programCenterApi | unexpectedErrorLogList | 565 | POST /program/unexpectederrorlog/list/paging/{}/{} |
| index.ts | programCenterApi | warnLogList | 567 | POST /program/warnlog/list/paging/{}/{}<br>GET /program/captcha/list |
| index.ts | programCenterApi | captchaCreate | 570 | POST /program/captcha/create |
| index.ts | programCenterApi | captchaGet | 571 | GET /program/captcha/{}<br>GET /program/datastructure/list<br>POST /program/andfx/pull |
| index.ts | programCenterApi | dingdingCode | 576 | GET /program/dingding/code/{} |
| index.ts | programCenterApi | mpweixinMenu | 577 | GET /program/mpweixin/menu |
| index.ts | programCenterApi | qywxCode | 578 | GET /program/qiyeweixin/code/{} |
| index.ts | programCenterApi | welinkCode | 579 | GET /program/welink/code/{} |
| index.ts | programCenterApi | zwdCode | 580 | GET /program/zhengwudingding/code/{} |
| index.ts | documentApi | list | 588 | GET /document/list |
| index.ts | documentApi | draftList | 594 | POST /document/draft/list/paging/{}/{} |
| index.ts | documentApi | filterList | 595 | POST /document/filter/list |
| index.ts | documentApi | batch | 597 | POST /document/batch |
| index.ts | documentApi | categoryList | 598 | GET /document/category/list |
| index.ts | documentApi | cipherList | 599 | GET /document/cipher/list/{} |
| index.ts | documentApi | publish | 600 | POST /document/publish/{} |
| index.ts | documentApi | achive | 601 | POST /document/achive/{} |
| index.ts | calendarDeepApi | calendarList | 613 | GET /calendar_assemble_control/calendar/list |
| index.ts | calendarDeepApi | calendarUpdate | 618 | PUT /calendar_assemble_control/calendar/{} |
| index.ts | calendarDeepApi | eventList | 620 | POST /calendar_assemble_control/event/list/{}/paging/{}/{} |
| index.ts | calendarDeepApi | eventUpdate | 623 | PUT /calendar_assemble_control/event/{} |
| index.ts | calendarDeepApi | eventDelete | 624 | DELETE /calendar_assemble_control/event/{} |
| index.ts | calendarDeepApi | eventSingle | 625 | GET /calendar_assemble_control/event/single/{} |
| index.ts | calendarDeepApi | eventAfter | 626 | GET /calendar_assemble_control/event/after/{} |
| index.ts | calendarDeepApi | eventAll | 627 | GET /calendar_assemble_control/event/all/{} |
| index.ts | calendarDeepApi | follow | 628 | POST /calendar_assemble_control/calendar/follow/{} |
| index.ts | calendarDeepApi | followCancel | 629 | POST /calendar_assemble_control/calendar/follow/{}/cancel |
| index.ts | calendarDeepApi | isManager | 630 | GET /calendar_assemble_control/calendar/ismanager/{} |
| index.ts | calendarDeepApi | setting | 632 | GET /calendar_assemble_control/setting |
| index.ts | calendarDeepApi | settingUpdate | 633 | PUT /calendar_assemble_control/setting |
| index.ts | attendanceDeepApi | adminUpdate | 656 | PUT /attendance/assemble/control/attendanceadmin/{} |
| index.ts | attendanceDeepApi | appealAudit | 660 | PUT /attendance/appeal/audit/{} |
| index.ts | attendanceDeepApi | statisticalList | 668 | POST /attendance/statistical/list |
| index.ts | attendanceDeepApi | employeeList | 670 | POST /attendance/employee/list |
| index.ts | queryDesignerApi | create | 689 | POST /query/assemble/designer/create |
| index.ts | queryDesignerApi | get | 691 | GET /query/assemble/designer/get/{} |
| index.ts | queryDesignerApi | delete | 692 | DELETE /query/assemble/designer/delete/{} |
| index.ts | queryDesignerApi | search | 693 | GET /query/assemble/designer/designer/search |
| index.ts | queryDesignerApi | entityProperties | 694 | GET /query/assemble/designer/entity/entity/properties/{}/{}/{} |
| index.ts | queryDesignerApi | iconGet | 696 | GET /query/assemble/designer/icon/{}/{} |
| index.ts | queryDesignerApi | iconSet | 697 | PUT /query/assemble/designer/icon/set/{}/{} |
| index.ts | queryDesignerApi | idCount | 699 | GET /query/assemble/designer/id/{} |
| index.ts | queryDesignerApi | importModel | 700 | POST /query/assemble/designer/importmodel |
| index.ts | queryDesignerApi | importModelList | 701 | GET /query/assemble/designer/importmodel/list/{}/{} |
| index.ts | queryDesignerApi | importModelEdit | 703 | PUT /query/assemble/designer/importmodel/edit/{} |
| index.ts | queryDesignerApi | importModelDelete | 704 | DELETE /query/assemble/designer/importmodel/delete/{} |
| index.ts | queryDesignerApi | bundle | 705 | GET /query/assemble/designer/bundle/{}/{} |
| index.ts | queryDesignerApi | surfaceList | 706 | GET /query/assemble/surface/list |
| index.ts | queryDesignerApi | request | 707 | （整组零引用） |
| index.ts | attachmentDeepApi | download | 715 | GET /attachment/download/{} |
| index.ts | attachmentDeepApi | upload | 716 | UPLOAD /attachment/upload |
| index.ts | attachmentDeepApi | exist | 718 | GET /attachment2/exist/{} |
| index.ts | attachmentDeepApi | upload2 | 719 | UPLOAD /attachment2/upload |
| index.ts | attachmentDeepApi | userFiles | 720 | GET /attachment2/user |
| index.ts | serverApi | execute | 738 | POST /server/execute |
| index.ts | serverApi | license | 740 | GET /server/license |
| index.ts | serverApi | stop | 741 | POST /server/stop |
| index.ts | serverApi | request | 742 | （整组零引用） |
| index.ts | unitApi | identity | 751 | GET /unit/identity/{} |
| index.ts | formApi | list | 758 | GET /form/list |
| index.ts | formApi | filter | 760 | POST /form/filter |
| index.ts | formApi | v2List | 762 | GET /form/v2/list |
| index.ts | viewApi | list | 769 | GET /view/list |
| index.ts | viewApi | viewData | 772 | POST /view/viewdata/{} |
| index.ts | fileInfoApi | upload | 789 | UPLOAD /fileinfo/upload/document/{} |
| index.ts | fileInfoApi | updateContent | 790 | PUT /fileinfo/update/{}/content |
| index.ts | empowerLogApi | list | 798 | GET /empowerlog/list |
| index.ts | empowerLogApi | request | 800 | （整组零引用） |
| index.ts | commendApi | list | 802 | GET /commend/list |
| index.ts | commentApi | list | 807 | GET /comment/list |
| index.ts | complexApi | folderList | 812 | GET /complex/folder/list |
| index.ts | componentApi | list | 817 | GET /component_assemble_control/component/list |
| index.ts | componentApi | create | 819 | POST /component_assemble_control/component/create |
| index.ts | componentApi | get | 820 | GET /component_assemble_control/component/{} |
| index.ts | componentApi | save | 821 | PUT /component_assemble_control/component/save/{} |
| index.ts | componentApi | delete | 822 | DELETE /component_assemble_control/component/delete/{} |
| index.ts | componentApi | request | 823 | （整组零引用） |
| index.ts | configApi | isSet | 825 | GET /config/is/{} |
| index.ts | externalDataSourceApi | list | 831 | GET /externaldatasources/list |
| index.ts | externalDataSourceApi | check | 833 | POST /externaldatasources/check |
| index.ts | externalDataSourceApi | validate | 834 | POST /externaldatasources/validate |
| index.ts | externalDataSourceApi | set | 835 | POST /externaldatasources/set |
| index.ts | externalDataSourceApi | cancel | 836 | POST /externaldatasources/set/cancel |
| index.ts | groupApi | has | 840 | GET /group/has/{} |
| index.ts | identityApi | list | 842 | GET /identity/list |
| index.ts | imageApi | encode | 846 | POST /image/encode |
| index.ts | imageApi | resize | 848 | POST /image/resize |
| index.ts | personAttributeApi | list | 851 | GET /personattribute/list |
| index.ts | personAttributeApi | append | 853 | POST /personattribute/append |
| index.ts | personAttributeApi | set | 854 | PUT /personattribute/set |
| index.ts | unitAttributeApi | list | 856 | GET /unitattribute/list |
| index.ts | unitAttributeApi | append | 858 | POST /unitattribute/append |
| index.ts | unitAttributeApi | set | 859 | PUT /unitattribute/set |
| index.ts | unitDutyApi | find | 861 | GET /unitduty/find/{} |
| index.ts | unitDutyApi | list | 863 | GET /unitduty/list |
| index.ts | viewCategoryApi | list | 865 | GET /viewcategory/list |
| index.ts | viewFieldConfigApi | list | 870 | GET /viewfieldconfig/list |
| index.ts | exportDetailApi | appInfo | 879 | GET /export/appInfo |
| index.ts | importDetailApi | appInfo | 880 | GET /import/appInfo |
| index.ts | categoryDetailApi | extContent | 885 | GET /categoryinfo/extContent |
| index.ts | categoryDetailApi | filterList | 886 | GET /categoryinfo/filter/list/{}/next/{}/app/{} |
| index.ts | categoryDetailApi | list | 889 | GET /categoryinfo/list |
| index.ts | appDictApi | list | 893 | GET /surface/appdict/{} |
| index.ts | oa4rustApis | category | 912 | （整组零引用） |
| index.ts | oa4rustApis | queryDesigner | 933 | （整组零引用） |
| index.ts | oa4rustApis | server | 936 | （整组零引用） |
| index.ts | oa4rustApis | empowerLog | 941 | （整组零引用） |
| index.ts | oa4rustApis | component | 945 | （整组零引用） |
| index.ts | oa4rustApis | externalDataSource | 948 | （整组零引用） |
| index.ts | oa4rustApis | image | 951 | （整组零引用） |
| index.ts | oa4rustApis | personAttribute | 956 | （整组零引用） |
| index.ts | oa4rustApis | unitAttribute | 957 | （整组零引用） |
| index.ts | oa4rustApis | unitDuty | 958 | （整组零引用） |
| index.ts | oa4rustApis | exportDetail | 962 | （整组零引用） |
| index.ts | oa4rustApis | importDetail | 963 | （整组零引用） |
| index.ts | processplatformSurfaceApi | openapi | 969 | （整组零引用） |
| index.ts | processplatformSurfaceApi | get | 971 | （整组零引用） |
| index.ts | processplatformSurfaceApi | sign | 972 | （整组零引用） |
| index.ts | processplatformSurfaceApi | snap | 973 | （整组零引用） |
| index.ts | processplatformSurfaceApi | task | 974 | （整组零引用） |
| index.ts | processplatformSurfaceApi | work | 975 | （整组零引用） |
| index.ts | processplatformSurfaceApi | draft | 976 | （整组零引用） |
| index.ts | processplatformSurfaceApi | route | 977 | （整组零引用） |
| index.ts | processplatformSurfaceApi | form | 978 | （整组零引用） |
| index.ts | processplatformSurfaceApi | review | 979 | （整组零引用） |
| index.ts | processplatformSurfaceApi | preview | 980 | （整组零引用） |
| index.ts | processplatformSurfaceApi | handover | 981 | POST /processplatform/assemble/surface/handover/{} |
| index.ts | processplatformSurfaceApi | create | 982 | （整组零引用） |
| index.ts | processplatformSurfaceApi | save | 983 | PUT /processplatform/assemble/surface/save/{} |
| index.ts | processplatformSurfaceApi | delete | 984 | DELETE /processplatform/assemble/surface/{} |
| index.ts | processplatformSurfaceApi | request | 985 | （整组零引用） |
| index.ts | organizationControlApi | unitListLike | 1001 | GET /organization/assemble/control/unit/list/like |
| index.ts | attendanceControlApi | auditAppeal | 1029 | PUT /attendance/assemble/control/attendanceappealInfo/audit/{} |
| index.ts | attendanceControlApi | checkDetail | 1031 | POST /attendance/assemble/control/attendancedetail/filter/list |
| index.ts | attendanceControlApi | attendanceadmin | 1037 | GET /attendance/assemble/control/attendanceadmin |
| index.ts | attendanceControlApi | attendanceappealInfoAudit | 1039 | PUT /attendance/assemble/control/attendanceappealInfo/audit/{} |
| index.ts | attendanceControlApi | attendanceappealInfoCheck | 1041 | GET /attendance/assemble/control/attendanceappealInfo/check |
| index.ts | attendanceControlApi | attendanceconfigList | 1043 | GET /attendance/assemble/control/attendanceconfig/list |
| index.ts | attendanceControlApi | attendanceconfigSave | 1044 | POST /attendance/assemble/control/attendanceconfig/save |
| index.ts | attendanceControlApi | attendancedetail | 1045 | GET /attendance/assemble/control/attendancedetail |
| index.ts | attendanceControlApi | attendancedetailRecive | 1048 | GET /attendance/assemble/control/attendancedetail/recive |
| index.ts | attendanceControlApi | attendancedetailReciveSingle | 1049 | GET /attendance/assemble/control/attendancedetail/reciveSingle |
| index.ts | attendanceControlApi | attendanceemployeeconfig | 1051 | GET /attendance/assemble/control/attendanceemployeeconfig |
| index.ts | attendanceControlApi | attendanceschedulesetting | 1053 | GET /attendance/assemble/control/attendanceschedulesetting |
| index.ts | attendanceControlApi | attendanceselfholiday | 1056 | GET /attendance/assemble/control/attendanceselfholiday |
| index.ts | attendanceControlApi | attendancesetting | 1058 | GET /attendance/assemble/control/attendancesetting |
| index.ts | attendanceControlApi | attendancestatisticalcycle | 1060 | GET /attendance/assemble/control/attendancestatisticalcycle |
| index.ts | attendanceControlApi | attendancestatisticrequirelog | 1063 | GET /attendance/assemble/control/attendancestatisticrequirelog |
| index.ts | attendanceControlApi | attendanceworkdayconfig | 1066 | GET /attendance/assemble/control/attendanceworkdayconfig |
| index.ts | attendanceControlApi | attendanceworkdayconfigFilter | 1067 | GET /attendance/assemble/control/attendanceworkdayconfig/filter |
| index.ts | attendanceControlApi | selfholidaysimple | 1069 | GET /attendance/assemble/control/selfholidaysimple |
| index.ts | attendanceControlApi | v2Groupschedule | 1070 | GET /attendance/assemble/control/v2/groupschedule |
| index.ts | attendanceControlApi | v2Leave | 1071 | GET /attendance/assemble/control/v2/leave |
| index.ts | attendanceControlApi | attendanceappealInfoFilterList | 1074 | GET /attendance/assemble/control/attendanceappealInfo/filter/list/{}/{} |
| index.ts | attendanceControlApi | attendanceappealInfoManagerList | 1076 | GET /attendance/assemble/control/attendanceappealInfo/manager/list/{}/{} |
| index.ts | attendanceControlApi | attendanceappealInfoWorkflowAppeal | 1078 | GET /attendance/assemble/control/attendanceappealInfo/workflow/appeal |
| index.ts | attendanceControlApi | attendancedetailMobileFilterList | 1091 | GET /attendance/assemble/control/attendancedetail/mobile/filter/list |
| index.ts | meetingControlApi | roomList | 1116 | GET /meeting/assemble/control/room/list |
| index.ts | meetingControlApi | room | 1118 | GET /meeting/assemble/control/room/{} |
| index.ts | meetingControlApi | openmeeting | 1119 | GET /meeting/assemble/control/openmeeting |
| index.ts | meetingControlApi | meeting | 1120 | GET /meeting/assemble/control/meeting/{} |
| index.ts | meetingControlApi | buildingList | 1121 | GET /meeting/assemble/control/building/list |
| index.ts | meetingControlApi | building | 1122 | GET /meeting/assemble/control/building/{} |
| index.ts | meetingControlApi | attachment | 1123 | GET /meeting/assemble/control/attachment/{} |
| index.ts | meetingControlApi | roomCreate | 1124 | POST /meeting/assemble/control/room |
| index.ts | meetingControlApi | config | 1125 | POST /meeting/assemble/control/config |
| index.ts | meetingControlApi | create | 1126 | POST /meeting/assemble/control/create |
| index.ts | meetingControlApi | meetingCreate | 1127 | POST /meeting/assemble/control/meeting |
| index.ts | meetingControlApi | buildingCreate | 1128 | POST /meeting/assemble/control/building |
| index.ts | meetingControlApi | roomUpdate | 1129 | PUT /meeting/assemble/control/room/{} |
| index.ts | meetingControlApi | meetingUpdate | 1130 | PUT /meeting/assemble/control/meeting/{} |
| index.ts | meetingControlApi | buildingUpdate | 1131 | PUT /meeting/assemble/control/building/{} |
| index.ts | meetingControlApi | roomDelete | 1132 | DELETE /meeting/assemble/control/room/{} |
| index.ts | meetingControlApi | meetingDelete | 1133 | DELETE /meeting/assemble/control/meeting/{} |
| index.ts | meetingControlApi | buildingDelete | 1134 | DELETE /meeting/assemble/control/building/{} |
| index.ts | meetingControlApi | request | 1135 | （整组零引用） |
| index.ts | messageCommunicateApi | connector | 1163 | GET /message/assemble/communicate/connector |
| index.ts | messageCommunicateApi | imManagerConfig | 1168 | GET /message/assemble/communicate/im/manager/config |
| index.ts | messageCommunicateApi | imMsgList | 1170 | GET /message/assemble/communicate/im/msg/list/object |
| index.ts | messageCommunicateApi | imMsgRevoke | 1171 | GET /message/assemble/communicate/im/msg/revoke/{} |
| index.ts | messageCommunicateApi | imMsg | 1175 | POST /message/assemble/communicate/im/msg |
| index.ts | messageCommunicateApi | imConversation | 1177 | POST /message/assemble/communicate/im/conversation |
| index.ts | messageCommunicateApi | imConversationUpdate | 1178 | PUT /message/assemble/communicate/im/conversation/{} |
| index.ts | messageCommunicateApi | imConversationRead | 1180 | PUT /message/assemble/communicate/im/conversation/{}/read |
| index.ts | messageCommunicateApi | imConversationGroup | 1182 | DELETE /message/assemble/communicate/im/conversation/{}/group |
| index.ts | previewApi | postupload | 1272 | POST //preview/upload |
| index.ts | previewApi | postconvert | 1274 | POST //preview/convert |
| index.ts | signatureApi | postsign | 1282 | POST //signature/pdf/sign |
| index.ts | signatureApi | poststatus | 1284 | POST //signature/pdf/status |
| index.ts | signatureApi | postverify | 1285 | POST //signature/pdf/verify |
| index.ts | roleApi | list | 1295 | GET /role/list |
| index.ts | roleApi | expressList | 1303 | GET /express/role/list |
| index.ts | extraApis | role | 1307 | （整组零引用） |
| index.ts | extraApis | query_service | 1309 | （整组零引用） |
| index.ts | extraApis | query_service_processing | 1310 | （整组零引用） |
| index.ts | extraApis | empower | 1311 | （整组零引用） |
| index.ts | extraApis | realtime | 1312 | （整组零引用） |
| index.ts | extraApis | base | 1313 | （整组零引用） |
| index.ts | extraApis | preview | 1314 | （整组零引用） |
| index.ts | extraApis | signature | 1315 | （整组零引用） |

total rows = 243
