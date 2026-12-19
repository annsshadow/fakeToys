# R5 版本化收口复核（t480）

日期：2026-12-19
任务：t480（R5 版本化收口：recompute 引擎版本与配置失效是否真的闭环）
范围：`laiyipao/server/`、`docs/work/laiyipao/notes/`。未碰 `.local.keys`，未 git add/commit/push。

## 一、结论先行

**R5 的核心功能缺口已被后续改动解决 —— 旧审计（2026-12-15）判「真缺陷 P1（未做）」已过时。**
但复核中发现一个**真实的测试守卫缺口**：现有台账用例对版本是「同义反复」断言，无法证伪版本回退。
因此本轮**不动业务代码**，只补一条可证伪的纯逻辑守卫测试，让「版本回退必红」真正成立。

## 二、R5 缺口本质（读旧审计 + 当前字节）

旧审计 `docs/work/laiyipao/audits/2026-12-15-001-prd-remaining-recon.md` 判了两项相关 P1：
- **重点发现 B / I-11 / R5 版本化**：`recompute_engine.go` 常量仍 `whole-battle/v2`，关卡进权威后未升 v3。
- **重点发现 A（更根本）**：结算/整局重算仍走 `domain.CachedLevel` 纯生成器，未对齐 `levels` 表权威 —— 运营改表后合法结算会被重算误判为引擎漂移。PRD 明示「如 v3」。

任务线索给的「仍 v2、只有 v1→v2 记录」**已过时**，以当前字节为准：

| 检查项 | 当前字节 | 结论 |
|---|---|---|
| 版本常量 | `recompute_engine.go:54` `RecomputeEngineVersionWholeBattle = "whole-battle/v3"` | v3 已推进 |
| 变更记录 | `:47-49`（v1→v2，t41 反应溅射）、`:50-53`（v2→v3，R660 关卡表权威） | 两段演进齐全 |
| 台账回执 | `recompute_engine.go:160` `EngineVersion: RecomputeEngineVersionWholeBattle` | 版本进 settle_recomputes 台账 |
| 结算/重算关卡来源 | `game.go:273` `s.PlayerLevel(ctx, tok.LevelID)`，`:460` `recomputeEngine(..., gl, ...)` 同一份 gl；开战 `game.go:99` `s.PlayerLevelPlayable` | 表权威同源，A 已修 |
| 表权威实现 | `level_authority.go:57-89` 从 `levels` 表读，`:230-259` 派生字段用生成器确定性值；`:141` 30s TTL、`:144`/`:384-388` `InvalidatePlayerLevels()` | 读表 + 失效齐全 |
| 改表失效调用点 | `adminapi.go:476,549`（后台写）、`stats.go:1706,1941`（重新生成）均调 `InvalidatePlayerLevels()` | 配置变更会失效重算输入 |

**git 证据**：`82a9a8486 R660 laiyipao P1真修复: 开战/结算同源切levels表权威+引擎v3, RED→GREEN` —— 该 commit 同时把
`- const ... = "whole-battle/v2"` → `+ ".../v3"`，并把 `game.go` 的 `domain.CachedLevel(...)` → `s.PlayerLevel(...)`（开战/结算两处）。
旧审计文末「2026-12-16 复核：上面的缺口已全部关闭」表亦已记 A/B 已修（`82a9a8486`）。

结论：R5 的版本号推进、台账回执、表权威同源、配置失效四处**均已闭环**，业务代码无需再改。

## 三、注入反证暴露的真实缺口（本轮唯一改动点）

用注入法验证现有守卫是否可证伪：把 `recompute_engine.go:54` 常量临时改回 `whole-battle/v2`（`Select-String` 确认文件确实被改），再跑
`TestSettleRecomputeMismatchIsRecordedOnce` → **仍绿（INJECT_EXIT=0）**。

根因：该用例 `recompute_engine_test.go:254` 的断言是
```go
if engineVersion != RecomputeEngineVersionWholeBattle { ... }
```
而台账那行 `recompute_engine.go:160` 写入的也是 `RecomputeEngineVersionWholeBattle`。**期望值与实际值同源 → 同义反复**，
常量无论取 v2 还是 v3，测试都通过。它守的是「台账版本 = 常量」，不是「常量 = v3」。

### 修复：新增可证伪守卫（纯逻辑、零库依赖）

新增 `laiyipao/server/internal/service/recompute_engine_version_test.go`：

```go
func TestRecomputeEngineVersionIsV3(t *testing.T) {
	const want = "whole-battle/v3"
	if got := RecomputeEngineVersionWholeBattle; got != want {
		t.Fatalf("RecomputeEngineVersionWholeBattle = %q，期望字面量 %q：...", got, want)
	}
}
```

故意用**字面量**而非常量自身做期望值 —— 这是与旧断言唯一的本质区别，也是「可证伪」的关键。

## 四、RED→GREEN 原文（注入反证）

```
== v3 baseline ==
ok  	github.com/laiyipao/server/internal/service	0.042s
V3_EXIT=0
== v2 injected ==
--- FAIL: TestRecomputeEngineVersionIsV3 (0.00s)
    recompute_engine_version_test.go:22: RecomputeEngineVersionWholeBattle = "whole-battle/v2"，期望字面量 "whole-battle/v3"：R5/R660 后关卡走 levels 表权威，整局重算输入已变，版本不得回退到 v2
FAIL
FAIL	github.com/laiyipao/server/internal/service	0.071s
V2_EXIT=1
== restored ==
internal\service\recompute_engine.go:54:const RecomputeEngineVersionWholeBattle = "whole-battle/v3"
```

旧代码（回退到 v2）必红、当前代码必绿，守卫有效。注入后已还原，工作树常量仍为 v3。

## 五、门禁

| 项 | 命令 | 退出码 |
|---|---|---|
| go vet | `go vet ./internal/service/...` | 0 |
| gofmt | `gofmt -l recompute_engine_version_test.go`（无输出） | 0 |
| 定向测试（带一次性 PG） | `go test ./internal/service/ -run 'TestRecomputeEngineVersionIsV3\|TestSettleRecompute\|TestTableAuthoritySettleHPLeft\|TestLevelAuthority' -count=1` | 0 |
| docs-integrity | `node scripts/check-docs-integrity.mjs` | 0（失效 0、.tmp-* 0、规模指标 5 项） |

带库定向测试使用一次性容器 `postgres:16-alpine`（用完已 `docker rm -f`，端口占位不记真值）。全量 `go test ./...` 本轮未跑：
本任务限定 go vet/gofmt/定向 go test/docs-integrity 四项门禁，且既有全量套件存在已定性的环境性/flaky 用例（见 t475 note 043），
本轮零业务代码改动、仅新增一条纯逻辑守卫，不改变全量结论。

## 六、改动清单

- A `laiyipao/server/internal/service/recompute_engine_version_test.go` —— 可证伪版本守卫（本轮唯一代码改动）。
- A `docs/work/laiyipao/notes/2026-12-19-044-r5-versioning-closure.md` —— 本 note。
- 零改：recompute_engine.go、game.go、level_authority.go、recompute_engine_test.go 等全部业务/既有测试代码。

## 七、脱敏声明

本 note 只含仓库相对路径与行号、commit 短 hash，不含密钥/令牌/口令/真实域名/IP/主机名/SSH 端口/个人信息；
测试 DSN 用回环占位，容器端口不落库。符合 AGENTS.md「Secrets & Environment Data」约束。
