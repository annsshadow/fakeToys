# t8：后端接口补齐与方法对齐（2026-12-09）

范围：`docs/reports/2026-12-09-lifecycle-audit.md` §4 的 P0#2、P1#4、P1#5，以及 t9 收敛
组织模块方法后遗留的两条（group sub/sup nested、person/list/like）。

## 结论总表

| # | 项 | 前端调用 | 后端原状 | 处理 | 理由 |
|---|---|---|---|---|---|
| 1 | 收藏删除（P0#2） | 移动端 `collect.vue:58` DELETE `/program/collect/delete/{id}`；`collectApi` 另有 GET `/program/collect/list` | 全工作区无 `/program/collect` 路由 | 新增 GET list + DELETE delete，见 `program_center_core_entity/src/handlers/collect.rs` | `program_center` crate 是空骨架（无 Cargo.toml、不在 workspace 成员表），`/program/*` 实际无人注册；新路径与已让渡的 list 路径不重叠。端点带会话门（401）、id 校验（400）、行存在性（404）、归属门（admin 放行，否则 person_id/creator_person 归一化匹配，空归属仅 admin）与软删除。 |
| 2 | cache flush（P1#4） | POST `/cache/config/flush`、`/cache/commonscript/flush`（`index.ts:392-393`） | GET 桩（`base_core_project/src/lib.rs`） | 同一 handler 追加 POST，GET 保留 | 前端以 POST 触发；补 POST 比改前端更小，且不破坏既有 GET 调用方。`base` crate 的 `/base/cache/*` 前缀无前端消费，不动。 |
| 3 | correlation sync | POST `/correlation/core/express/sync` | GET | 追加 POST | 同步端点无请求体，两种方法指向同一 handler。 |
| 4 | correlation save/delete/unlink | PUT save、DELETE delete、DELETE unlink（`index.ts:374-379`） | 均为 POST | 追加 PUT/DELETE | 前端方法；o2server 同一能力另有 POST，两种并存，不删旧方法。 |
| 5 | document batch | POST `/document/batch`（`index.ts:587`） | 只有 DELETE `/document/batch/{id}`、GET status 等 | 不补（书面结论） | 该前端 API 无页面调用方（仅 api-coverage 测试）。后端契约是按 id 的批量操作，集合路径 POST 无对应 o2server 动作；将来页面需要时，应先用具体用例定义语义再补。 |
| 6 | document draft list paging | POST `/document/draft/list/paging/{page}/{size}`（`index.ts:584`） | 无此路由（相近的只有 PUT `/document/draft/list/{id}/next/{count}`） | 不补（书面结论） | 无页面调用方，分页列语义未定义；不要为覆盖率造端点。 |
| 7 | jpush template update | PUT `/jpush/core/entity/template/{id}`（`index.ts:358`） | 只有 GET list / GET {id} | 不补（书面结论） | 前端已标 `@dead`，无调用方；后端无更新契约，凭空补写会扩大写面。 |
| 8 | group sub/sup nested | GET `group/{flag}/sub|sup/nested`（`@dead`） | 注册的是 `group/list/{flag}/sub|sup/nested`（`organization_assemble_control/src/lib.rs:5516-5518`） | 改前端路径指向真实路由 | 能力已存在，只是前端路径写错；不新增非契约别名，也不删这个有后端实现的能力。 |
| 9 | person/list/like | GET `person/list/like`（`index.ts:116`） | PUT（`u2_router.rs:54`）+ POST（legacy、mockputtopost） | 改前端为 PUT + `{ key }` body | 后端 PUT 是有测试的契约（`person_search_put_semantics_registered`），mockputtopost 说明 o2server 原语义就是 PUT；GET 会 405。 |

## 测试

- `program_center_core_entity/src/tests_collect.rs`：无会话 401、有会话无库 503、空白 id 400、
  归属门语义（本人/归一化/creator 回退/他人/空归属），以及真库生命周期（列表只回本人行、
  删除他人 403、不存在 404、本人 200、软删除后列表消失、重复删除 404）。
- `base_core_project`：`test_cache_flush_routes` 同时断言 GET 与 POST 信封。
- `correlation_core_express`：sync 的 GET/POST 双方法。
- `correlation_service_processing`：save PUT、delete DELETE、unlink DELETE 别名。

## 验证

- `cargo test -p program_center_core_entity --lib`：20 passed（含真库生命周期）。
- `cargo test -p base_core_project --lib`：16 passed（GET/POST 双方法）。
- `cargo test -p correlation_core_express -p correlation_service_processing --lib`：全部通过
  （新增方法别名测试单独复跑亦通过）。
- `cargo test --workspace --lib --no-fail-fast`：GATE_EXIT=0，71 个 test binary 全部 ok、
  0 failed。首次全量运行曾出现 shared 的 `five_hundred_logs_context_and_source` 并行偶发
  失败（单跑与复跑均通过，本次未改动 shared）。
- 前端 `pnpm --dir oa4rust/frontend/packages/apis typecheck`：通过。
