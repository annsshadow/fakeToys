# t940：laiyipao 全仓 float→int 截断与 int4 越界审计（t932/t935 同类根因收尾）

- 日期：2026-12-21
- 范围：`laiyipao/server`（Go 后端），不涉及前端改动
- 前序：t932（`stats.go` AdminUpdateLevel）、t935（`adminapi.go` AdminUpdateShopItem）

## 结论

1. **JSON 数字 → 整型列/整型业务值的截断类已闭合**：t932/t935 修复后，全仓没有剩余候选。
   关键的结构性事实：请求体都解到 typed struct，`encoding/json` 对 int 字段遇到 `1.9`
   会直接报错而**不会截断**；只有「先解到 `any`/`map[string]any` 再手工转整」才可能截断，
   这类位点已全部逐个判定（见下表 A 段）。
2. **int4 越界**：审计中发现 5 条路径 id 仍是 `Atoi/ParseInt` 之后直接查 int4 列
   （后台 3 条 + 玩家侧 2 条），`2^31` 会以
   `unable to encode 2147483648 into binary format for int4` 变成 **500**。
   本轮已全部修为 400，测试先红后绿（见下）。

## 判定表

### A. JSON 数字 → 整型（请求输入）

| 位点 | 判定 | 理由 |
| --- | --- | --- |
| `internal/service/stats.go` `AdminUpdateLevel`（base_hp/difficulty/energy_cost/star_targets/terrain_config） | 候选（t932 已修） | `adminIntField` 严格解析：拒绝小数/NaN/Inf/int64 越界，字段级 int4 上界。 |
| `internal/service/adminapi.go` `AdminUpdateShopItem`（limit_per_day/sort_order/toIntMap price、payload） | 候选（t935 已修） | 同上；`toIntMap` 的值也经过 `adminIntField` + int4 边界。 |
| `internal/service/stats.go` `AdminUpdateSkill` | 非候选 | 白名单只剩 `name`/`descr`（字符串），所有数值字段直接拒绝。 |
| `internal/service/mail.go:50-53` `reward_json` | 非候选 | 已严格：`n > 0 && n == float64(int64(n))`，非整数直接 400。 |
| `internal/service/recommendation_impact.go:129-137` `impactInt` | 非候选 | 只读分析展示（build 快照 → 指标），不写库、不参与结算；截断最多让图表数字偏小，不影响权威数据。若要严格可另开单。 |
| `internal/service/game.go:1060` `m["level"].(int)` | 非候选 | 内部 map 断言，不是 JSON 解码入口。 |
| `internal/config/config.go:102-109` 配置 JSON 数字 → 字符串 | 非候选 | 已有 `val == math.Trunc(val) && |val| < 1e15` 守卫；非整数值走 `FormatFloat` 保留小数。且配置文件不是请求输入。 |
| 其余所有 `c.Bind().Body(&req)`（typed struct） | 非候选 | `encoding/json` 对 int 字段的 `1.9` 报错而非截断（结构性保证）。 |

### B. float → int（非 JSON 请求路径）

| 位点 | 判定 | 理由 |
| --- | --- | --- |
| `internal/httpapi/middleware.go:1026` 限流窗口 `int(float64(limitPerMinute)*rateLimitScale)` | 非候选 | 内部配置运算，不是请求输入。 |
| `internal/domain/levelgen.go:461/477/563` 关卡生成进度数学 | 非候选 | 确定性生成器内部，取整是算法的一部分。 |
| `internal/domain/engine_tuning.go:93/107`、`heat.go:247/272` | 非候选 | 仿真的 Round/Ceil，数值模型本来就有意取整。 |
| `internal/domain/terrain.go` `ToFixed` | 非候选 | 几何定点化辅助，不落整型列。 |
| `internal/domain/engine_enemy.go:225` 命中半径 `28 + flyHeight*0.1` → ToFixed | 非候选 | 几何，非输入解析。 |
| `cmd/*`（playertest/loadtest/smoke_restore…） | 非候选 | 运维/压测工具读响应，不是产品请求路径。 |

### C. 路径/查询参数（Atoi/ParseInt）→ int4 列

| 位点 | 判定 | 理由 |
| --- | --- | --- |
| `parseAdminPathID`（`handlers_admin.go:34`）用于公告更新/删除、兑换码启停/更新 | 非候选（已防护） | 400 且带资源名，`admin_path_id_bounds_e2e_test.go` 覆盖。 |
| `adminLevelWaves`（GET `/levels/:id/waves`） | **候选 → 已修** | 原先 `Atoi` 后直接查 `levels.id`（int4），2^31 → 500。改用 `parseAdminPathID(..., "关卡")`。 |
| `adminUpdateSkill`（PUT `/skills/:id`） | **候选 → 已修** | 同上，int4 编码失败 → 500。改用 `parseAdminPathID(..., "技能")`。 |
| `adminUpdateShop`（PUT `/shop/:id`） | **候选 → 已修** | 原先 `ParseInt(...,10,64)` 无上界。改用 `parseAdminPathID(..., "商品")`。 |
| `adminUpdateLevel` / `adminUpdateLevelWaves` / `adminRebuildLevelWaves` | 非候选 | 已有 1..100 / >=1 边界（关卡总数 100）。 |
| `queryInt`（middleware.go:500） | 非候选 | `Atoi` 不会把 `1.9` 变成 1（直接报错）；limit/offset 另有上限。 |
| `handlers_r20.go:24` window_days | 非候选 | 只接受 30。 |
| `handlers_recommendation_impact.go:42/46` id/replace | 非候选 | 用于配置内技能 id，不写库。 |
| `routes.go:706` upgradeSkill（id>0） | **候选 → 已修** | 只判下界；`user_skills.skill_id` 是 int4，2^31 → 500。补 `id > math.MaxInt32` 判据。 |
| `routes.go:1399` claimTask | **候选 → 已修** | `Atoi` 无上界，`tasks.id` 是 int4；超大 id → 500。补 `id > math.MaxInt32` 判据。 |

### D. json.Number

| 位点 | 判定 | 理由 |
| --- | --- | --- |
| `internal/service/stats.go` `toInt64` 的 `json.Number` 分支 | 非候选 | 用 `Int64()`（`"1.9"` 解析失败 → false）；`AdminUpdateLevel` 的字符串值也经它严格解析。 |
| 生产代码 `UseNumber` 解码器 | 非候选 | 全仓生产代码没有 `UseNumber`（只在测试注释里出现）。 |

### E. 已有的 int4 写入防护（复核未回归）

| 位点 | 判定 | 理由 |
| --- | --- | --- |
| `internal/service/service.go:1073-1103` `grantWallet` | 非候选 | 条件 UPDATE + int4 上限校验，`admin_grant_int4_bounds_test.go` 覆盖。 |
| `internal/domain/battle.go:108` `duration_ms` | 非候选 | int4 上界已有 `duration_bound_test.go` 守护。 |

## 本轮改动

- `laiyipao/server/internal/httpapi/handlers_admin.go`：`adminLevelWaves`、`adminUpdateSkill`、
  `adminUpdateShop` 三个 handler 的路径 id 改用 `parseAdminPathID`（400 + 资源名）。
- `laiyipao/server/internal/httpapi/admin_path_id_bounds_e2e_test.go`：新增 3 个子测试
  （关卡波次读取 / 技能更新 / 商品更新），越界 id `2147483648` 必须是 400。
- `laiyipao/server/internal/httpapi/routes.go`：`upgradeSkill`（`/me/skills/:id/upgrade`）与
  `claimTask`（`/tasks/:id/claim`）补 `id > math.MaxInt32` 上界（400）。
- `laiyipao/server/internal/httpapi/player_path_id_bounds_e2e_test.go`：新增玩家侧 2 个子测试。

## 先红后绿与注入反证

- 修前跑 `TestE2EAdminPathIDsBeyondInt32AreRejected`：3 个新子测试红，实际 500：
  `admin waves: failed to encode args[0]: unable to encode 2147483648 into binary format for int4 (OID 23)`；
  `update skill: read before snapshot: ...`；`update shop item: read before snapshot: ...`。
- 修后：8 个子测试全 PASS。
- 注入反证：只把 `adminLevelWaves` 还原成 `Atoi`，该子测试精确红（同样的 int4 编码错误）；
  还原修复后 `handlers_admin.go` SHA256 与注入前一致：
  `2B80AFA79E9F482732E14E8F33A85D49591B92372C2749EB75359211762E0CB8`。
- 玩家侧修前 `TestE2EPlayerPathIDsBeyondInt32AreRejected`：2 个子测试红，实际 500：
  `lock skill 2147483648: failed to encode args[1]: ... for int4`；
  `failed to encode args[0]: ... for int4`。修后 PASS。

## 门禁

| 命令 | 结果 |
| --- | --- |
| `gofmt -l internal/ cmd/` | 无输出 |
| `go vet ./...` | 0 |
| `go test ./... -p 1 -timeout 30m`（TEST_DATABASE_URL 指向本地测试库） | exit 0（在 routes.go 改动前跑；改动后重跑 `./internal/httpapi` 全量，见回执） |
| `node scripts/check-docs-integrity.mjs`（仓库根） | EXIT=0（58 份 solutions，失效 0，tracked 7690，.tmp-* 0） |
| admin vitest / type-check | 不涉及（未改前端）；t935 已跑过 |
| miniapp 测试 | 不涉及 |

## 残余风险 / 后续

- `impactInt` 对非整数 JSON 数字仍会截断，但只影响分析展示（只读、不写库）。
