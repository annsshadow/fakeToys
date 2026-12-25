# oa4rust 越权读与假写别名去重总表

- 日期：2026-12-23
- 来源任务：t237 / t254 / t257 / t260 / t266 / t268 / t272（汇总任务 t283）
- 执行：api-contract-audit（只写文档，不改源码）
- 路径口径：全部为仓库相对路径；行号为静态核对值，标「待补/待复核」的项在修复前必须重新定位。

## 0. 口径与图例

- **越权读**：handler 无 Session，或有 Session 但无归属校验，可跨用户按 id 读到内容或元数据。
- **rbac 口径**：最长前缀匹配，未命中回退 `Authenticated`（`oa4rust/backend/crates/shared_http/src/middleware/rbac.rs:514-516`）。因此 rbac 写 `Authenticated` 只代表「需登录」，不代表有归属门。
- **定级**：
  - `P0` 未登录可读且无任何门（本表 0 条已证实）。
  - `P1` 内容型跨用户读（文档全文、文件字节、脚本源码、手机号等）。
  - `P2` 元数据/配置/跨租户可读，或 GET 执行真实写（CSRF 维度）。
  - `P3` 仅返回 id/创建/更新时间等存在性元数据，或同一只读 handler 被多方法映射的假写别名。
- **状态**：
  - `已修 <提交>`：有源码提交。
  - `已开 tNNN`：任务板已有后续任务。
  - `待办`：无任务、无提交。
  - `待确认`：批次结论之间覆盖关系不清，需复读。
  - `已撤回`：复核为误报。

## 1. P1 内容型越权读（去重后）

| 编号 | 模块 | 路由 | handler（file:line） | rbac | Session/归属门现状 | 类型 | 级 | 状态 | 来源 |
|---|---|---|---|---|---|---|---|---|---|
| IDOR-01 | cms_assemble_control | GET `/document/{id}/document/data` | `oa4rust/backend/crates/cms_assemble_control/src/lib.rs:9195-9203`（`.../processplatform_assemble_surface/src/routes.rs:569`） | Authenticated | 无 Session、无属主门；按 doc_id 返回全部字段值 | 内容 | P1 | 已修 t238（be9b2450b/b43d50863），改 `cms_gate_document_read` | t237 |
| IDOR-02 | cms_assemble_control | GET `/file/{flag}/appInfo/{appInfoFlag}/content` | `cms_assemble_control/src/lib.rs:3684-3691`（routes.rs:691） | Authenticated | 无 Session；按 app_id 返回 `content_base64` | 内容 | P1 | 已修 t238，改 `cms_gate_owned_read(creator)` | t237 |
| IDOR-03 | cms_assemble_control | GET `/script/{uniqueName}/app/{flag}/imported` | `cms_assemble_control/src/lib.rs:6170-6177`（routes.rs:734） | Authenticated | 无 Session；返回脚本源码 | 内容 | P1 | 已修 t238；遗留参数顺序问题（t275 ④） | t237 |
| IDOR-04 | organization_assemble_express | GET `/person/mobile/{flag}` | `oa4rust/backend/crates/organization_assemble_express/src/endpoints.rs:357` | Authenticated | 无 Session；按 id/姓名读手机号 | 内容 | P1 | 已修 t238（require_session + 本人/admin）；遗留存在性推断（t275 ③） | t237 |
| IDOR-05 | file_assemble_control | GET `/anonymous/file/{id}/download`；GET `/file/anonymous/file/{id}/download`（及 download/stream 委派） | `oa4rust/backend/crates/file_assemble_control/src/lib.rs:814`（routes.rs:197/130） | Authenticated | 已修 t352（批次2）：`require_session` + `FILE_FILE.person` 属主/管理员门；公开分享另有 t227 `(shareId,fileId,valid_time)` token 通道，直连 id 无 token 不放行 | 内容 | P1 | 已修 t352（批次2） | t254/t257/t352 |
| IDOR-06 | file_assemble_control | GET `/folder2/{id}/download`；GET `/file/folder2/{id}/download` | `file_assemble_control/src/lib.rs:3141`（routes.rs:247/168） | Authenticated | 已修 t352（批次2）：`require_session` + `FILE_FOLDER.person` 属主/管理员门 | 内容 | P1 | 已修 t352（批次2） | t254/t257/t352 |
| IDOR-07 | processplatform_service_processing | GET `/processplatform/service/processing/attachment/{id}/{work}/{workId}` | `oa4rust/backend/crates/processplatform_service_processing/src/lib.rs:3629-3648`（routes.rs:84） | Authenticated | 已修 t352（批次1 `a3a7876f2`）：`u4_require_session` + `u4_work_read_access(work_id)` | 内容 | P1 | 已修 t352（批次1） | t257/t285/t352 |
| IDOR-08 | processplatform_service_processing | GET `.../attachment/workcompleted/{id}/{workCompletedId}` | `processplatform_service_processing/src/lib.rs:3651-3669`（routes.rs:85） | Authenticated | 已修 t352（批次1 `a3a7876f2`）：`u4_require_session` + 新增 `u4_require_workcompleted_read`（经 `x_workcompleted.work_id` 落到 `x_work.creator`/admin） | 内容 | P1 | 已修 t352（批次1） | t257/t285/t352 |
| IDOR-09 | processplatform_service_processing | GET `.../draft/{work}/{id}` | `processplatform_service_processing/src/lib.rs:1382-1395`（routes.rs:128） | Authenticated | 已修 t352（批次1 `a3a7876f2`）：`u4_require_session` + `u4_work_read_access(work)` | 内容 | P1 | 已修 t352（批次1） | t257/t352 |
| IDOR-10 | cms_assemble_control | POST `/document/list/document/data` | `cms_assemble_control/src/lib.rs:12085-12169`（routes.rs:672） | Authenticated | 已修 t395（`d618687be`/`4c3636b67`）：`require_session`；空 `docIds` 只回 published/creator/author/admin（仍 LIMIT 50），指定 id 不可读 403 | 内容 | P1 | 已修 t395 | t254/t257/t395/t402 |
| IDOR-11 | cms_assemble_control | POST `/script/{uniqueName}/appInfo/{appFlag}` | `cms_assemble_control/src/lib.rs:12515-12578` | Authenticated | 已修 t395（`d618687be`/`4c3636b67`）：`require_session` + 脚本 `creator`／`x_cms_appinfo.manager`／admin，非属主 403 | 内容 | P1 | 已修 t395 | t254/t257/t395/t402 |
| IDOR-12 | processplatform_assemble_surface | GET attachment download/stream 族（`:294/:303/:331/:340/:348/:358/:366/:375`）+ 文本 `:190` | `oa4rust/backend/crates/processplatform_assemble_surface/src/attachment.rs`（routes.rs:1268-1277、796） | Authenticated | 无 Session、无属主；经 `u2_att_load_blob_row` + `u2_att_download_response` 返回 blob | 内容 | P1 | 已修 t275（8d27e079e，读族补 Session+work 归属）；P2 元数据未收口 | t260 |
| IDOR-13 | file_assemble_control | GET `/file/share/download/share/{shareId}/file/{fileId}` | `file_assemble_control/src/lib.rs:3576` | Authenticated | 无 Session；只校验 share_id+file_id+valid_time，未校验 share 归属 | 内容 | P1 | 已修 t227（6d22de15d，去重不重复报） | t254 |
| IDOR-14 | cms_assemble_control | GET `/document/{id}/publish/html` | `cms_assemble_control/src/lib.rs:11930-1194x` | Authenticated | t254 报无门；t257 复核有门 | 内容 | 已撤回 | 误报（t257 纠正） | t254/t257 |
| IDOR-15 | cms_assemble_control | GET `/data/document/{id}/array/data` | `cms_assemble_control/src/lib.rs:3047` | Authenticated | t254 报「有 Session 无归属」；t257 复核有门 | 内容 | 已撤回 | 误报（t257 纠正） | t254/t257 |
| IDOR-16 | cms_assemble_control | GET `/document/{id}/view`；GET `/anonymous/document/{id}/view` | `cms_assemble_control/src/lib.rs:680` | Authenticated | t254 报无门；t257 复核 `cms_gate_document_read` | 内容 | 已撤回 | 误报；captain 纠正口径列 document view/publish/html/array data 三条，anonymous view 同 handler 一并复核 | t254/t257 |
| IDOR-17 | processplatform_assemble_surface | GET+PUT `/read/{id}` | `oa4rust/backend/crates/processplatform_assemble_surface/src/read.rs:865`（routes.rs:477 GET / :939 PUT） | Authenticated | 已修 t301（IDOR-17）：`u4_require_session` + `require_actor_opt`（xperson ∪ work 维度，admin 旁路）；PUT 绑同一只读 handler 属 t282 假写别名维度 | 内容（个人信息/流转标题） | P1 | 已修 t301 | t289/t301/t352 |

## 2. P2 元数据/配置/CSRF 维度

| 编号 | 模块 | 路由 | handler（file:line） | rbac | 门现状 | 类型 | 级 | 状态 | 来源 |
|---|---|---|---|---|---|---|---|---|---|
| IDOR-P2-01 | processplatform_assemble_surface | GET `/record/list/workorworkcompleted/{id}/paging/{page}/size/{size}` | `.../processplatform_assemble_surface/src/record.rs:103-125`（core；wrapper :128；routes.rs:965） | Public（`shared_http/src/middleware/rbac.rs:370`） | 已修 t416：core/wrapper 加 Session + `u4_work_read_access`；同族 record/list/job、readrecord/list/job 一并收口 | 元数据（标题） | P2 | 已修 t416 | t266/t412/t416 |
| IDOR-P2-02 | processplatform_assemble_surface | GET `/work/count/application/{flag}/process` | `.../processplatform_assemble_surface/src/work.rs:169-205`（routes.rs:676-677） | Authenticated | `u4_require_ppc_actor` 归属门；GET 执行 `UPDATE PP_C_WORK SET xupdateTime` | CSRF | P2 | 待办（改 POST 或加 CSRF） | t266 |
| IDOR-P2-03 | processplatform_assemble_surface | GET `/work/count/.../process/manage` | `processplatform_assemble_surface/src/work.rs:225-252`（routes.rs:1119） | Authenticated | 复核（t352）：现仅 SELECT `IdTimeRow`（不再执行 UPDATE）；无 Session/归属门归 P3 元数据维度，非 CSRF 写 | CSRF | P2 | 已只读（CSRF 撤回，元数据留 P3） | t268/t352 |
| IDOR-P2-04 | processplatform_assemble_surface | GET `/touch/...`（三处） | `processplatform_assemble_surface/src/touch.rs:10/29/48`（routes.rs:1100-1102） | Authenticated | `u2_require_touch_auth` 只查 Session；随后全局 UPDATE 时间戳 | CSRF | P2 | 待办 | t268 |
| IDOR-P2-05 | processplatform_assemble_surface | GET `/attachment/change/order`、`/attachment/change/site` | `processplatform_assemble_surface/src/attachment.rs:1176/1205`（routes.rs:1317-1318） | Authenticated | `u2_gate_att_or_business_error` 属主门；GET 执行写 | CSRF | P2 | 待办（改 POST） | t268 |
| IDOR-P2-06 | cms_assemble_control | GET `/appconfig/{appId}` | `cms_assemble_control/src/lib.rs:10611-10634`（`appconfig_u2_get`；routes.rs:611） | Authenticated | 无 Session；按 appId 返回 `x_cms_appinfo.config`。注：`:10575` 是 POST 更新 handler `appconfig_u2_update` 内的 `u2_check_owner` 门，不是本 GET；与 `/appinfo/alias`(:744) 不共享 handler | 配置 | P2 | 待办（t285 行号已更正） | t237/t254/t285 |
| IDOR-P2-07 | cms_assemble_control | GET `/anonymous/surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}` | `cms_assemble_control/src/lib.rs:6631-6638` | Authenticated | 无 Session；返回 data_value | 元数据 | P2 | 待办 | t237 |
| IDOR-P2-08 | cms_assemble_control | GET `/queryview/flag/{view_flag}/definition/{query_flag}` | `cms_assemble_control/src/lib.rs:8108` | Authenticated | 无 Session；返回 view 定义 | 元数据/定义 | P2 | 待办 | t237/t254 |
| IDOR-P2-09 | cms_assemble_control | GET `/form/list/app/{appId}` | `cms_assemble_control/src/lib.rs:5163` | Authenticated | 无 Session；返回表单 definition | 元数据/定义 | P2 | 待办 | t237 |
| IDOR-P2-10 | cms_assemble_control | GET `/form/{id}/appinfo/{appFlag}` | `cms_assemble_control/src/lib.rs:12261` | Authenticated | 无 Session | 元数据/定义 | P2 | 待办 | t254 |
| IDOR-P2-11 | cms_assemble_control | GET `/fileinfo/download/document/{id}` 族 | `cms_assemble_control/src/lib.rs:4209`（batch :4137、stream :4244、transfer :4280、binary :4802） | Authenticated | 已修 t418（`f943d22eb`）：五个下载族 handler 接 `require_session` + `cms_gate_document_read`/`cms_gate_fileinfo_read`（NotFound→404 / Forbidden→403） | 元数据 | P2 | 已修 t418：五个下载族 handler 接 Session + `cms_gate_document_read`/`cms_gate_fileinfo_read`；anonymous 变体归 t419 | t237/t254 |
| IDOR-P2-12 | cms_assemble_control | GET `/fileinfo/{id}/binary/base64/{size}` | `cms_assemble_control/src/lib.rs:12306-12350` | Authenticated | 已修 t395（`d618687be`/`4c3636b67`）：`require_session` + `cms_gate_fileinfo_read`，越权统一 404（不区分存在性） | 内容/元数据 | P2 | 已修 t395 | t254/t395/t402 |
| IDOR-P2-13 | file_assemble_control | GET `/config/system/config`、`/config/system` | `file_assemble_control/src/lib.rs:2217` | Authenticated | 无 Session；返回全量 x_system_config name/value | 配置 | P2 | 待办 | t237/t254/t260 |
| IDOR-P2-14 | cms_assemble_control | PUT/POST `/comment/list/{page}/size/{size}` 等（routes.rs:577-578/640-643） | `cms_assemble_control/src/lib.rs:9478-9519`（next/prev :2092/:2108） | Authenticated | 已修 t417：Session + 与 `CMS_COMMENT_READ_ALLOWED_SQL` 同口径行过滤（六个 legacy 变体共用 `comment_list_legacy`） | 内容（content/person_id） | P2 | 已修 t417 | t260/t412/t417 |
| IDOR-P2-15 | processplatform_assemble_surface | GET `/attachment/{id}/available`、work/workcompleted 元数据、`mockdeletetoget`、`online/info` | `processplatform_assemble_surface/src/attachment.rs:120/141/211/223/1270/1283/1149` | Authenticated | 无 Session；`u2_att_get_with_check` 只校验附件与 work 对应 | 元数据 | P2 | 待办（t275 明确未收口） | t260 |
| IDOR-P2-16 | file_assemble_control | GET `/attachment/list/top`、`/attachment2/list/filter/name` | `file_assemble_control/src/lib.rs:954/1401` | Authenticated | 无 Session；返回 id/name/person | 元数据 | P2 | 待办 | t260 |
| IDOR-P2-17 | cms_assemble_control | GET `/appinfo/alias`、`/categoryinfo/alias` | `cms_assemble_control/src/lib.rs:744/1546` | Authenticated | 无 Session | 元数据 | P2 | 待办 | t237/t254 |
| IDOR-P2-18 | cms_assemble_control | GET `/document/batch/{id}/status`、`/document/batch/{id}/mockdeletetoget` | `cms_assemble_control/src/lib.rs:11411/11465` | Authenticated | 无 Session；COUNT 元数据 | 元数据 | P2 | 待办 | t237/t254 |
| IDOR-P2-19 | cms_assemble_control | GET `/document/filter/count`、`/document/document/fields` | `cms_assemble_control/src/lib.rs:9266/9239` | Authenticated | 无 Session | 元数据 | P2 | 待办 | t254 |
| IDOR-P2-20 | organization_assemble_express | GET `/person/auth/info/{flag}`、`/person/nick/name/{flag}` | `organization_assemble_express/src/endpoints.rs:257-323`、`:326-354` | Authenticated（auth/info）；Public（nick/name，`rbac.rs:420`） | 无 Session、无归属；返回 person name/unit_id + identity/group/role 列表；nick 支持按 id 或姓名反查 | 元数据 | P2 | 待办（t285 已定位） | t237/t285 |
| IDOR-P2-21 | organization_assemble_express | GET `/unit/check/{id}` | `organization_assemble_express/src/endpoints_unit2.rs:565-592`（routes.rs:340） | Public（`rbac.rs:316`） | 无 Session；按 id 或单位名返回 id/name/exists | 元数据 | P2 | 待办（t285 已定位） | t237/t285 |
| IDOR-P2-22 | 多模块 | t257 P2 族复核 | form/list/all：`cms_assemble_control/src/lib.rs:5154-5174`（routes.rs:478，无 Session，返回 definition）；share 列表：`file_assemble_control/src/lib.rs:3630-3641`（有 Session+person 过滤，false-positive）；hotpic：`hotpic/src/lib.rs:22-48/51-86`（无 Session，单行元数据，P3）；appdict 见 P2-07；workcompleted 见 P3-08 | Authenticated | 部分无 Session | 元数据 | P2/P3 | 部分确认、1 条撤回 | t257/t285 |

## 3. P3 元数据与假写别名

| 编号 | 模块 | 族/路由 | handler（file:line） | 现状 | 级 | 状态 | 来源 |
|---|---|---|---|---|---|---|---|
| IDOR-P3-01 | processplatform_assemble_surface | applicationdict path0..7（GET/PUT/POST/DELETE 同 handler） | `applicationdict.rs:8-106`（t266）；`:82/:209/:324/:439/:554/:693/:862/:1037`（t268） | 只读 `SELECT ... PP_E_APPLICATIONDICT WHERE xid=$1`，path/applicationFlag 被忽略 | P3 | 已开 t282（假写别名治理） | t266/t268 |
| IDOR-P3-02 | processplatform_assemble_surface | form flag 族（7 个变体） | `form.rs:141-161/164-184/187-207/210-230/233-253/256-276/279-299` | 只 SELECT `PP_E_FORM` 的 id/time | P3 | 已开 t282 | t266 |
| IDOR-P3-03 | processplatform_assemble_surface | workcompleted 路径族 path0..7 | `data.rs:1681-1700/1703-1722/1725-1744/1784-1803/1843-1862/1902-...`（routes.rs:865-866、888、1216-1223） | 只 SELECT `PP_C_WORKCOMPLETED` 的 id/time；mockputtopost 变体有 `u4_require_ppc_actor` | P3 | 已开 t282 | t266 |
| IDOR-P3-04 | processplatform_assemble_surface | handover id | `handover.rs:57-77` | 无 Session，仅 id/time | P3 | 已开 t282 | t266 |
| IDOR-P3-05 | processplatform_assemble_surface | serialnumber list/id + PUT/DELETE 别名 | `serialnumber.rs:60-74/93-113`；`routes.rs:1014/1016` | 无 Session，只列/查 id/time；PUT/DELETE 映射到只读 handler | P3 | 已开 t282 | t266 |
| IDOR-P3-06 | processplatform_assemble_surface | job find/latest | `job.rs:8-28/77-97` | 无 Session，仅 id/time | P3 | 待办 | t266 |
| IDOR-P3-07 | processplatform_assemble_surface | work permission / id 族 | `work.rs:1291-1311/1314-1334/1337-...` | 无 Session，仅 id/time | P3 | 待办 | t266 |
| IDOR-P3-08 | processplatform_assemble_surface | workcompleted manage 列表 | `workcompleted.rs:373-393/396-415/657-677` | 无 Session，仅 id/time | P3 | 待办 | t266 |
| IDOR-P3-09 | processplatform_assemble_surface | documentversion list | `documentversion.rs:74-94` | 无 Session，仅 id/time | P3 | 待办 | t266 |
| IDOR-P3-10 | processplatform_assemble_surface | readrecord id | `readrecord.rs:8-27` | 无 Session，仅 id/time（rbac Public 前缀） | P3 | 待办 | t266 |
| IDOR-P3-11 | processplatform_assemble_surface | sign id | `sign.rs:31-50` | 无 Session，仅 id/time（rbac Public 前缀） | P3 | 待办 | t266 |
| IDOR-P3-12 | processplatform_assemble_surface | work/list 14 个 next/prev/manage 变体 | `work.rs:469/491/513/536/559/581/603/625/647/669/692/715/737/759`（routes.rs:679/1114 等） | 无 Session、无归属，返回 `Vec<IdTimeRow>`/`IdTimeRow` | P3 | 待办 | t268 |
| IDOR-P3-13 | processplatform_assemble_surface | work/list count manage / 全表分页 | `work.rs:248/288/436`（routes.rs:1132/1141/1157） | 无 Session、无门 | P3 | 待办 | t268 |
| IDOR-P3-14 | processplatform_assemble_surface | 145 个非 GET 只读绑定（约 90 个多方法族，174 个 handler 族） | 明细见 t268/t272 task output；示例：`read.rs:865/888/991/1075/1136/1159/482/570/775/797/819/842`、`task.rs:1072/1095/1198/1259/1305/1389/1412/1461/453/475/587/609/837/859/980/1003`、`taskcompleted.rs:884/953/1017/1043/502/590/817/839`、`work.rs:9/781/804/975/1036/1222/908/930/1337/1383/1472/1579/1645`、`workcompleted.rs:54/328/350/418/463/509`、`sign.rs:133/67`、`record.rs:161`、`review.rs:489/376/398` 等 | 多方法映射同一只读 SELECT | P3 | 已开 t282；405 前需逐 handler 复读（t285 复核见第 9 节） | t268/t272/t285 |

## 4. t254 误报纠正记录

- `GET /document/{id}/view`、`GET /document/{id}/publish/html`、`GET /data/document/{id}/array/data`：t254 报为 P1；t257 复读后确认均有 Session/文档读门（`cms_gate_document_read`/`u3_gate_document`/`require_session`），captain 明确「已被门控，不算」。已从有效 P1 清单撤回。
- `GET /anonymous/document/{id}/view`：与 `/document/{id}/view` 同为 `cms_assemble_control/src/lib.rs:680`，t257 一并复核为有门。captain 的纠正口径只点名三条，此条按同 handler 处理并在此标注。
- `GET /file/share/download/share/{shareId}/file/{fileId}`：不属于误报，但 t227（6d22de15d）已修 share 下载，按去重不再报。

## 5. 统计

> 批次计数互相重叠，去重后按族计；「已修」只算有源码提交的。

| 维度 | 数量 | 说明 |
|---|---|---|
| P0 | 0 证实 | 所有已读路径至少需登录；Public 前缀端点或只返回元数据，或 handler 另有门 |
| P1（去重后族级） | 17 条编号 | 已修 14 = IDOR-01..09（9 条：t238×4、t275×1、t352×5）+ IDOR-12（t275）+ IDOR-13（t227）+ IDOR-17（t301）+ IDOR-10/11（t395）；撤回 3（IDOR-14/15/16；anonymous view 与 16 同 handler，按端点计 4）；待办 0。另 t352 给 `u2_share_save_to_folder` 补目标文件夹属主门（与 IDOR-13 同族，不新增编号） |
| P2 | 约 22 条编号 | 已完整收口 2 = P2-12（t395，fileinfo base64）、P2-11（t418，fileinfo 下载族）；其余待办；t275 只部分处理附件元数据 |
| P3 | 约 14 族 + 145 绑定 | 主要为元数据读与假写别名；t282 治理中。t285 复核：t268 的 145 无法精确复现，重新推导为 212 个非 GET 只读组 / 102 多方法族（见第 9 节） |
| 模块分布 | cms 约、file 约、processplatform 约、organization 少量 | 详见各表 |

批次原始计数（未去重）：

| 批次 | P1 | P2 | P3 | 备注 |
|---|---|---|---|---|
| t237 | 4 | 约 20 | 2 | file/cms 8/91、pp 6/338、org 5/5 |
| t254 | 7 | 24 | 11 | 共 42 条；后 3-4 条 P1 被 t257 纠正 |
| t257 | 7 | 约 10 | 4 | 共 7 条 P1 已核实 |
| t260 | 9 | 约 12 | 若干 | P1 全为 attachment 读族 |
| t266 | 1 | 约 12 | 若干 | work/list 34 路由：P2 1、P3 17、OK 2 |
| t268 | 1 | 17 | 145 绑定 | 假写别名启发式；已抽验剔除 4 个假阳性 |
| t272 | 0 | 0 | 0 | 调用方分类：生产 2 族、纯测试约 12-15、无调用方约 157-160 |

## 6. 仍缺行号或需逐条确认

1. ~~**P2-6**~~（t285 已回填）：`GET /appconfig/{appId}` 在 `cms_assemble_control/src/lib.rs:10611-10634`（`appconfig_u2_get`，routes.rs:611），无 Session；原引 `:10575` 是 POST 更新 handler 内的 `u2_check_owner` 门，不是本 GET；与 `/appinfo/alias`(:744) 不共享 handler。
2. ~~**145 个非 GET 绑定**~~（t285 已复核）：t268 的 145 无法精确复现；按 routes.rs 重新推导为 212 个非 GET 只读 handler 组（多方法族 102）。抽读 10 条均只读；未抽样的 89 个多方法族见第 9 节，405 前仍须逐条复读。
3. ~~**t257 的约 10 条 P2**~~（t285 部分复核）：form/list/all 已确认（`cms_assemble_control/src/lib.rs:5154-5174`，无 Session，返回 definition）；share 列表（`file_assemble_control/src/lib.rs:3630-3641`）有 Session+person 过滤，属 false-positive；hotpic get/exists 无 Session 但只返回单行元数据（P3）；appdict/workcompleted 族并入 IDOR-P2-07 / IDOR-P3-08。其余族仍缺 t257 原始逐条清单。
4. **t254 的 42 条**：完整清单只在消息与 task output 中，本表只收录了有明确行号或与后续批次去重的部分。
5. ~~**IDOR-07/IDOR-08**~~（t285 已复核）：未被 t275 覆盖。`8d27e079e` 只改 `processplatform_assemble_surface/src/attachment.rs`（+ tests + doc）；`processplatform_service_processing/src/lib.rs:3629-3648/3651-3669` 仍无 session extractor，返回最多 100 条附件内容。同文件 `:3614-3626` 已有 `u4_session` + `u4_attachment_read_row` 范式。两条仍为 P1 待办。
6. **t259**：状态 failed，未实施（职责越界），其 7 条 P1 修复仍需新任务承接。
7. **覆盖面**：t237/t254 的 file/cms 与 processplatform 候选只是按族抽样（如 file/cms 8/91、pp 6/338），后续批次也未穷尽全部路由。

## 7. 「不要改」清单（真实有门写 / 已修端点）

以下端点不得当作「假写」删除或 405；如需改方法（GET→POST）或补 CSRF，应单独立项：

- `read/{id}/reset/manage`：`read.rs:1159-1188`，委托 mockputtopost，`u4_require_ppc_person` + UPDATE 时间戳（P2 CSRF 维度）。
- `task/{id}/reset/manage`：`task.rs:1412-1441`，同上。
- `work/v2/{id}/retract`：真实召回，门在 service_processing。
- `workcompleted/{id}/delete/manage`：`workcompleted.rs:626-653`，真实归属门 + DELETE。
- `data/job/{id}/mockputtopost`：`data.rs` 有 `u4_require_ppc_actor` + UPDATE。
- `data/work/{id}/mockputtopost`、`data/work/{id}/mockdeletetoget`、`data/workcompleted/{id}/mockputtopost`：有归属门，写前门已校验。
- `handover` list/cancel/process/create：`handover.rs:39-45/80/117/154`。
- `serialnumber` mockdelete/create/generate：`serialnumber.rs:116/196/232`。
- `work` count：`work.rs:145-166`（Session + creator 范围）。
- `work` my/paging：`work.rs:391`（Session，person=self）。
- `readrecord` workorworkcompleted：`readrecord.rs:30-53`（Session + `u4_work_read_access`）。
- `attachment` ext download / preview / batch zip / manage：`u2_support.rs:1297-1334/672-700`、`attachment.rs:311-319/712`。
- 已修端点：IDOR-01..04（t238）、IDOR-12（t275 读族）、IDOR-13（t227 share）、share 创建、keylock、attachment 上传（t227 的 6d22de15d/047faffe0/41a3e6497）。
- `sign/save/task/{taskId}`：`sign.rs:53-64` 会话门后返回 501 NotImplemented；405 与否是产品决定，不是越权。
- 计数核对（t285→t352→t395）：原已修 6 = IDOR-01..04 + IDOR-12 + IDOR-13；撤回 3 = IDOR-14..16（anonymous view 与 16 同 handler，按端点计 4）；t301 已修 IDOR-17；t352 批次1 已修 IDOR-07/08/09，批次2 已修 IDOR-05/06（并给 `u2_share_save_to_folder` 补目标文件夹属主门，非新编号）；t395 已修 IDOR-10/11（cms 两个内容读端点）与 P2-12（fileinfo base64），t402 独立验收 PASS。现待办 0；IDOR-17 与 P2-03 过期行已更正。与第 1、5 节一致。

## 9. t352 匿名下载与 share 口径（产品语义留档）

- `rbac.rs:289` `/file` 为 Authenticated；`/anonymous/file/{id}/download` 与 `/folder2/{id}/download` 均不在 `AUTH_EXEMPT_PATHS`，故“匿名”仅指 handler 内部无 Session 校验，外部仍需登录。
- 现存公开 token 通道是 t227 的 `FILE_SHARE`：`GET /file/share/download/share/{shareId}/file/{fileId}` 校验有效 `(share_id,file_id,valid_time)` 且 `person == FILE_FILE.person`，仅该通道允许凭 token 不属主取文件内容（见提交 6d22de15d）。直接按 file/folder id 下载无 token 通道，不能仅凭 id 放行，故 t352 对直连 id 下载加 Session + 属主/管理员门。
- `POST /share/share/{shareId}/file/{fileId}/folder/{folderId}`（`u2_share_save_to_folder`）：`require_session` + 有效 `(share_id,file_id,valid_time)` 已是公开接收口径，**接收人无需是 share 属主**（否则分享无法转存到接收人目录）；真实越权点是目标 `FILE_FOLDER.person` 未校验，t352 补 `require_owner`（admin 旁路），防止把分享文件注入他人目录。

## 8. 来源索引

- t237：按 id 读取候选第一批（file/cms、processplatform、organization/person）
- t254：第二批（42 条；后 3-4 条 P1 被纠正）
- t257：第三批（7 条 P1 已核实）
- t260：第四批（attachment 读族）
- t266：processplatform 列表读收尾（record list、applicationdict、form、workcompleted 等）
- t268：work/list 变体与假写别名（145 绑定）
- t272：假写别名调用方分类（生产 2 族、测试约 12-15、无调用方约 157-160）
- t238：4 条 P1 修复（be9b2450b/b43d50863/4c0f21640）
- t275：attachment 读族修复（8d27e079e）
- t282：假写别名治理（进行中）
- t395：cms 内容/条目读收口（`d618687be`/`4c3636b67`；IDOR-10/11 + P2-12，并同批收口 `fileinfo_list_all`/`fileinfo_list_document_documentId`）
- t402：独立验收 t395（隔离快照 `2904ee872`；9 组跨用户臂 + 变异 M1–M4 均 RED，判 PASS）
- t419：t395 遗留收口（`anonymous/fileinfo/list/document/{documentId}` 接 Session + `fileinfo_list_readable`；`be30ff91f`）
- t439：`/commend/list/paging` 两读口接 Session + `CMS_COMMEND_LIST_VISIBLE_SQL`/`cms_gate_document_read`（同 IDOR-P2-14 口径；写侧 `comment_u2_create`/`comment_commend_u3` 弱校验仅评估未改）

## 9. 附：非 GET 只读绑定复核（t285）

- 口径：t268 报「145 个非 GET 只读绑定」，t272 报「219 条 / 174 族」，两者与本次重新推导均不一致，无法精确复现。本节以 `routes.rs`（895 条路由）重新推导为准：非 GET 只读 handler 组 212 个；其中同一 handler 被 ≥2 种方法映射的多方法族 102 个。
- 方法：解析路由 → 按 handler 合并函数体 → 同 crate 辅助函数递归 2 层 → 写 SQL 正则（INSERT / UPDATE…SET / DELETE FROM / TRUNCATE / ALTER）剔除 → 跨业务 crate 委托单列 → 人工抽读。
- 抽样：按文件分层，每个出现多方法族的文件至少 1 条，共抽 10 条（下表 ★）：applicationdict:82、data:31、draft:181、read:865、serialnumber:93、sign:67、task:1072、work:1327、workcompleted:463、worklog:9。逐条复核函数体中的 SQL/门/返回行：10/10 均为只读 SELECT；其中 draft:181、worklog:9 有 Session/归属门，其余 8 条无 Session 无门。
- 已剔除假阳性（真实写或非别名）：`work.rs:1086/1135/1189`（委托 service_processing 的真实处理写，含 retract）；`review_create_workcompleted`（跨 crate 创建）；`read/{id}/reset/manage`、`task/{id}/reset/manage`、`workcompleted/{id}/delete/manage`、`data/work|job` 的 mockputtopost（有门写）；`sign/save/task`（501 未实现）；`draft.rs:277`（t289 复核：mockdeletetoget 实为真实删除，`draft.rs:239` `u4_require_ppc_person` + `:254` `DELETE FROM PP_C_DRAFT`；旧解析未索引 `pub(crate)` 辅助函数而误标 S）。
- 剩余多方法族（t289 修正后 98 个）：90 无 Session 无门（其中 `read.rs:865` 为内容型，已升 IDOR-17）、7 有门（data.rs:624、draft.rs:181、taskcompleted.rs:884/953/1017/1043、worklog.rs:9）、1 条仅 Session 已更正为写型（draft.rs:277，移出本节）。
- 未抽样清单（★=已抽样；G=有门；S=仅 Session；行号可能随并发修改漂移，405 前必须重新定位）：
- /application.rs [DELETE/GET]: 223
- /applicationdict.rs [DELETE/GET/POST/PUT]: 82★, 209, 324, 439, 554, 693, 862, 1037
- /data.rs [DELETE/GET/POST/PUT]: 624G
- /data.rs [GET/PUT]: 31★, 112, 171, 230, 299, 370, 443, 506, 565, 1681
- /draft.rs [GET/POST]: 181G★（277 已移出：真实删除，见上）
- /mode.rs [GET/POST]: 8
- /process.rs [DELETE/GET]: 252
- /process.rs [GET/POST]: 75
- /read.rs [DELETE/GET]: 888
- /read.rs [GET/POST]: 482, 570, 775, 797, 819, 842, 1136
- /read.rs [GET/PUT]: 865★ → IDOR-17（内容型 P1）
- /read.rs [POST/PUT]: 991, 1075
- /readcompleted.rs [DELETE/GET]: 808
- /readcompleted.rs [GET/POST]: 443, 531, 741, 763, 897
- /record.rs [DELETE/GET/PUT]: 161
- /review.rs [DELETE/GET]: 489
- /review.rs [GET/POST]: 376, 398
- /script.rs [GET/POST]: 8
- /serialnumber.rs [DELETE/GET/PUT]: 93★
- /sign.rs [DELETE/GET]: 67★, 133
- /task.rs [DELETE/GET]: 1095
- /task.rs [GET/POST]: 453, 475, 587, 609, 837, 859, 980, 1003, 1259, 1389, 1461
- /task.rs [GET/PUT]: 1072★
- /task.rs [POST/PUT]: 1198, 1305
- /taskcompleted.rs [DELETE/GET]: 884G
- /taskcompleted.rs [GET/POST]: 502, 590, 817, 839, 1017G, 1043G
- /taskcompleted.rs [POST/PUT]: 953G
- /work.rs [DELETE/GET]: 1327★, 1569, 1635
- /work.rs [GET/POST]: 9, 481, 503, 571, 637, 659, 727, 771, 794, 898, 920, 1212, 1373
- /work.rs [GET/PUT]: 1026
- /work.rs [POST/PUT]: 965, 1462
- /workcompleted.rs [GET/POST]: 54, 328, 350, 418, 463★
- /workcompleted.rs [GET/PUT]: 509
- /worklog.rs [GET/POST]: 9G★

单方法非 GET 只读别名另有约 109 个（212-102-1），未列入本节；t282 治理时同样需复读。

## 10. 内容型分诊（t289）

- 口径：以第 9 节的多方法族为对象（99 减去已更正为真实删除的 `draft.rs:277` = 98），读 handler 的 SELECT 投影与返回包装，分内容型 / 元数据型 / 写型（非 GET 却真实写或有门）。
- 方法：解析 `routes.rs` → 按 handler 合并函数体 → 同 crate 辅助函数递归 2 层（含 `pub(crate)`）→ 提取每条 SELECT 投影与返回类型（`IdTimeRow` / `ReadListRow` / legacy `Json`）→ 非 id/time 投影逐条手读。投影仅为 `xid/xcreateTime/xupdateTime` 或 id/time 别名的判元数据。
- **内容型（升 P1）**：1 条，`read.rs:865-885`（GET+PUT `/read/{id}`），见 IDOR-17。RED：用户 B（无管理角色、与记录无关）GET A 的 read id → 200，`data` 含 A 的 `xperson/xidentity/xunit/xtitle`；PUT 同路径 → 200 且数据不变（假写）。修复：Session + 按 `PP_C_READ.xperson` 的归属门（可复用 `u4_require_ppc_person`；Session+访问校验范式见 `readrecord.rs:30-53`）；PUT 改 405 或真实语义。
- **写型（移出假别名清单）**：1 条，`draft.rs:277`（真实删除，见第 9 节更正）。
- **有门（维持现状，不按无门 P3 计）**：7 条，`data.rs:624`、`draft.rs:181`、`taskcompleted.rs:884/953/1017/1043`、`worklog.rs:9`。
- **元数据型（P3）**：90 条，SELECT 投影仅 id/时间（`IdTimeRow`）或 id/time 别名；无正文、附件字节、源码、个人信息、配置全量。逐条见第 9 节清单（去掉 `read.rs:865`、`draft.rs:277` 与 7 条有门族）。
- 未穷尽/残留风险：辅助函数超过 2 层、跨 crate 委托（第 9 节已单列 3 条）、非 SQL 返回（本批未见）；未抽样族清单以第 9 节为准。
- 405/修复前必须重定位：IDOR-17 的 `read.rs:865-885` 与 `routes.rs:477/939`；第 9 节全部行号；7 条有门族。t282 正在改 draft/work 的 my/paging 路由（diff 只删重复多行路由并给 my/paging 加 GET），与本批无交集。任何 405 提交前用 `grep -n` 重新定位 handler 与路由，不得按本文行号直接改。
