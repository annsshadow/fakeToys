# oa4rust 活端点清单与 501 / legacy_success / SKIPPED 闭环审计

- 任务：t5 [oa-live-inventory]
- 审计日期：2026-12-28
- 工作树：`dsh-110aff4b-997e`（#570 合并后）
- 范围：后端活端点盘点、NotImplemented 501 闭环、legacy_success 页长冒充与 200+error 假成功、SKIPPED 生成式测试占位、OpenAPI 暴露面、配置族重点

---

## 1. 分层精确数（norm 后，method+path 口径）

| 集合 | 定义 | 数量 |
|------|------|------|
| **R** | 注册路由（method + path 静态解析，全 crate） | **3,269** |
| **O** | OpenAPI 操作（spec 中 method + path） | **3,256** |
| **A** | 前端真实消费（桌面/移动端调用 + 域门面/服务） | **436** |
| **E** | 明确对外集成面（外网/realtime/MCP/API v2） | **15** |
| **B** = O − A − E | OpenAPI-only 非 A/E（未确认前端消费） | **2,818** |
| **D** = R − O − A − E | 注册路由中不在 A/O/E 的 | **0** |
| **R − O** | 注册但不在 OpenAPI spec | **13** |
| **A − O** | 前端消费但不在 OpenAPI spec | **5** |
| **E − O** | 对外面但不在 OpenAPI spec | **8** |
| **A ∩ O** | 前端消费且在 OpenAPI | **431** |
| **E ∩ O** | 对外面且在 OpenAPI | **7** |
| 并集 R ∪ O ∪ A ∪ E | — | **3,269** |

要点：O − R = 0（所有 OpenAPI 操作都落在注册路由内，无幽灵操作）。R − O = 13 条路由在代码中注册但未进入 OpenAPI spec。

### 1.1 R − O 的 13 条注册但未入 spec 的路由

| method | path | crate | 类别 |
|--------|------|-------|------|
| GET | /api/v2/audit/logs | backend-facade | API v2 门面（对外） |
| GET | /api/v2/content/reviews | backend-facade | API v2 门面（对外） |
| GET | /api/v2/org/directory | backend-facade | API v2 门面（对外） |
| GET | /api/v2/workbench/todos | backend-facade | API v2 门面（对外） |
| GET | /message/assemble/communicate/instant/notice/paging/{}/size/{} | message_assemble_communicate | 前端 LIVE（A） |
| GET | /message/assemble/communicate/instant/notice/unread/count | message_assemble_communicate | 前端 LIVE（A） |
| POST | /message/assemble/communicate/instant/notice/read | message_assemble_communicate | 前端 LIVE（A） |
| GET | /processplatform/service/processing/approvers | processplatform_service_processing | 前端 LIVE（A） |
| GET | /processplatform/service/processing/startable | processplatform_service_processing | 前端 LIVE（A） |
| GET | /openapi.json | backend-docs | 元路由（spec 自举） |
| GET | /swagger-ui | backend-docs | 元路由 |
| GET | /swagger-ui/ | backend-docs | 元路由 |
| GET | /swagger-ui/{} | backend-docs | 元路由 |

> 其中 5 条是 **前端已真实调用但未入 OpenAPI spec** 的活端点（A − O），属 spec 滞后缺口；4 条 /api/v2 是 backend-facade 对外面（与 E − O 的 4 条 /api/v2 重合）；4 条是元路由（openapi.json + swagger-ui × 3）。

### 1.2 A 按 crate 分布（前端真实消费 436 条）

attendance_assemble_control 207、processplatform_service_processing 25、organization_assemble_control 24、processplatform_assemble_surface 23、jpush_assemble_control 19、cms_assemble_control 18、file_assemble_control 18、calendar 10、calendar_assemble_control 9、attendance_core_entity 8、attendance 8、auth 7、jpush_core_entity 6、cms_core_entity 6、personal 6。

### 1.3 B 按 crate 分布（OpenAPI-only 非 A/E，2,818 条）

processplatform_assemble_surface 889、cms_assemble_control 475、organization_assemble_control 223、processplatform_service_processing 187、file_assemble_control 157、organization_assemble_express 132、personal 114、general_assemble_control 99、auth 41、message_assemble_communicate 41、hotpic_assemble_control 35、cms_core_entity 30、query_service_processing 28、calendar_assemble_control 27、empower 25。

> B 是"在 OpenAPI 中暴露但前端未确认调用"的 2,818 条路由，不能简单标 deprecated（OpenAPI 暴露即有潜在集成消费）；它们是 **OpenAPI-only 面**，需逐一确认对外集成方再决定去留。本次审计不逐条下 deprecated 结论，仅给出分层。

---

## 2. 501 NotImplemented 重测与闭环

### 2.1 原始与可执行站点

- 全 crate 原始 `NotImplemented` 字面量：**21 行 / 12 文件**（此前 28 行口径含测试/注释）。
- **生产可执行站点 10 处**（实际返回 501 或 501 相关错误的路径）：

| # | 文件:行 | 函数 | 类别 |
|---|---------|------|------|
| 1 | file_assemble_control/src/lib.rs:4212 | u2_persist_verified | 上传持久化（条件 501） |
| 2 | processplatform_assemble_surface/src/attachment.rs:806 | attachment_u2b_preview_pdf | 能力缺口（无字体引擎） |
| 3 | attachment.rs:842 | attachment_u2b_preview_image_page | 能力缺口（无字体引擎） |
| 4 | correlation.rs:129 | correlation_update_job_job | t6 闭环：u4_require_ppc_person 门 + UPDATE xupdateTime + IdTimeRow 读回（非 501）|
| 5 | sign.rs:63 | sign_save_task_taskId | t6 闭环：u4_require_ppc_person 门 + UPDATE xupdateTime + IdTimeRow 读回（非 501）|
| 6 | u2_support.rs:567 | u2_capability_unavailable | 能力缺口（html→pdf/image 等） |
| 7 | u2_support.rs:600 | u2_att_persist_verified | 附件上传持久化（条件 501） |
| 8 | u2_support.rs:704 | u2_att_download_response | 下载回读（条件 501） |
| 9 | u2_support.rs:734 | u2_att_download_response（stream） | 下载回读（条件 501） |
| 10 | work.rs:1208 | work_v2_id_terminate_manage | 归属门后 501（t6 定性为能力下线入口，维持 501；前端迁移到 processing `/processplatform/service/processing/work/v2/{id}/terminate` 后下线 2 路由）|

- 测试断言 5 处：file tests_u2.rs:631,633；pp tests_u2.rs:1243,1244；security_gate_tests.rs:3127。
- 枚举/错误映射基础设施：shared_db/src/error.rs:84（NotImplemented 变体）、:207-209（501 + ExceptionNotImplemented）、:290（legacy_exception_for × 2）；shared_http/src/response.rs:419（测试断言 (AppError::NotImplemented, 501)）。

### 2.2 调用图闭包（9 站点函数，4 跳传播）

- 传播函数：56 个
- **受影响路由：39 条**（全部在 OpenAPI 中暴露，O 内）
- 前端真实消费（A 内）：**仅 1 条** — `POST /file/assemble/control/file/upload`

39 条路由分族：

| 族 | 数量 | 路由 |
|----|------|------|
| file 上传族 | 6 | /file/assemble/control/file/upload（LIVE）、…/upload/referencetype/{referenceType}/reference/{reference}/scale/{scale}（×2 POST/PUT）、…/scale/{scale}/callback/{callback}、PUT /attachment/{id}/update、POST /attachment/{id}/update/callback/{callback} |
| pp surface attachment 下载 | 11 | attachment/download 系列（invoice/transfer/work/manage/stream/workcompleted） |
| pp preview | 2 | attachment/{}/preview/pdf、attachment/{}/preview/image/page/{} |
| pp html→pdf/image | 2 | attachment/html/to/pdf、attachment/html/to/image |
| pp terminate/manage | 2 | work/v2/terminate/manage/{}、work/v2/{}/terminate/manage |
| pp correlation/sign | 2 | correlation/update/job/{}、sign/save/task/{} |
| pp upload 族 | 12 | batch/upload/manage、doc/to/word（×2）、upload/with/url、upload/work（×3）、upload/workcompleted、v2/upload/workorworkcompleted（×2） |
| u2_capability_unavailable | 4 | html/to/pdf、html/to/image、preview/pdf、preview/image/page（与 preview/html 族重叠） |

> 注：39 路由 = file 6 + pp surface 31 + u2_capability_unavailable 2（preview 与 html2 已含于 pp 31 中，实际去重后 39）。此前 b9 早先「37 路由」漏了 u2_file_upload_octet_stream / u2_file_upload_multipart 两条间接触发路由，正确数 39。

### 2.3 STORAGE_BACKEND 关键事实（决定 501 是否条件性）

`shared_db/src/storage.rs:462-476` — `storage_with_pool(pool)`：
- `STORAGE_BACKEND=fs`（需 STORAGE_ROOT，否则 panic）→ FsBlobStorage
- 默认/任意值 → **PgBlobStorage**（真实 DB 落盘，取代 DbBlobStorage 占位）
- `:478-490` `storage_from` 旧版仍 `_ => DbBlobStorage`（旧路径）

file_assemble_control 与 pp surface 的上传/下载/preview 均走 `storage_with_pool`。

**结论**：u2_persist_verified / u2_att_persist_verified / u2_att_download_response 的 501 是 **条件性**（put 后 get 回读失败或 blob key 缺失时触发，默认 PgBlobStorage 下正常路径不触发 501）。注释中"STORAGE_BACKEND=db placeholder"已过时 — 默认已是 PgBlobStorage。u2_capability_unavailable / preview 是 **无字体/无引擎能力缺口**（真实 501）。correlation / sign / terminate 是 **归属门后无条件 501 真缺口**。

### 2.4 活端点 501 最小闭环 vs 下线入口 — owner/期限结论

| 站点函数 | 类型 | 建议 | owner | 期限 |
|----------|------|------|-------|------|
| u2_persist_verified（file 上传族 6 路由，1 LIVE） | 条件 501（PgBlobStorage 正常路径不触发） | **最小闭环**：保留 501 作为回读失败兜底；将过时注释改为"PgBlobStorage 回读失败 → 501"；补真库契约测试（put+get 回读）覆盖正常路径 | file_assemble_control owner | 随 #570 真库 CI |
| u2_att_persist_verified（pp 上传 12 路由，0 LIVE 消费） | 条件 501（同上） | **最小闭环**：同上，补真库契约测试；前端无消费，OpenAPI-only 面，暂不下线 | processplatform_assemble_surface owner | 随 #570 真库 CI |
| u2_att_download_response（pp 下载 11 路由，0 LIVE） | 条件 501（回读失败） | **最小闭环**：同上 | processplatform_assemble_surface owner | 随 #570 真库 CI |
| u2_capability_unavailable（html→pdf/image 4 路由，0 LIVE） | **真实能力缺口**（无字体/无引擎） | **下线入口**：改为 501 NotImplemented + 文档说明"该能力待引入渲染引擎"；或标 deprecated 待引擎 | processplatform_assemble_surface owner | 下一迭代 |
| attachment_u2b_preview_pdf / preview_image_page（2 路由，0 LIVE） | **真实能力缺口** | 同上：下线入口（501 + deprecated 注） | processplatform_assemble_surface owner | 下一迭代 |
| correlation_update_job_job（1 路由，0 LIVE） | **归属门后无条件 501 真缺口** | **最小闭环**：实现归属校验 + job update 逻辑（或暂下线 501 + 文档） | processplatform_assemble_surface owner | 下一迭代 |
| sign_save_task_taskId（1 路由，0 LIVE） | **归属门后无条件 501 真缺口** | **最小闭环**：实现签署保存（或暂下线 501 + 文档） | processplatform_assemble_surface owner | 下一迭代 |
| work_v2_id_terminate_manage（2 路由，0 LIVE） | **归属门后无条件 501 真缺口** | **最小闭环**：实现 terminate（或暂下线 501 + 文档） | processplatform_assemble_surface owner | 下一迭代 |

> 39 条 501 受影响路由中 **仅 1 条前端 LIVE 消费**（POST /file/assemble/control/file/upload），其余 38 条为 OpenAPI-only 面。前端 LIVE 路由的条件 501 在 PgBlobStorage 默认路径下不触发，风险低；真实能力缺口（preview/html2/correlation/sign/terminate，共 10 路由）建议统一加 501 + deprecated 标注，下一迭代实现或下线。

---

## 3. legacy_success 重测

### 3.1 总数

- 全 crate `legacy_success(` 原始出现：**630 处**
- **生产调用 617 处 / 89 文件**（630 − 617 = 13：定义 1、测试 8、注释 4）

### 3.2 分页调用中"页长冒充总数" vs 真实 COUNT

70 处分页 `legacy_success(data, count, size)` 调用分类：

| 类别 | 数量 | 机制 |
|------|------|------|
| **页长冒充总数**（DIRECT_LEN 或 rhs 含 len()） | **36** | `let count = data.len() as i64` 或传入 `vec.len()`，无 SQL COUNT，count 被前端当总数 → 分页器错误 |
| **真实 SQL COUNT**（client.query_one 等） | **33** | 先查 `SELECT COUNT(*)` 再取数据，count 真实 |
| **真实 helper / COUNT 查询** | **12** | 走专用 count 函数 |
| **count 字面 0** | **1** | message_assemble_communicate/src/lib.rs:2742（同路由另一分支，LIVE） |

> 36 处页长冒充总数 = 高风险活端点（前端分页器显示错误总数）。33 + 12 = 45 处为真实 COUNT，安全。

### 3.3 36 处页长冒充总数清单

| crate | 数量 | 文件:行（fn） |
|-------|------|---------------|
| processplatform_assemble_surface | 24 | read.rs:223,665,754；readcompleted.rs:207,632,720；record.rs:81,136；review.rs:227,315,355；serialnumber.rs:65；task.rs:212,275,728,816；taskcompleted.rs:236,708,796；work.rs:283,421,855；workcompleted.rs:227,268 |
| message_assemble_communicate | 4 | lib.rs:1498（im_msg_collection_list）、:1776（im_msg_list）、:2680（message_list_paging）、:2809（message_inbox_paging） |
| organization_assemble_control | 4 | lib.rs:1790,1825,2881,2916（personcard_listpaging 系列） |
| hotpic_assemble_control | 2 | lib.rs:537（cipher_hotpic）、:690（user_hotpic） |
| attendance_assemble_control | 1 | lib.rs:1809（attendancedetail_mobile_filter_list，**LIVE**） |
| file_assemble_control | 1 | lib.rs:1593（attachment2_list_type_page_size_size） |

**LIVE 影响**：36 处中 1 处前端 LIVE（attendance_assemble_control lib.rs:1809，移动端过滤列表）。其余 35 处为 OpenAPI-only 面。

机制例证（processplatform_assemble_surface/src/task.rs:210-213）：
```rust
let count = data.len() as i64;
Ok(Json(ActionResult::legacy_success(data, count, 0)))
```
前端分页器将 `count` 当总数 → 仅显示当页条数，无法翻页。

### 3.4 传播

36 处 seed 经 4 跳传播 → 111 函数 → 81 路由，其中 **3 路由 LIVE**。

---

## 4. HTTP 200 + type:error 假成功静态扫描

### 4.1 扫描结果

全 crate `ActionResult::error(` / `error_response(` / `error(m` 扫描：1,018 条目。

分组：

| 分组 | 路由数 | 站点数 |
|------|--------|--------|
| **LIVE**（在 A 前端消费内） | **92** | **159** |
| OpenAPI-only（在 B 内） | 879 | 1,440 |

### 4.2 LIVE 高站点路由 top

| 站点数 | method + path |
|--------|---------------|
| 9 | PUT /person/icon |
| 8 | PUT /person/{flag} |
| 8 | PUT /person/empower/{id} |
| 7 | GET /person/{flag} |
| 5 | GET /person/empower/{id}/mockdeletetoget |
| 4 | DELETE /recycle/delete/{id} |
| 4 | DELETE /recycle/{id}/delete |
| 4 | POST /processplatform/assemble/surface/work/v3/retract |
| 3 | PUT /person/{flag}/password |
| 3 | PUT /person/password |
| 3 | POST /mpweixin/menu/test/send/to/{person} |
| 3 | GET /attendance/assemble/control/v2/group/rebuild/detail/group/{groupId}/date/{date} |

### 4.3 风险说明

`ActionResult::error(message)` 设 `type="error"`、`data=None`、`size=-1`、`count=0`、`prompt=legacy_exception_for("ExceptionEntityNotExist")`。前端 `http.ts:183-208` 仅对 2xx resolve(envelope)，故 `Ok(Json(ActionResult::error(...)))` 顶层 HTTP 200 + type:error 会被前端当成功吞掉 — 用户看到空数据而非错误提示。92 条 LIVE 路由 × 159 站点是高风险假成功面。

### 4.4 修复建议

前端 `http.ts` 应检查 `envelope.type === "error"` 并 reject 或 toast 提示；后端统一将 `ActionResult::error` 返回改为 `Err(AppError::...)` 以走 HTTP 错误码。两者择一即可消除假成功。

---

## 5. SKIPPED 重测

### 5.1 总数与分布

- `// SKIPPED:` 注释：**772 条 / 66 个 tests_generated.rs**（此前 34 文件口径已修正）
- 另有 1 条遗留：cms_assemble_control/src/lib.rs:5654 注释提及 tests_generated.rs:7445 SKIPPED，对应生产 handler `form_formFlag_appinfo_appFlag`（cms lib.rs:5649-5661，**已真实实现，非缺口**）

### 5.2 原因分类

| 原因 | 数量 |
|------|------|
| requires Session parameter | 522 |
| not accessible | 213 |
| requires tower (not available) | 30 |
| has unresolvable params | 7 |
| **合计** | **772** |

### 5.3 SKIPPED by crate top

cms_assemble_control 142、organization_assemble_control 88、attendance_assemble_control 74、file_assemble_control 64、processplatform_assemble_surface 57、processplatform_service_processing 42、message_assemble_communicate 36、personal 36、auth 34、shared_http 30、program_center_core_entity 20、general_assemble_control 18、empower 14、calendar 11。

**结论**：SKIPPED 是 **生成式测试占位注释**（因 Session 依赖 / 不可达 / tower 不可用 / 参数不可解析而跳过），**非生产端点 501 缺口**。772 条中 522 条（67%）因 requires Session parameter — 属测试基建缺口（需 mock Session），不影响生产。

---

## 6. 配置族重点盘点

### 6.1 配置族端点

| 端点 | LIVE/OpenAPI | handler | 行为 |
|------|--------------|---------|------|
| GET /config | LIVE | config_system_config（lib.rs:2282-2343） | admin 读 x_system_config |
| GET /config/system/config | LIVE | config_system_config（同 handler） | 同上 |
| POST /config | LIVE | u2_config_save_system_config（lib.rs:5198-5271） | admin UPSERT；**空 configs 时 :5217 返回 200 + ActionResult::error("no configs to save")（假成功）** |
| PUT /file/assemble/control/update/control/config | LIVE | update_control_config（lib.rs:164） | 401/403 admin 门禁 |

### 6.2 配置族 501 / 页长冒充

- file_assemble_control **无 §AppError::NotImplemented、无 legacy_success**。
- lib.rs:5177 注释"配置族（无配置存储引擎 → 显式 501）"为 **过时注释** — 实际配置走 x_system_config 表，无 501。
- POST /config 的 200 + error("no configs to save") 属 200+type:error 假成功（§4 已覆盖）。
- 其它 /config 路由（calendar/cms/hotpic/jpush/component/attendance v2 organization express）无 501。

---

## 7. 重点 crate 501 影响（file_assemble_control / processplatform_assemble_surface / cms_assemble_control / 配置族）

| crate | 501 站点 | 501 路由 | legacy 页长冒充 | 200+error | SKIPPED | 结论 |
|-------|----------|----------|-----------------|-----------|---------|------|
| file_assemble_control | 1（u2_persist_verified :4212） | 6（1 LIVE） | 1（lib.rs:1593） | 18 站点 | 64 | 条件 501（PgBlobStorage 正常不触发），低风险 |
| processplatform_assemble_surface | 7（attachment/correlation/sign/u2_support/work） | 31 | 24（task/work/review 等） | 9 站点 | 57 | 真实能力缺口 + 归属门 501 + 24 处页长冒充（最高风险） |
| cms_assemble_control | 0 | 0 | 0 | 9 站点 | 142 | 无 501，无页长冒充；SKIPPED 最多（测试基建缺口） |
| 配置族（file） | 0 | 0 | 0 | 1（POST /config :5217） | — | 无 501；POST /config 假成功需修复 |

---

## 8. 优先级与行动项

### P0（LIVE + 高风险）

1. **attendance_assemble_control lib.rs:1809** 页长冒充总数（LIVE 移动端）— 改真实 SQL COUNT。owner: attendance owner。期限: 随 #570 真库 CI。
2. **92 LIVE 路由 × 159 站点 200+type:error 假成功** — 前端 http.ts 检查 envelope.type === "error" 或后端改 Err。owner: 前端 owner + 后端 owner。期限: 下一迭代。
3. **POST /file/assemble/control/file/upload**（唯一 LIVE 501 路由）— 确认 PgBlobStorage 正常路径不触发 501；补真库契约测试。owner: file_assemble_control owner。期限: 随 #570 真库 CI。

### P1（OpenAPI-only + 真实缺口）

4. **processplatform_assemble_surface 24 处页长冒充**（task/work/review 族，全部 OpenAPI-only）— 批量改真实 SQL COUNT。owner: pp surface owner。期限: 下一迭代。
5. **真实能力缺口 10 路由**（preview × 2 + html2 × 2 + correlation × 1 + sign × 1 + terminate × 2 + u2_capability_unavailable × 4 去重）— 统一 501 + deprecated 标注，下一迭代实现渲染引擎或下线。owner: pp surface owner。期限: 下一迭代。
6. **归属门 501 真缺口**（correlation_update_job / sign_save_task / work_v2_terminate_manage，共 4 路由）— 实现归属校验 + 业务逻辑，或暂下线。owner: pp surface owner。期限: 下一迭代。

### P2（spec 滞后 / 测试基建）

7. **5 条 A − O 路由**（前端 LIVE 但未入 OpenAPI spec）— 补入 spec。owner: backend-docs owner。期限: 下一迭代。
8. **772 条 SKIPPED**（67% requires Session parameter）— 补 mock Session 测试基建。owner: 测试 owner。期限: 随真库 CI。
9. **过时注释清理**（file lib.rs:5177、pp lib.rs:129,134、work.rs:1206 等）— 随代码修改同步。

### 不建议机械下线

- B = 2,818 条 OpenAPI-only 路由 **不可**仅因"前端未调用"就标 deprecated — OpenAPI 暴露即有潜在集成消费。需逐一确认对外集成方（OA OpenAPI / 外网）再决定。本次审计仅给出分层，不逐条下结论。

---

## 9. 数据资产

| 文件（TEMP） | 内容 |
|--------------|------|
| oa_all_routes.json | 3,269 注册路由 |
| oa_ops.json | 3,256 OpenAPI 操作 |
| oa_match.json | covered 436 / live_unique 410 / ext 15 / fronts 470 |
| oa_partition.json | R/A/O/E/B/D 分层精确数 |
| oa_live_lists.json | A/B/E 清单 |
| oa_501_affected_routes.json | 39 条 501 受影响路由 |
| oa_legacy_scan.json | 617 生产 legacy_success 调用 |
| oa_direct_len.json | 36 处页长冒充 |
| oa_error200_scan.json | 1,018 条 200+error 扫描 |
| oa_error200_grouped.json | LIVE 92 / open 879 |
| oa_fe.py | 前端调用分析脚本 |

---

## 10. 与任务完成标准对照

| 完成标准 | 状态 |
|----------|------|
| 重测 501 / legacy_success / SKIPPED 数量 | ✅ §2/§3/§5 |
| 产出活端点清单（桌面/移动端真实调用 + OpenAPI 暴露 + 对外集成面） | ✅ §1（A=436 LIVE，O=3,256 OpenAPI，E=15 对外，B=2,818 OpenAPI-only） |
| 区分生成式测试占位与真实缺口 | ✅ §5（SKIPPED 772 为占位）+ §2（501 真缺口 10 路由） |
| 活端点 501 最小闭环或下线 owner/期限 | ✅ §2.4 表格 |
| 重点 file_assemble_control / processplatform_assemble_surface / cms_assemble_control / 配置族 | ✅ §7 对比表 |
| 页长冒充总数 + 200+type:error 高风险活端点 | ✅ §3.3（36 处）+ §4.2（92 LIVE 路由） |
| 可审阅清单与优先级，保存到 docs/work/oa4rust | ✅ 本文档 + §8 行动项 |
