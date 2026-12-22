# 2026-12-20 laiyipao e2e-live 防御性 skip 转真跑（t596）

## 结论

延续 t590 的「不留不明原因的跳过」清扫。带 seed 库上 `go test ./internal/httpapi -p 1 -count=1 -v` 全包 **零 SKIP**（532s，日志见本机临时目录），证明 e2e-live 里剩余的「前置数据防御 skip」全部是 seed 已提供前置、永远不该触发的过时防御。按合同「缺种子数据 → 修测试，不掩盖」，把 6 处前置数据类 `t.Skipf` 改为 `t.Fatalf`（fail-loud）：seed 已保证前置，缺失即 seed 未跑/表结构变更，应明确失败而非静默跳过。5 处「库连不上」的环境守卫保留（见下表依赖说明）。

## 判据：哪些改、哪些留

- **改 Fatalf**：前置由 `cmd/seed` 固定提供（签到日历/兑换码/关卡/专精节点/重铸券），seed 正常时该分支不可达；一旦触发说明测试环境残缺，静默跳过会让契约断言凭空消失。fail-loud 与全项目惯例一致。
- **保留 Skip**：依赖「本机没有可用 PG 库」或 scratchdb 环境约定，属于环境守卫而非前置数据。CI 的 gated e2e job 提供 postgres service，这些守卫在有库环境不触发；无库本机跳过是设计意图，见下方依赖说明。

## 改动清单（6 处，全部 fail-loud）

| 文件 | 测试 | 原来 | 改为 |
|---|---|---|---|
| `internal/httpapi/admin_economy_shape_test.go:28` | TestAdminEconomyFieldContract | `Skipf("签到 %d（无可用签到日历…）")` | `Fatalf("签到应 200（seed 已提供签到日历）…")` |
| `internal/httpapi/handlers_admin_e2e_test.go:212` | TestE2EAdminRedeemCodesLimitZeroFallsBack | `Skip("库里没有兑换码…")` | `Fatalf("seed 应提供兑换码（total>0）…")` |
| `internal/httpapi/handlers_admin_e2e_test.go:565` | TestE2EAdminBattlesAndAudit | `Skipf("开局失败（体力/种子数据异常）…")` | `Fatalf("开局应 200（seed 已提供关卡、新号体力充足）…")` |
| `internal/httpapi/handlers_admin_e2e_test.go:570` | TestE2EAdminBattlesAndAudit | `Skipf("结算失败…")` | `Fatalf("结算应 200…")` |
| `internal/httpapi/routes_e2e_test.go:1226` | TestE2EMastery | `Skipf("找不到可用的专精节点…")` | `Fatalf("seed 应提供第 1 层专精节点，查不到…")` |
| `internal/httpapi/mastery_reset_shape_test.go:38` | TestE2EMasteryResetResponseMatchesGet | `Skipf("发放重铸券失败（表结构可能变了）…")` | `Fatalf("发放重铸券失败（seed/表结构异常）…")` |

seed 对应前置：`cmd/seed` 固定播 7 天签到日历、3 张兑换码（LAIYIPAO/ELEMENT5/REACTION）、100 关卡（新号 30 体力够开局）、96 专精节点（layer=1 必有）、重铸券由用例自身幂等 `INSERT ... WHERE NOT EXISTS` 发放。5 个测试改造后全部真跑 PASS。

## 保留的环境守卫（5 处，附依赖与替代验证）

| 位置 | 依赖 | 替代验证 |
|---|---|---|
| `handlers_error_test.go:47` newBrokenService | 需 TEST_DATABASE_URL 开真库再关池制造故障态 | CI gated e2e job 提供 postgres service 时真跑 |
| `routes_e2e_r17_replay_reaction_timeline_test.go:29/33` skipIfNoAdminDB | scratchdb 环境约定 | 同上 |
| `routes_e2e_test.go:102/114` newE2E 入口 DSN 守卫 | 需已 migrate+seed 的库（DSN ping 失败即跳过） | 本任务即用一次性 PG 起库满足，真跑全包 |

这些是「无库不报错」的守卫，不是前置数据缺失；有库环境（含 CI）不触发，故不改。

## 注入反证（证明改造后的测试可证伪）

目标：`internal/service/adminapi.go:1765` `limit = clampLimit(limit, 50, 500)` 是 `TestE2EAdminRedeemCodesLimitZeroFallsBack` 守护的行为。

- 原始 SHA256：`8EFD2AE6C3849B2BB8F98159D61868254390126EE0B773D8E7B09D32D5797ABB`
- 注入：临时把该行改为 `limit = limit // INJECT t596: remove clamp`（去掉夹取），注入后 SHA `D5C6EC78...`。
- 反证结果：`--- FAIL: TestE2EAdminRedeemCodesLimitZeroFallsBack`，报 `handlers_admin_e2e_test.go:216: limit=0 应回落缺省 50，实际 0 行（total=8）—— 夹取发生在 listArgs 构建之后`，`INJECT_TEST_EXIT=1`。精确命中，证明测试能失败。
- 还原：SHA 回到 `8EFD2AE6...`（SHA_MATCH=True），`git diff -- internal/service/adminapi.go` 无输出，还原后复测 PASS（RETEST_EXIT=0）。

## 门禁

| 命令 | 结果 |
|---|---|
| `gofmt -l`（4 个改动文件） | 空输出，EXIT=0 |
| `go build ./...` | EXIT=0 |
| `go vet ./...` | EXIT=0 |
| 定向 5 测试（带 seed 库，-p 1 -count=1 -v） | 全部 `--- PASS`，TEST_EXIT=0 |
| 注入反证（改坏 clampLimit） | FAIL 精确命中，EXIT=1；还原 SHA 一致 |
| `node scripts/check-docs-integrity.mjs` | 失效 0，EXIT=0 |

## 环境与清理

一次性库 `docker run --name t596pg postgres:16-alpine`（端口 55491），`CREATE DATABASE laiyipao` 后 `go run ./cmd/migrate` + `go run ./cmd/seed` 完成迁移与播种。连接串用 `postgres://postgres:postgres@127.0.0.1:55491/laiyipao?sslmode=disable`（注意用 127.0.0.1 而非 localhost 避免 IPv6 解析失败，用户为 postgres 而非 user）。用完 `docker rm -f t596pg` 清理。未 git add/commit/push，未触碰 `.local_keys`。

## 后续单

- 本轮只处理 e2e-live（httpapi 目录）的前置数据 skip。service/domain 层仍有大量「库连不上就跳过」与「造不出越界样本」的 skip（如 `settle_coverage_test.go`、`challenge_lock_order_test.go`），它们有独立的判据前提，不属于「seed 已提供前置」这一类，留待后续按各自口径分诊，不在本任务范围内。
