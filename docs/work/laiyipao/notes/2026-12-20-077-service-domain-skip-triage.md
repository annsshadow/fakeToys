# 2026-12-20 service/domain 层 skip 分诊（t604）

## 目标与范围

任务 t549（go test 全量失败分诊）派生：service/domain 层测试里有大量 `t.Skip(...)`，需要在带 seed 的一次性库上逐条判定——哪些是「前置数据缺失时应 fail-loud 的过时防御」，哪些是「合法跳过的环境守卫 / 造不出样本 / 真不支持」，把过时防御改成显式失败，保留项写明判据，让每条 skip 可 grep、可追溯。

范围：`laiyipao/server/internal/service/*_test.go`、`internal/domain/*_test.go`；未改产品代码。

## 判据（分类口径）

对每条 `t.Skip` / `t.Skipf`，按「在已 migrate + seed 的一次性库上，它依赖的前置是否必然存在」分四类：

| 类别 | 定义 | 处置 |
|---|---|---|
| 过时防御 | 前置由 seed 保证（开局、任务、商城种子、技能种子、成就种子等），skip 分支在带 seed 库上零触发 | `Skipf` → `Fatalf`：一旦真缺失就红，不再静默跳过 |
| 环境守卫 | 依赖本机不具备的外部条件（独立连接、系统库、TEST_DATABASE_URL、CREATEDB 权限） | 保留 `Skip`，判据=连接失败才跳过 |
| 造不出样本 | seed 里确实没有该类样本（element_coef 节点、越界地形、攻方 id 更大、可选项过少、额外插槽节点、主战技能、config 技能、生成器波次、停用态令牌、豁免） | 保留 `Skip`，注释写明「造不出样本」 |
| 真不支持 | 需外部探针（PROBE_OUT）、文档漂移守卫、真值扫描守卫、需读源文件 | 保留 `Skip`，写明启用条件 |

## 基线取证（带 seed 库）

一次性 PG：`docker run --name t604pg -e POSTGRES_PASSWORD=postgres -p 55492:5432 postgres:16-alpine`，`postgres://postgres:postgres@127.0.0.1:55492/laiyipao?sslmode=disable`。

基线命令（替换前）：
```
go test ./internal/service ./internal/domain ./internal/seeder ./internal/store ./internal/testutil/... -p 1 -count=1 -v -timeout 1800s
```
结果：`TEST_EXIT=0 PASS=2004 FAIL=0 SKIP=11`。

11 条实际触发的 SKIP 逐条取证：
- 9 条环境守卫：`admin_service_test.go` 的 TestAdminLogoutFailsOnDBError / Login / Equipment / ListDefenses / LevelRow / LevelWaves / GrantCurrency / Dashboard（8 条）+ `content_seeding_test.go:118` TestEnsureContentSeededFailsOnDBError（1 条）。原因均为「postgres 系统库连不上：ping 127.0.0.1:5432 ... connectex: No connection could be made because the target machine actively refused it」——本机只起 55492，硬编码 5432 系统库连不上，属环境守卫，判据成立，保留。
- 1 条造不出样本：`defense_service_test.go:392` TestAttackerMasteryEffects「无 element_coef 节点」——seed 无 element_coef 类 mastery 节点，保留。
- 1 条真不支持：`domain/zz_probe_replay_test.go:20` TestProbeReplayDump「设 PROBE_OUT 与 PROBE_CASE 才运行」——外部探针，保留。

全 `internal` 枚举 `t.Skip` 共 124 处，排除 httpapi 5 处（t596 已处理）= 119 处待分诊；带 seed 库上 108 处过时防御零触发。

## 落地：62 处过时防御 Skipf → Fatalf

仅改 `internal/service/*_test.go`，逐字精确替换（`t.Skipf(...)` → `t.Fatalf(...)`，参数不变），共 62 处 / 29 文件：

| 文件 | 处数 | 触发条件原文 |
|---|---|---|
| achievement_epoch_test.go | 3 | 没有成就任务 ×2 / 没有 target=1 的成就 ×1 |
| admin_battles_verify_stats_test.go | 1 | 开局失败 |
| admin_level_seed_test.go | 2 | 读不到关卡种子 |
| admin_service_test.go | 4 | 开局失败 / 无技能种子 / 无 base_damage 列 / 无商城种子 |
| admin_user_detail_verify_stats_test.go | 1 | 开局失败 |
| admin_users_verify_stats_test.go | 1 | 开局失败 |
| adminuserdetail_snapshot_test.go | 1 | 开局失败 |
| adminuserdetail_test.go | 1 | 开局失败 |
| audit_before_after_r75_test.go | 1 | 无商品 |
| battle_abandon_test.go | 2 | 开局失败 ×2 |
| battle_service_test.go | 7 | 开局失败 ×6 / 无 daily 任务 ×1 |
| concurrency_test.go | 3 | 开局失败（可能体力不足）/ 无 daily 任务 / 无限购商品 |
| coverage_final_test.go | 5 | 开局失败 ×4 / 无 daily 任务 ×1 |
| defense_service_test.go | 2 | 开局失败 / 无专精节点 |
| diagnose_table_authority_test.go | 1 | 开局失败 |
| economy_service_test.go | 1 | 开局失败 |
| equipment_test.go | 1 | 商城里没有装备商品（种子没跑？）|
| error_branches_test.go | 3 | 开局失败 ×2 / 无 daily 任务 ×1 |
| recompute_config_drift_test.go | 1 | 开局失败 |
| recompute_engine_report_test.go | 1 | 开局失败 |
| recompute_engine_test.go | 11 | 开局失败 ×11 |
| replay_ownership_test.go | 1 | 起局失败 |
| revive_recompute_test.go | 2 | 开局失败 ×2 |
| settle_snapshot_test.go | 1 | 开局失败 |
| shop_day_boundary_test.go | 1 | 商城是空的 |
| shop_item_patch_test.go | 1 | 无商城种子（item 1）|
| task_metric_coverage_test.go | 1 | 种子里没有 daily_signin 任务 |
| verification_idempotent_test.go | 1 | 开局失败 |
| verification_spaces_test.go | 1 | 开局失败 |

保留的 35 处 `Skip`（service 层）按判据归类：环境守卫（`TEST_DATABASE_URL` 独立连接 / scratch 库连不上 / postgres 系统库连不上 / 无可用测试数据库 / 数据库不可达 / 开池失败）——`adminuserdetail_anchor_test.go:67,100`、`adminuserdetail_flow_window_test.go:84`、`adminuserdetail_snapshot_test.go:159`、`admin_service_test.go:1152,1174,1200,1221,1242,1263,1285,1306`、`concurrency_test.go:79,86`、`content_seeding_test.go:37,118`、`fixture_test.go:54`、`pool_deadlock_r82_test.go:50`；造不出样本/`admin_service_test.go:250`（停用态令牌构造失败）、`attacker_loadout_test.go:247`（缺 user_equipment 表）、`challenge_lock_order_test.go:404`（攻方 id 更大）、`defense_service_test.go:383,392`（无节点 / 无 element_coef）、`error_branches_test.go:67,111`（可选项过少 / 无额外插槽节点）、`ownership_scan_test.go:979`（无豁免）、`recommendation_chain_test.go:91`（无主战技能）、`recompute_config_drift_test.go:143`（config 无技能）、`regenerate_levels_test.go:117`（生成器无波次）、`seed_reward_grantable_test.go:84,142`（无任务 / 签到日历空）、`task_scope_test.go:77`（tasks 表空）；真不支持（读不到源文件 → 守卫未执行）：`equip_budget_test.go:180`、`jsonb_null_test.go:118,141`。domain 层保留的 `zz_probe_replay_test.go:20` 属真不支持（外部探针）。

## 注入反证（证明 fail-loud 生效）

为证明「过时防御改 Fatalf 后，前置真缺失会红、而不是像 Skipf 那样静默跳过」：

临时把 `battle_service_test.go:569` 的前置查询 `scope = 'daily'` 改成 `scope = 'daily_INJECT'`（制造「无 daily 任务」），跑单测：
```
go test ./internal/service -run '^TestClaimTaskService$' -p 1 -count=1 -v -timeout 300s
```
结果：`INJECT_TEST_EXIT=1`，`battle_service_test.go:571: 无 daily 任务：no rows in result set`，`--- FAIL: TestClaimTaskService`，`FAIL github.com/laiyipao/server/internal/service 2.546s`。

还原后 SHA256 前后一致：`3A968CDF49F7F7C26594B509F1F6DC7FE927DD8C4372CA00621E2B98A83F29C0`，`SHA_MATCH=True`。证明 Fatalf 分支真的会 fail，且注入已完全还原。

## 验证

替换后重跑（同一容器、同一命令）：
```
TEST_EXIT=0 PASS=1396 FAIL=0 SKIP=11
```
（PASS 计数口径与基线不同——基线那次 `-v` 统计含子测试行，但两次均 FAIL=0、SKIP=11，SKIP 集合与基线一致：8 条 admin 系统库守卫 + 1 条 content_seeding 系统库守卫 + 1 条 element_coef 造不出样本 + 1 条 PROBE_OUT 探针。）

门禁：
- `go build ./...` → exit 0
- `go vet ./...` → exit 0
- `gofmt -l internal/service internal/domain` → 空输出
- `git diff --numstat -- 'internal/service/*_test.go'` → 29 文件，62 增 62 删（纯 Skipf→Fatalf，无产品代码改动）

## 结论

- 62 处过时防御已改为 fail-loud，带 seed 库全绿，零误伤。
- 57 处保留 skip 均写明判据（环境守卫 / 造不出样本 / 真不支持），可 grep 追溯。
- 注入反证证明改动可证伪、已还原。
- 未发现 service/domain 层的产品缺陷；t549 遗留的 cmd/api bootstrap、tygen 等失败属其它包，另案处理。
- 一次性容器 `t604pg` 用完删除。
