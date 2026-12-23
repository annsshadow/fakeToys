# t224：结算测试缺口 R1–R7 补齐

- 元数据补录（t267）：任务 t224 ｜ attempt 未记录（原台账未记录） ｜ 执行主体 未记录（原台账未署名） ｜ 日期 2026-12-23（文件名） ｜ 父提交 未记录（多提交，见 §6） ｜ 判定 未记录（原台账未给 PASS/FAIL）

> 依据：t221 只读审计《laiyipao 结算校验不变量覆盖审计》的 ③ 最小 RED 草案。
> 本任务只改测试与夹具（必要处），**不改生产语义**；提交限 `laiyipao/`。

## 1. 背景

t221 审计结论：`ValidateSettle` 的字段级校验完整，主要缺口是
**整局重算路径在 shadow/off 两档与「哈希相符但战绩不符」端到端无测试**，
另有 2 个只断言 `err != nil` 的弱断言、1 个远离真实上限的边界用例。

## 2. 改动（文件级）

| 草案 | 文件 | 改动 |
| --- | --- | --- |
| R1 | `server/internal/service/recompute_mode_matrix_test.go`（新） | `TestSettleStatsMismatchModes`：真哈希 + 改 kills，enforce 拒发 / shadow、off 放行，三档都断言台账 rejected 与 `mismatched_fields` 含 kills |
| R2 | 同上 | `TestSettleEmptyHashModes`：空哈希在 shadow/off 放行、计 skipped、**不写台账**（enforce 的 fail-closed 已由 recompute_engine_test.go 覆盖） |
| R3 | 同上 | `TestSettleHashMismatchModes`：翻哈希，enforce 拒发；shadow/off 放行且台账 mode 就是当前档位、rejected 如实 |
| R4 | `server/internal/domain/battle_validate_test.go` | `TestSettleRejectsNegativeReactions`：`wantErr` 从 `nil`（任意错误）收紧为 `ErrTooManyReactions` |
| R5 | `server/internal/domain/battle_test.go` | `TestSettleRejectsNegativeNumbers`：逐字段断具体哨兵（ErrTooManyKills / ErrWaveExceeded / ErrTooShort / ErrInvalidHitRate ×2 / ErrTooManyReactions） |
| R6 | `server/internal/domain/battle_test.go` | `TestSettleReplayHashBoundary`：64 字面量接受、65 拒绝为 `ErrInvalidField` |
| R5' | `server/internal/service/recompute_mode_matrix_test.go`（新） | `TestSettleBreakerDemotionDoesNotReject`：先对照拒发一次，再注入确定会熔断的闸门，同一局必须放行且台账 mode=shadow、rejected=false |
| 夹具 | `server/internal/service/recompute_mode_fixture_test.go` | `fillHonestStats` 的时长/发射数改为与 reactions 自洽（30s、shots=reactions/8+1）。原值 1000ms/1 发使反应上界恒为 8，反应超过 8 次的回放会在 ValidateSettle 先被拒 —— 随种子随机红 |
| 既有红 | `server/internal/service/recompute_config_drift_test.go` | 带真哈希结算但没填统计，t126 起必然红（本仓库长期无 PG，一直没被发现）。改为用同一局重算的 Stats 填充 |

R7（观察，非缺陷）：整局比对不看 `Waves`，duration/score 只查上限。保持现状，
若日后 `wave_reached` 有展示价值再单独评审。

## 3. 用例数与 SKIP 判据

- 新增/收紧用例：domain 8 条（R4 1、R5 6 子测、R6 1），service 9 条（R1 3、R2 2、R3 3、R5' 1）。
- SKIP 判据：
  - `openTestService`：`TEST_DATABASE_URL`/packageDSN 未设置或 PostgreSQL 连不上 → 整条 SKIP（无库即 **UNVERIFIED**，不得写成通过）。
  - `TestSettleStatsMismatchModes`：kills±1 都会先触发守恒/上界校验时 SKIP 并说明（本环境实际走了 kills-- 分支）。
  - 既有 `TestSettleStatsCompareReactions`：重算 reactions=0 时 SKIP（未改动）。
- 本次带库验证：PostgreSQL 16（本地容器），全部用例真实执行，无 SKIP。

## 4. RED 证据（变异实验，跑完即回滚）

| 变异 | 位置 | 被抓到的用例 |
| --- | --- | --- |
| 统计比对调用被跳过（`&& false`） | `recompute_engine.go:148` | `TestSettleStatsMismatchModes` 三档全红 |
| 无视档位强制拒发（`if true`） | `recompute_engine.go:210` | `TestSettleHashMismatchModes/shadow`、`/off`、`TestSettleBreakerDemotionDoesNotReject` |
| 波次哨兵改成 ErrInvalidField | `battle.go:498` | `TestSettleRejectsNegativeNumbers/负波次` |
| 负数反应哨兵改成 ErrInvalidField | `battle.go:595` | `TestSettleRejectsNegativeReactions`、`/负反应` |
| 哈希上限 64→63 | `battle_collections.go:50` | `TestSettleReplayHashBoundary` |

第一版 R6 用常量写边界，改常量时不红；已改为字面量并复验（上表最后一行）。

## 5. 验证

- `gofmt -l internal/domain internal/service`：干净。
- `go vet ./internal/domain/ ./internal/service/`：干净。
- `go test ./internal/domain/ -run 'TestSettleRejectsNegativeReactions|TestSettleRejectsNegativeNumbers|TestSettleReplayHashBoundary' -count=1`：ok 1.437s。
- 定向服务侧回归（带库）：
  `go test ./internal/service/ -run 'Recompute|Settle|Abandon|Revive|Challenge' -count=1 -timeout 600s`：ok 81.157s。
- 新增服务用例单跑（带库）：ok 4.136s。
- 诚实记录：整包 `go test ./internal/service/` 在本机 10 分钟默认超时内没跑完
  （卡在 `TestEconomyMidwayFailures` 的 goroutine dump；该用例单独跑 35.046s 通过）。
  这是本机慢，不是代码失败；未声称整包通过。

## 5.5 结果（t267 补录）

原台账无独立结果节，按 §5 验证归纳（未新增读数）：领域三条用例 ok 1.437s；服务族定向 ok 81.157s；新增服务用例单跑 ok 4.136s；`TestEconomyMidwayFailures` 整包超时但单跑 35.046s 通过（本机慢，未声称整包通过，:59-60）。

## 6. 提交与遗留

- 13cc71570 `test(laiyipao): 域层结算负数字段/哈希边界断言收紧 (t224 R4-R6)`
- feb10f95e `test(laiyipao): 重算三档端到端矩阵与熔断接线用例 (t224 R1-R3/R5)`
- ced754613 `docs(laiyipao): t224 台账 (用例数/SKIP 判据/RED 变异证据)`

遗留：

- 本机整包 `./internal/service/` 超 10 分钟默认超时（见 §5），提交前用定向子集回归；
  CI 上应跑整包确认。
- R7 保持观察，不纳入比对。
- 熔断用例的“不符率”是注入的确定性来源（端到端制造 200 条不符既慢又会污染共享库的
  熔断统计）；`Decide` 的熔断判定本身由 `recompute_gate_test.go` 覆盖，本条只钉
  「降级之后结算不再拒发」的接线。
