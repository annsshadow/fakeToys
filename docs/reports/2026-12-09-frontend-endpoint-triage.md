# 前端无后端路径端点清理判定（第二轮企业级交付）

- 日期：2026-12-09
- 依据：docs/reports/2026-12-09-lifecycle-audit.md（§2.4 前端 API 面、§3 归属、§4 优先级）；复算脚本 Temp/lifecycle-audit/triage2.mjs
- 复算：`node Temp/lifecycle-audit/triage2.mjs`（读取 Temp/lifecycle-audit/backend-routes.ndjson 与 Temp/lifecycle-audit/fe-layer-unmatched2.md，对照当前 oa4rust/frontend/packages/apis/src/index.ts 源码）

## 口径

- 审计报告口径为 84 条（按调用点计数）。本判定按 method+path 去重，得到 78 条：77 条落在 `oa4rust/frontend/packages/apis/src/index.ts`，1 条（`DELETE /program/collect/delete/{}`）在移动端文件、不在本包。去重差异来自同一路径的多处调用（如 `messageApi.msgSend` 在 L248/L321/L1169 三处）。
- 后端路由集合 = axum 实际注册（backend-routes.ndjson 1621 条 + `oa4rust/backend/crates/organization_assemble_control/src/u2_router.rs` 人工复核）。`UPLOAD` 实为 POST，已归一。
- 消费面扫描：oa4rust/frontend 下 337 个前端源文件；上表各门面除 `packages/apis/src` 内部（index.ts / export.ts / *.test.ts）外无任何视图或应用引用。

## 判定规则

| 规则 | 含义 |
| --- | --- |
| R1 | 改前端调用到已注册路径（本轮复核：无可安全改写的条目，见下） |
| R2 | 保留方法并加 `/** @dead ... */` 标记 + 书面理由（P2 legacy，审计明确不逐个接） |
| R3 | 保留，归 backend-api 补路由/定动词（P0/P1 或动词不一致） |
| R4 | 不在本包范围（移动端，归 mobile-fixer） |

## 汇总

| 判定 | 条数 |
| --- | --- |
| R3 保留 | 67 |
| R2 保留+@dead（已有） | 1 |
| R2 保留+@dead（本轮新增） | 6 |
| R3 保留（不改动词） | 2 |
| R4 不在本包 | 1 |

## 逐条清单

### messageApi（3）

| 方法 | 路径 | 行号 | 后端状态 | 判定与依据 |
| --- | --- | --- | --- | --- |
| GET | `/message/assemble/communicate/im/conversation/list/my` | L242,318 | 无匹配路径 | R3 保留：审计 §3 P1：消息 IM 归 backend-api |
| POST | `/message/assemble/communicate/im/msg` | L248,321,1175 | 无匹配路径 | R3 保留：审计 §3 P1：消息 IM 归 backend-api |
| POST | `/message/assemble/communicate/im/conversation/{}/read` | L258 | 无匹配路径 | R3 保留：审计 §3 P1：消息 IM 归 backend-api |

### imApi（1）

| 方法 | 路径 | 行号 | 后端状态 | 判定与依据 |
| --- | --- | --- | --- | --- |
| POST | `/message/assemble/communicate/im/msg/list/{}/{}` | L320 | 无匹配路径 | R3 保留：审计 §3 P1：消息 IM 归 backend-api |

### jpushApi（2）

| 方法 | 路径 | 行号 | 后端状态 | 判定与依据 |
| --- | --- | --- | --- | --- |
| PUT | `/jpush/core/entity/template/{}` | L362 | 无匹配路径 | R2 保留+@dead（已有）：R315 已标记：后端仅 GET template/{id}，无 update 路由 |
| GET | `/jpush_assemble_control/template/list` | L366 | 无匹配路径 | R2 保留+@dead（本轮新增）：审计 §4 P2：legacy 端点不逐个接；无视图消费方 |

### correlationApi（4）

| 方法 | 路径 | 行号 | 后端状态 | 判定与依据 |
| --- | --- | --- | --- | --- |
| POST | `/correlation/core/express/sync` | L376 | 路径存在、方法不符（后端 GET） | R3 保留：审计 §3.2：方法不一致归 backend-api 决定补路由或改动词 |
| DELETE | `/correlation/service/processing/delete/{}` | L379 | 无匹配路径 | R3 保留：审计 §3.2：方法不一致归 backend-api 决定补路由或改动词 |
| PUT | `/correlation/service/processing/save/{}` | L381 | 无匹配路径 | R3 保留：审计 §3.2：方法不一致归 backend-api 决定补路由或改动词 |
| DELETE | `/correlation/service/processing/unlink/{}/{}/{}/{}` | L384 | 无匹配路径 | R3 保留：审计 §3.2：方法不一致归 backend-api 决定补路由或改动词 |

### cacheApi（2）

| 方法 | 路径 | 行号 | 后端状态 | 判定与依据 |
| --- | --- | --- | --- | --- |
| POST | `/cache/commonscript/flush` | L397 | 路径存在、方法不符（后端 GET） | R3 保留（不改动词）：审计 §3.2：flush 有副作用，应由后端改 POST；前端不得改 GET |
| POST | `/cache/config/flush` | L398 | 路径存在、方法不符（后端 GET） | R3 保留（不改动词）：审计 §3.2：flush 有副作用，应由后端改 POST；前端不得改 GET |

### sysResourceApi（1）

| 方法 | 路径 | 行号 | 后端状态 | 判定与依据 |
| --- | --- | --- | --- | --- |
| GET | `/sysresource/list` | L405 | 无匹配路径 | R2 保留+@dead（本轮新增）：审计 §4 P2：其余 legacy 端点不逐个接；无视图消费方 |

### consoleApi（1）

| 方法 | 路径 | 行号 | 后端状态 | 判定与依据 |
| --- | --- | --- | --- | --- |
| GET | `/console/list` | L418 | 无匹配路径 | R2 保留+@dead（本轮新增）：审计 §4 P2：其余 legacy 端点不逐个接；无视图消费方 |

### exportApi（1）

| 方法 | 路径 | 行号 | 后端状态 | 判定与依据 |
| --- | --- | --- | --- | --- |
| GET | `/export/result/flag/{}` | L425 | 无匹配路径 | R2 保留+@dead（本轮新增）：审计 §4 P2：其余 legacy 端点不逐个接；无视图消费方 |

### importApi（1）

| 方法 | 路径 | 行号 | 后端状态 | 判定与依据 |
| --- | --- | --- | --- | --- |
| POST | `/importmodel/id/{}/execute` | L432 | 无匹配路径 | R2 保留+@dead（本轮新增）：审计 §4 P2：其余 legacy 端点不逐个接；无视图消费方 |

### anonymousApi（1）

| 方法 | 路径 | 行号 | 后端状态 | 判定与依据 |
| --- | --- | --- | --- | --- |
| GET | `/anonymous/surface/appdict/{}` | L447 | 无匹配路径 | R2 保留+@dead（本轮新增）：审计 §4 P2：其余 legacy 端点不逐个接；无视图消费方 |

### processServiceApi（2）

| 方法 | 路径 | 行号 | 后端状态 | 判定与依据 |
| --- | --- | --- | --- | --- |
| POST | `/processplatform/service/processing/task/list/paging/{}/{}` | L485 | 无匹配路径 | R3 保留：审计 §3 P1：流程设计器归 backend-api |
| POST | `/processplatform/service/processing/work/list/paging/{}/{}` | L487 | 无匹配路径 | R3 保留：审计 §3 P1：流程设计器归 backend-api |

### queryViewApi（18）

| 方法 | 路径 | 行号 | 后端状态 | 判定与依据 |
| --- | --- | --- | --- | --- |
| GET | `/queryview/list/{}` | L496 | 无匹配路径 | R3 保留：审计 §3 P0：queryview 执行族归 backend-api |
| GET | `/queryview/list` | L497 | 无匹配路径 | R3 保留：审计 §3 P0：queryview 执行族归 backend-api |
| POST | `/queryview/execute/{}` | L498 | 无匹配路径 | R3 保留：审计 §3 P0：queryview 执行族归 backend-api |
| POST | `/queryview/execute/v2/{}` | L499 | 无匹配路径 | R3 保留：审计 §3 P0：queryview 执行族归 backend-api |
| GET | `/queryview/bundle/{}` | L500 | 无匹配路径 | R3 保留：审计 §3 P0：queryview 执行族归 backend-api |
| POST | `/queryview/bundle/v2/{}` | L501 | 无匹配路径 | R3 保留：审计 §3 P0：queryview 执行族归 backend-api |
| GET | `/queryview/excel/{}` | L502 | 无匹配路径 | R3 保留：审计 §3 P0：queryview 执行族归 backend-api |
| GET | `/queryview/flag/{}` | L503 | 无匹配路径 | R3 保留：审计 §3 P0：queryview 执行族归 backend-api |
| POST | `/queryview/importmodel/list/{}/{}` | L505 | 无匹配路径 | R3 保留：审计 §3 P0：queryview 执行族归 backend-api |
| POST | `/queryview/importmodel/execute` | L506 | 无匹配路径 | R3 保留：审计 §3 P0：queryview 执行族归 backend-api |
| POST | `/queryview/morelikethis` | L507 | 无匹配路径 | R3 保留：审计 §3 P0：queryview 执行族归 backend-api |
| POST | `/queryview/neural` | L508 | 无匹配路径 | R3 保留：审计 §3 P0：queryview 执行族归 backend-api |
| POST | `/queryview/stat` | L511 | 无匹配路径 | R3 保留：审计 §3 P0：queryview 执行族归 backend-api |
| POST | `/queryview/statement` | L512 | 无匹配路径 | R3 保留：审计 §3 P0：queryview 执行族归 backend-api |
| POST | `/queryview/table/list/paging/{}/{}` | L513 | 无匹配路径 | R3 保留：审计 §3 P0：queryview 执行族归 backend-api |
| GET | `/queryview/table/row/{}/{}` | L514 | 无匹配路径 | R3 保留：审计 §3 P0：queryview 执行族归 backend-api |
| GET | `/queryview/view/{}` | L515 | 无匹配路径 | R3 保留：审计 §3 P0：queryview 执行族归 backend-api |
| POST | `/queryview/view/list/paging/{}/{}` | L516 | 无匹配路径 | R3 保留：审计 §3 P0：queryview 执行族归 backend-api |

### programCenterApi（34）

| 方法 | 路径 | 行号 | 后端状态 | 判定与依据 |
| --- | --- | --- | --- | --- |
| POST | `/program/agent/create` | L526 | 无匹配路径 | R3 保留：审计 §3 P1：program 管理中心归 backend-api |
| PUT | `/program/agent/save/{}` | L528 | 无匹配路径 | R3 保留：审计 §3 P1：program 管理中心归 backend-api |
| POST | `/program/agent/{}/enable` | L529 | 无匹配路径 | R3 保留：审计 §3 P1：program 管理中心归 backend-api |
| POST | `/program/agent/{}/disable` | L530 | 无匹配路径 | R3 保留：审计 §3 P1：program 管理中心归 backend-api |
| POST | `/program/application/create` | L533 | 无匹配路径 | R3 保留：审计 §3 P1：program 管理中心归 backend-api |
| PUT | `/program/application/save/{}` | L534 | 无匹配路径 | R3 保留：审计 §3 P1：program 管理中心归 backend-api |
| GET | `/program/appstyle/current` | L536 | 无匹配路径 | R3 保留：审计 §3 P1：program 管理中心归 backend-api |
| PUT | `/program/appstyle/current/update` | L537 | 无匹配路径 | R3 保留：审计 §3 P1：program 管理中心归 backend-api |
| GET | `/program/appstyle/image/application/top/{}` | L538 | 无匹配路径 | R3 保留：审计 §3 P1：program 管理中心归 backend-api |
| GET | `/program/dict/list` | L543 | 无匹配路径 | R3 保留：审计 §3 P1：program 管理中心归 backend-api |
| POST | `/program/dict` | L544 | 无匹配路径 | R3 保留：审计 §3 P1：program 管理中心归 backend-api |
| GET | `/program/config/list` | L546 | 无匹配路径 | R3 保留：审计 §3 P1：program 管理中心归 backend-api |
| GET | `/program/config/{}` | L547 | 无匹配路径 | R3 保留：审计 §3 P1：program 管理中心归 backend-api |
| POST | `/program/market/list/paging/{}/{}` | L549 | 无匹配路径 | R3 保留：审计 §3 P1：program 管理中心归 backend-api |
| GET | `/program/market/{}` | L550 | 无匹配路径 | R3 保留：审计 §3 P1：program 管理中心归 backend-api |
| GET | `/program/module/list` | L552 | 无匹配路径 | R3 保留：审计 §3 P1：program 管理中心归 backend-api |
| POST | `/program/invoke/{}/execute` | L554 | 无匹配路径 | R3 保留：审计 §3 P1：program 管理中心归 backend-api |
| GET | `/program/schedule/list` | L556 | 无匹配路径 | R3 保留：审计 §3 P1：program 管理中心归 backend-api |
| POST | `/program/schedule/create` | L557 | 无匹配路径 | R3 保留：审计 §3 P1：program 管理中心归 backend-api |
| POST | `/program/deploy` | L559 | 无匹配路径 | R3 保留：审计 §3 P1：program 管理中心归 backend-api |
| GET | `/program/code/list` | L561 | 无匹配路径 | R3 保留：审计 §3 P1：program 管理中心归 backend-api |
| POST | `/program/prompterrorlog/list/paging/{}/{}` | L564 | 无匹配路径 | R3 保留：审计 §3 P1：program 管理中心归 backend-api |
| POST | `/program/unexpectederrorlog/list/paging/{}/{}` | L566 | 无匹配路径 | R3 保留：审计 §3 P1：program 管理中心归 backend-api |
| POST | `/program/warnlog/list/paging/{}/{}` | L567 | 无匹配路径 | R3 保留：审计 §3 P1：program 管理中心归 backend-api |
| GET | `/program/captcha/list` | L569 | 无匹配路径 | R3 保留：审计 §3 P1：program 管理中心归 backend-api |
| POST | `/program/captcha/create` | L570 | 无匹配路径 | R3 保留：审计 §3 P1：program 管理中心归 backend-api |
| GET | `/program/captcha/{}` | L571 | 无匹配路径 | R3 保留：审计 §3 P1：program 管理中心归 backend-api |
| GET | `/program/datastructure/list` | L573 | 无匹配路径 | R3 保留：审计 §3 P1：program 管理中心归 backend-api |
| POST | `/program/andfx/pull` | L575 | 无匹配路径 | R3 保留：审计 §3 P1：program 管理中心归 backend-api |
| GET | `/program/dingding/code/{}` | L576 | 无匹配路径 | R3 保留：审计 §3 P1：program 管理中心归 backend-api |
| GET | `/program/mpweixin/menu` | L577 | 无匹配路径 | R3 保留：审计 §3 P1：program 管理中心归 backend-api |
| GET | `/program/qiyeweixin/code/{}` | L578 | 无匹配路径 | R3 保留：审计 §3 P1：program 管理中心归 backend-api |
| GET | `/program/welink/code/{}` | L579 | 无匹配路径 | R3 保留：审计 §3 P1：program 管理中心归 backend-api |
| GET | `/program/zhengwudingding/code/{}` | L580 | 无匹配路径 | R3 保留：审计 §3 P1：program 管理中心归 backend-api |

### documentApi（5）

| 方法 | 路径 | 行号 | 后端状态 | 判定与依据 |
| --- | --- | --- | --- | --- |
| POST | `/document/draft/list/paging/{}/{}` | L594 | 无匹配路径 | R3 保留：审计 §3.2：document 动词不一致归 backend-api |
| POST | `/document/filter/list` | L595 | 无匹配路径 | R3 保留：审计 §3.2：document 动词不一致归 backend-api |
| POST | `/document/batch` | L597 | 无匹配路径 | R3 保留：审计 §3.2：document 动词不一致归 backend-api |
| GET | `/document/category/list` | L598 | 无匹配路径 | R3 保留：审计 §3.2：document 动词不一致归 backend-api |
| GET | `/document/cipher/list/{}` | L599 | 无匹配路径 | R3 保留：审计 §3.2：document 动词不一致归 backend-api |

### collectApi（1）

| 方法 | 路径 | 行号 | 后端状态 | 判定与依据 |
| --- | --- | --- | --- | --- |
| DELETE | `/program/collect/delete/{}` | 不在本包 | 无匹配路径 | R4 不在本包：移动端文件，审计 §3 归 mobile-fixer |

## 组织域（org-admin 本职）核对

组织域的审计条目在 t9 P0#3 已对齐，本轮复核仍成立，无需再改：
- 组织导出：`orgApi.exportAll` GET（index.ts:125）↔ lib.rs:5501 GET；`orgApi.exportResult` GET（index.ts:126）↔ lib.rs:5502 GET。legacy `exportApi.result` 无后端路径，本轮已 @dead。
- 群组成员增删：`orgApi.groupAddMember/groupDeleteMember` PUT（index.ts:86-89）↔ u2_router.rs:128,130 PUT（mockputtopost 为 POST 兼容别名）。legacy `group/{flag}/add|delete/member` 的 GET 注册来自 lib.rs 旧表面，不改变前端选择。
- 人员模糊查询：`orgApi.personSearch` PUT（index.ts:118-119）↔ u2_router.rs:60 PUT；`/person/list/like` 的 POST 注册在 lib.rs:5604，属旧表面。

## 为何标记而不是删除方法

- `oa4rust/frontend/packages/apis/src/index.ts` 头注（:9）约定：后端未实现的遗留 o2web 表面用 `@dead` 注释标记。
- `api-coverage-generated.test.ts` 是生成物、逐方法枚举并实际调用；仓库内无生成器脚本，手工删除方法会破坏该测试且无法再生成。
- 这些门面没有任何视图消费方，删除不产生用户可见收益；`@dead` 已足以阻止误用，且保留后端口径补齐后重新启用的可能。

## 未改前端动词的理由

- `cacheApi.flushCommonScript/flushConfig`：后端当前注册 GET，但 flush 有副作用。审计 §3.2 明确应由后端改为 POST；前端保持 POST，不得为对齐而改成 GET。
- `correlationApi.sync`：后端注册的是 GET /correlation/core/express/sync。同步语义与动词归属由 backend-api 判定，前端不擅自改 GET。
- `jpushApi.templateUpdate`：后端只有 GET template/{id}（读），与 update 语义不等价，保持 @dead。
