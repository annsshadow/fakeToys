# 093 · R5 引擎版本化复核（t778，重复派单，第 6 次确认闭环）

- 日期：2026-12-20
- 任务：t778（attempt 2，attempt 1 stale 重派）
- 范围：`laiyipao/server/`（只读取证 + 注入反证，无产品/测试代码改动）、本 note
- 来源：PRD 侦察 `docs/work/laiyipao/audits/2026-12-15-001-prd-remaining-recon.md` R5「版本化」判「真缺陷 P1（未做）」。

## 1. 结论先行

**R5 已闭环，无需改代码；本单是重复派单。** 任务背景（「`recompute_engine.go:50` 仍 `whole-battle/v2`」）是 2026-12-15 的过时快照：常量早在 `82a9a8486`（R660，12-15）升到 `whole-battle/v3`，此后被多次复核收口。本轮按 captain 确认（重复派单）只做最小复核——重跑注入反证（改回 v2 → 精确红、还原 SHA 一致）+ 门禁，不改任何产品/测试代码，不升 v4。

## 2. 重复派单来源

同一个过时审计条目（R5「仍 v2」）已被反复派单，历次收口：

| note | 任务 | 结论 |
|---|---|---|
| `2026-12-19-032-prd-remaining-r5-r10-r11-recon.md` | t434 | R5 已收口（v3） |
| `2026-12-19-044-r5-versioning-closure.md` | t480 | 核心缺口已被后续改动解决，旧审计过时 |
| `2026-12-20-060-recompute-engine-v3-recon.md` | t542 | 已闭环，无需改动 |
| `2026-12-20-068-recompute-version-audit-refresh.md` | t571 | 已修复/审计过时，逐条判定 v3 后无应升版本变化，不升 v4 |
| `2026-12-20-089-recompute-engine-version-recon-t667.md` | t667 | 已闭环，注入反证（v2 方向）可证伪 |
| **本 note 093** | **t778** | **第 6 次确认闭环，重复派单来源 = 12-15 过时快照未从派单模板移除** |

根因：审计原文 R5 主表条目（`:32`）与 I-11（`:54`）仍写「真缺陷 P1（未做）」作为 12-15 历史快照，虽文末（`:110`、`:116-137`）已追加「已修」段，但派单模板仍直接引用主表结论，导致同一诉求反复进入任务队列。**建议**：更新派单模板/审计主表，把 R5 标为「已闭环（v3）」，避免第 7 次重复派单。

## 3. 取证：常量与消费方（本轮独立核对）

| 项 | 位置 | 事实 |
|---|---|---|
| 版本常量 | `internal/service/recompute_engine.go:54` | `const RecomputeEngineVersionWholeBattle = "whole-battle/v3"`（**非** v2）；`:47-49` 记 v1→v2（t41 反应溅射改纯函数直落 25%），`:50-53` 记 v2→v3（R660 关卡来源改 levels 表权威，运营改表后 replay_hash 与 v2 不同，旧 v2 台账保留、不对旧 hash 放宽 enforce/I-6、新对局记 v3） |
| 台账落盘 | `recompute_engine.go:160` | `RecordRecompute` 把常量写入 `EngineVersion`，区分「哪个引擎判的不符」 |
| 独立守卫 | `recompute_engine_version_test.go:19` `TestRecomputeEngineVersionIsV3` | 用**字面量** `const want = "whole-battle/v3"` 做期望（非同义反复）——改回 v2 或凑数升 v4 都会红 |
| 同源断言 | `recompute_engine_test.go:254` / `recompute_audit_test.go:206` | 台账用例断言 `engineVersion != RecomputeEngineVersionWholeBattle`（同源，属同义反复，靠上面的独立守卫兜底） |

**「版本不匹配走错分支」检查**：全仓 `RecomputeEngineVersionWholeBattle` 仅 4 处引用（常量声明 / 台账写入 / 2 处测试断言），**无任何按版本分派重算逻辑的分支**——`engine_version` 是台账标记 + 熔断过滤维度（`recompute_gate.go:620-632` `engine_version<>'skills-only/v1'`），整局重算每次实时跑、无缓存。故不存在「存储的旧 v2 回放因版本不匹配走错算法分支」风险；旧 v2 台账仅用于历史对账，不做重放。

## 4. 注入反证（本轮独立执行）

临时把 `recompute_engine.go:54` 常量 `= "whole-battle/v3"` 改回 `= "whole-battle/v2"`（先校验 needle 唯一命中 1 次），跑定向守卫：

```
--- FAIL: TestRecomputeEngineVersionIsV3 (0.00s)
    recompute_engine_version_test.go:22: RecomputeEngineVersionWholeBattle = "whole-battle/v2"，
    期望字面量 "whole-battle/v3"：R5/R660 后关卡走 levels 表权威，整局重算输入已变，版本不得回退到 v2
FAIL    github.com/laiyipao/server/internal/service
INJECT_TEST_EXIT=1
```

`finally` 还原后 `recompute_engine.go` SHA256 注入前后完全一致：

```
SHA_BEFORE=AE4760A61564078C9544A9FC188CB9DF3EA1F04986A55DA590B41F8ACCE505F7
SHA_AFTER =AE4760A61564078C9544A9FC188CB9DF3EA1F04986A55DA590B41F8ACCE505F7
SHA_MATCH=True
```

→ 守卫确实能抓版本回退，还原字节级一致。（注：注入时 `openTestService` 因本机 5432 无 PG 打印 fixture 退回提示，但守卫是纯常量测试，与库无关，红因精确命中版本断言，非环境问题。）

## 5. 门禁

| 检查 | 结果 |
|---|---|
| `go build ./...` | exit 0 |
| `go vet ./...` | exit 0 |
| `gofmt -l internal/service` | 无输出（clean） |
| 还原后定向守卫 `go test ./internal/service/ -run '^TestRecomputeEngineVersionIsV3$' -count=1` | `ok 0.063s`，exit 0 |
| `node scripts/check-docs-integrity.mjs` | 58 份 solutions、失效 0、临时产物 0，exit 0 |

（本单无产品代码改动，build/vet/gofmt 仅确认工作区无格式漂移、可编译；未起 PG 容器——守卫是纯常量测试、无需带库全量。）

## 6. 清理与纪律

- 注入的常量改动已 `finally` 还原，SHA 一致（`AE4760A6...`）。
- 未 git add/commit/push，未碰 `.local_keys`，未起多余容器，未动其它子项目。
- 工作树 `laiyipao/server/` 零改动；仅本 note 未跟踪。

## 7. 遗留 / 后续单

- R5 已闭环：常量停在 v3、守卫可证伪、changelog（`:47-53`）与常量同源。
- **重复派单治理**：审计主表 R5/I-11 条目与派单模板需同步标「已闭环（v3）」，防止第 7 次重复派单。
- 若将来关卡/结算口径再次演进（改变双端合法 replay_hash 口径），须同步升版本常量、改 changelog 注释、改守卫字面量三处，并跑注入反证；对齐/修复/性能类改动不升版本（见 note 089 §3 判据先例）。
