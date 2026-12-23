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
| IDOR-05 | file_assemble_control | GET `/anonymous/file/{id}/download`；GET `/file/anonymous/file/{id}/download` | `oa4rust/backend/crates/file_assemble_control/src/lib.rs:814-833`（routes.rs:197/130） | Authenticated | 无 Session、无属主；返回 name/mime/content | 内容 | P1 | 待办 | t254/t257 |
| IDOR-06 | file_assemble_control | GET `/folder2/{id}/download`；GET `/file/folder2/{id}/download` | `file_assemble_control/src/lib.rs:3126-3155`（routes.rs:247/168） | Authenticated | 无 Session、无属主；列目录并返回 content | 内容 | P1 | 待办 | t254/t257 |
| IDOR-07 | processplatform_service_processing | GET `/processplatform/service/processing/attachment/{id}/{work}/{workId}` | `oa4rust/backend/crates/processplatform_service_processing/src/lib.rs:3629-3636`（routes.rs:84） | Authenticated | 无 Session；返回 `x_attachment.content` | 内容 | P1 | 待确认（t275 只改 assemble_surface 的 attachment.rs） | t257 |
| IDOR-08 | processplatform_service_processing | GET `.../attachment/workcompleted/{id}/{workCompletedId}` | `processplatform_service_processing/src/lib.rs:3651-3658`（routes.rs:85） | Authenticated | 无 Session；按 workcompleted 返回内容 | 内容 | P1 | 待确认（同上） | t257 |
| IDOR-09 | processplatform_service_processing | GET `.../draft/{work}/{id}` | `processplatform_service_processing/src/lib.rs:1382-1395`（routes.rs:128） | Authenticated | 无 Session；返回 `x_draft.content` | 内容 | P1 | 待办 | t257 |
| IDOR-10 | cms_assemble_control | POST `/document/list/document/data` | `cms_assemble_control/src/lib.rs:11971-12030`（routes.rs:672） | Authenticated | 无 Session；docIds 为空时全表 LIMIT 50，否则 ANY(docIds) | 内容 | P1 | 待办 | t254/t257 |
| IDOR-11 | cms_assemble_control | POST `/script/{uniqueName}/appInfo/{appFlag}` | `cms_assemble_control/src/lib.rs:12375` | Authenticated | 无 Session；SQL 条件异常，返回脚本信息 | 内容 | P1 | 待办 | t254/t257 |
| IDOR-12 | processplatform_assemble_surface | GET attachment download/stream 族（`:294/:303/:331/:340/:348/:358/:366/:375`）+ 文本 `:190` | `oa4rust/backend/crates/processplatform_assemble_surface/src/attachment.rs`（routes.rs:1268-1277、796） | Authenticated | 无 Session、无属主；经 `u2_att_load_blob_row` + `u2_att_download_response` 返回 blob | 内容 | P1 | 已修 t275（8d27e079e，读族补 Session+work 归属）；P2 元数据未收口 | t260 |
| IDOR-13 | file_assemble_control | GET `/file/share/download/share/{shareId}/file/{fileId}` | `file_assemble_control/src/lib.rs:3576` | Authenticated | 无 Session；只校验 share_id+file_id+valid_time，未校验 share 归属 | 内容 | P1 | 已修 t227（6d22de15d，去重不重复报） | t254 |
| IDOR-14 | cms_assemble_control | GET `/document/{id}/publish/html` | `cms_assemble_control/src/lib.rs:11930-1194x` | Authenticated | t254 报无门；t257 复核有门 | 内容 | 已撤回 | 误报（t257 纠正） | t254/t257 |
| IDOR-15 | cms_assemble_control | GET `/data/document/{id}/array/data` | `cms_assemble_control/src/lib.rs:3047` | Authenticated | t254 报「有 Session 无归属」；t257 复核有门 | 内容 | 已撤回 | 误报（t257 纠正） | t254/t257 |
| IDOR-16 | cms_assemble_control | GET `/document/{id}/view`；GET `/anonymous/document/{id}/view` | `cms_assemble_control/src/lib.rs:680` | Authenticated | t254 报无门；t257 复核 `cms_gate_document_read` | 内容 | 已撤回 | 误报；captain 纠正口径列 document view/publish/html/array data 三条，anonymous view 同 handler 一并复核 | t254/t257 |

## 2. P2 元数据/配置/CSRF 维度

| 编号 | 模块 | 路由 | handler（file:line） | rbac | 门现状 | 类型 | 级 | 状态 | 来源 |
|---|---|---|---|---|---|---|---|---|---|
| IDOR-P2-01 | processplatform_assemble_surface | GET `/record/list/workorworkcompleted/{id}/paging/{page}/size/{size}` | `.../processplatform_assemble_surface/src/record.rs:103-125`（wrapper :128；routes.rs:992） | Public（`rbac.rs:369-372`） | 无 Session、无归属；返回标题/时间 | 元数据（标题） | P2 | 待办 | t266 |
| IDOR-P2-02 | processplatform_assemble_surface | GET `/work/count/application/{flag}/process` | `.../processplatform_assemble_surface/src/work.rs:169-205`（routes.rs:676-677） | Authenticated | `u4_require_ppc_actor` 归属门；GET 执行 `UPDATE PP_C_WORK SET xupdateTime` | CSRF | P2 | 待办（改 POST 或加 CSRF） | t266 |
| IDOR-P2-03 | processplatform_assemble_surface | GET `/work/count/.../process/manage` | `processplatform_assemble_surface/src/work.rs:207`（routes.rs:1119） | Authenticated | Session + 门；GET 执行 UPDATE | CSRF | P2 | 待办 | t268 |
| IDOR-P2-04 | processplatform_assemble_surface | GET `/touch/...`（三处） | `processplatform_assemble_surface/src/touch.rs:10/29/48`（routes.rs:1100-1102） | Authenticated | `u2_require_touch_auth` 只查 Session；随后全局 UPDATE 时间戳 | CSRF | P2 | 待办 | t268 |
| IDOR-P2-05 | processplatform_assemble_surface | GET `/attachment/change/order`、`/attachment/change/site` | `processplatform_assemble_surface/src/attachment.rs:1176/1205`（routes.rs:1317-1318） | Authenticated | `u2_gate_att_or_business_error` 属主门；GET 执行写 | CSRF | P2 | 待办（改 POST） | t268 |
| IDOR-P2-06 | cms_assemble_control | GET `/appconfig/{appId}` | `cms_assemble_control/src/lib.rs:10575` | Authenticated | 无 Session | 配置/元数据 | P2 | 待复核行号（即批次所称「P2-6」） | t237/t254 |
| IDOR-P2-07 | cms_assemble_control | GET `/anonymous/surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}` | `cms_assemble_control/src/lib.rs:6631-6638` | Authenticated | 无 Session；返回 data_value | 元数据 | P2 | 待办 | t237 |
| IDOR-P2-08 | cms_assemble_control | GET `/queryview/flag/{view_flag}/definition/{query_flag}` | `cms_assemble_control/src/lib.rs:8108` | Authenticated | 无 Session；返回 view 定义 | 元数据/定义 | P2 | 待办 | t237/t254 |
| IDOR-P2-09 | cms_assemble_control | GET `/form/list/app/{appId}` | `cms_assemble_control/src/lib.rs:5163` | Authenticated | 无 Session；返回表单 definition | 元数据/定义 | P2 | 待办 | t237 |
| IDOR-P2-10 | cms_assemble_control | GET `/form/{id}/appinfo/{appFlag}` | `cms_assemble_control/src/lib.rs:12261` | Authenticated | 无 Session | 元数据/定义 | P2 | 待办 | t254 |
| IDOR-P2-11 | cms_assemble_control | GET `/fileinfo/download/document/{id}` 族 | `cms_assemble_control/src/lib.rs:4167`（batch :4102、stream :4195、transfer :4224、:4812） | Authenticated | 无 Session；返回文件名/size/upload_person | 元数据 | P2 | 待办 | t237/t254 |
| IDOR-P2-12 | cms_assemble_control | GET `/fileinfo/{id}/binary/base64/{size}` | `cms_assemble_control/src/lib.rs:12173` | Authenticated | 无 Session；LEFT JOIN 返回 content_base64 | 内容/元数据 | P2 | 待办 | t254 |
| IDOR-P2-13 | file_assemble_control | GET `/config/system/config`、`/config/system` | `file_assemble_control/src/lib.rs:2217` | Authenticated | 无 Session；返回全量 x_system_config name/value | 配置 | P2 | 待办 | t237/t254/t260 |
| IDOR-P2-14 | cms_assemble_control | GET `/comment/list/{page}/size/{size}` 等 | `cms_assemble_control/src/lib.rs:9368`（next/prev :2092/:2108） | Authenticated | 无 Session；`SELECT * x_cms_comment` 全租户 | 元数据 | P2 | 待办 | t260 |
| IDOR-P2-15 | processplatform_assemble_surface | GET `/attachment/{id}/available`、work/workcompleted 元数据、`mockdeletetoget`、`online/info` | `processplatform_assemble_surface/src/attachment.rs:120/141/211/223/1270/1283/1149` | Authenticated | 无 Session；`u2_att_get_with_check` 只校验附件与 work 对应 | 元数据 | P2 | 待办（t275 明确未收口） | t260 |
| IDOR-P2-16 | file_assemble_control | GET `/attachment/list/top`、`/attachment2/list/filter/name` | `file_assemble_control/src/lib.rs:954/1401` | Authenticated | 无 Session；返回 id/name/person | 元数据 | P2 | 待办 | t260 |
| IDOR-P2-17 | cms_assemble_control | GET `/appinfo/alias`、`/categoryinfo/alias` | `cms_assemble_control/src/lib.rs:744/1546` | Authenticated | 无 Session | 元数据 | P2 | 待办 | t237/t254 |
| IDOR-P2-18 | cms_assemble_control | GET `/document/batch/{id}/status`、`/document/batch/{id}/mockdeletetoget` | `cms_assemble_control/src/lib.rs:11411/11465` | Authenticated | 无 Session；COUNT 元数据 | 元数据 | P2 | 待办 | t237/t254 |
| IDOR-P2-19 | cms_assemble_control | GET `/document/filter/count`、`/document/document/fields` | `cms_assemble_control/src/lib.rs:9266/9239` | Authenticated | 无 Session | 元数据 | P2 | 待办 | t254 |
| IDOR-P2-20 | organization_assemble_express | person auth info / nick / name 族 | 待补（t237 批次 1 只给族级结论） | Authenticated | 无 Session | 元数据 | P2 | 待补行号 | t237 |
| IDOR-P2-21 | organization_assemble_express | unit check（Public） | 待补 | Public | 仅返回姓名/单位名 | 元数据 | P2 | 待补行号 | t237 |
| IDOR-P2-22 | 多模块 | share 列表、hotpic、appdict/workcompleted 元数据等 t257 P2 族 | 待补（t257 批次只给族级计数约 10 条） | Authenticated | 无 Session 或无归属 | 元数据 | P2 | 待补行号 | t257 |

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
| IDOR-P3-14 | processplatform_assemble_surface | 145 个非 GET 只读绑定（约 90 个多方法族，174 个 handler 族） | 明细见 t268/t272 task output；示例：`read.rs:865/888/991/1075/1136/1159/482/570/775/797/819/842`、`task.rs:1072/1095/1198/1259/1305/1389/1412/1461/453/475/587/609/837/859/980/1003`、`taskcompleted.rs:884/953/1017/1043/502/590/817/839`、`work.rs:9/781/804/975/1036/1222/908/930/1337/1383/1472/1579/1645`、`workcompleted.rs:54/328/350/418/463/509`、`sign.rs:133/67`、`record.rs:161`、`review.rs:489/376/398` 等 | 多方法映射同一只读 SELECT | P3 | 已开 t282；405 前需逐 handler 复读 | t268/t272 |

## 4. t254 误报纠正记录

- `GET /document/{id}/view`、`GET /document/{id}/publish/html`、`GET /data/document/{id}/array/data`：t254 报为 P1；t257 复读后确认均有 Session/文档读门（`cms_gate_document_read`/`u3_gate_document`/`require_session`），captain 明确「已被门控，不算」。已从有效 P1 清单撤回。
- `GET /anonymous/document/{id}/view`：与 `/document/{id}/view` 同为 `cms_assemble_control/src/lib.rs:680`，t257 一并复核为有门。captain 的纠正口径只点名三条，此条按同 handler 处理并在此标注。
- `GET /file/share/download/share/{shareId}/file/{fileId}`：不属于误报，但 t227（6d22de15d）已修 share 下载，按去重不再报。

## 5. 统计

> 批次计数互相重叠，去重后按族计；「已修」只算有源码提交的。

| 维度 | 数量 | 说明 |
|---|---|---|
| P0 | 0 证实 | 所有已读路径至少需登录；Public 前缀端点或只返回元数据，或 handler 另有门 |
| P1（去重后族级） | 16 条编号 | 已修 6（t238×4、t275×1、t227 share×1）；撤回 3-4；待办/待确认约 6 |
| P2 | 约 22 条编号 | 0 条完整收口；t275 只部分处理附件元数据 |
| P3 | 约 14 族 + 145 绑定 | 主要为元数据读与假写别名；t282 治理中 |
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

1. **P2-6**：`/appconfig/{appId}` 在批次里只给了 `cms_assemble_control/src/lib.rs:10575` 一次引用，需复读确认是否与 `/appinfo/alias` 等同族共享 handler。
2. **145 个非 GET 绑定**：t268 只输出程序化初筛；t272 已做调用方分类，但逐个 handler 的「是否纯 SELECT」只抽验了 6 个例外，405 前必须逐条复读。
3. **t257 的约 10 条 P2**：目前只有族级结论（form/list/all、document 元数据、share 列表、hotpic、appdict/workcompleted 元数据），缺逐条 file:line。
4. **t254 的 42 条**：完整清单只在消息与 task output 中，本表只收录了有明确行号或与后续批次去重的部分。
5. **IDOR-07/IDOR-08**：t275 只修改 `processplatform_assemble_surface/src/attachment.rs`；`processplatform_service_processing/src/lib.rs:3629/3651` 是否同族修复需复核。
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
