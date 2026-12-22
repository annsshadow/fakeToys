---
date: 2026-12-20
task: t633
project: laiyipao
kind: impl
---

# 排行榜与赛季结算并发/幂等审计（t633）

结论先行：四个判据逐一取证后，三条已有专门测试覆盖、一条（赛季任务并发领奖）此前无专门测试，本次补上可证伪测试并做注入反证。**未发现产品缺陷**，无需改产品代码；`game.go` 在反证后按 SHA 校验干净还原。

## 范围与方法

只动 `laiyipao/server/` 与 `docs/work/laiyipao/notes/`，不 commit/push、不碰 `.local_keys`。方法沿用 t624/t584：先静态定位写入口，逐判据判定「已有证据 / 缺口」，对缺口构造并发复现，确认真缺陷才改。一次性 PG：`docker run --name t633pg -e POSTGRES_PASSWORD=postgres -p 55496:5432 postgres:16-alpine`，migrate + seed 后 `TEST_DATABASE_URL` 指向该库，用完 `docker rm -f t633pg`（已删）。

## 四判据逐条取证

| 判据 | 写入口 / 关键代码 | 判据为何成立 | 既有守卫测试 |
|---|---|---|---|
| 结算只执行一次（重放/双击） | `SettleBattle` (`game.go:250`)，token 认领 `UPDATE battle_tokens SET used_at=now() WHERE id=$1 AND user_id=$2 AND used_at IS NULL` (`game.go:492`) + `RowsAffected()==0 → ErrForbidden` (`game.go:497`) | 条件 UPDATE 是互斥点，重放第二次影响 0 行即拒发 | `TestConcurrentSettleSameTokenOnlyOnce`、`battle_token_recovery_test.go`、`ownership_scan_test.go` |
| 赛季切换与结算竞态（旧榜写新季/双发/榜行丢失） | 赛季框架设计 note（`2026-12-19-008-season-framework-design.md` §2.6）明确「赛季排行榜另立任务、不做」；榜单存 `user_progress` 三列 `level_exp/clear_stage_max/min_power_clear_ever` (`economy.go:189-198`)，无赛季维度，物化靠触发器 `00028/00029` 迁移、结算同事务维护 | 榜单无赛季维度 ⇒「旧榜写入新季」不成立；结算与物化同事务 ⇒ 无「榜行丢失」窗口 | 设计 note 口径 + 触发器迁移 + 结算同事务 |
| 排序键并列稳定 | `leaderboardQuery` 内层 `ORDER BY score <dir>, user_id ASC LIMIT 200`、外层 `ORDER BY t.score <dir>, t.user_id ASC` (`economy.go:135-142`)；`dir` 来自 `leaderboardOrderSQL`（efficiency=ASC，其余 DESC）(`economy.go:229`)；`MyRank` 用同口径 `better+tie` 计算 (`economy.go:356`) | `user_id ASC` 是确定性 tiebreak，榜单序号与 `/me/rank` 同口径 | `TestMyRankMatchesLeaderboardOrder`（含同分）、`TestLeaderboardSnapshotMatchesRealtime`（100 用户×三榜对拍） |
| 离线缓存榜一致性 | 结算后 `s.flushLeaderboards()` (`game.go:694`)；`/me/rank` 刻意不缓存；`sliceLeaderboard` (`economy.go:174`) 切片防 append 污染共享缓存 | 写后失效 + 只读路径不缓存 + 切片隔离 | `TestSettleFlushesLeaderboardCache`、`TestLeaderboardAppendCannotCorruptCache` |

## 唯一缺口与本次修复

赛季任务领奖 `ClaimTask` (`game.go:1473`) 比 daily 多两步：`seasonWindow/seasonsForTx` 解析当前赛季并校验 `task.season_id == season.ID` (`game.go:1500`)，`taskPeriodStart` 对 season scope 返回赛季首日而非当前业务日。既有 `TestConcurrentClaimTaskOnlyOnce` 用 daily 任务，覆盖不到这条分派路径——若有人把赛季任务 `task_date` 写回当前日、或让赛季归属校验在并发下失效，条件 UPDATE 幂等键分裂即可能重复发奖。

新增 `season_claim_concurrency_test.go::TestConcurrentClaimSeasonTaskOnlyOnce`：插一个 `scope=season`、`season_id=9001`、`target=1`、`reward={"coin":500}` 的赛季任务，`bumpTasks` 累加进度到赛季首日行，20 worker 并发 `ClaimTask`，断言成功次数恰好 1、金币增量恰好 500。

## SQL / EXPLAIN 说明

本次审计为并发/幂等取证，未新增或修改查询 SQL（无窗口下推或索引相关改动），故无新 EXPLAIN 项。四判据涉及的写语句均是带 `WHERE ... claimed_at/used_at IS NULL` 的条件 UPDATE，互斥性由 `RowsAffected()` 守卫保证，已由下述注入反证实证。

## 注入反证（证明测试可证伪）

目标：`ClaimTask` 条件 UPDATE 的 `if tag.RowsAffected() == 0 { return ErrForbidden }` (`game.go:1544`)。

- 注入前 SHA256：`84C71ABDAE82F9046FDF9D308123B7F2E863B89BCFF7DFE2D1CF8F87364C6550`
- 注入：临时移除该守卫（保留 `_ = tag`）→ 重跑 `TestConcurrentClaimSeasonTaskOnlyOnce`
- 结果：**FAIL**，输出 `赛季任务并发领取成功 2 次，应恰好 1 次 —— 奖励被重复发放`，`INJECT_TEST_EXIT=1` —— 证明该测试确实能捕获并发双发缺陷，不是恒绿摆设。
- 还原后 SHA256：`84C71ABDAE82F9046FDF9D308123B7F2E863B89BCFF7DFE2D1CF8F87364C6550`（`SHA_MATCH=True`），`git diff -- internal/service/game.go` 无输出 —— 注入干净还原，产品代码零改动。

## 门禁输出

```
gofmt -l internal/service/season_claim_concurrency_test.go  → []（空）
go build ./...                                              → EXIT=0
go vet ./...                                                → EXIT=0
go test -p 1 -count=1 -run '^(TestConcurrentClaimSeasonTaskOnlyOnce|TestConcurrentClaimTaskOnlyOnce|
  TestConcurrentSettleSameTokenOnlyOnce|TestMyRankMatchesLeaderboardOrder|TestSettleFlushesLeaderboardCache|
  TestLeaderboardSnapshotMatchesRealtime|TestSeasonTaskLoadBumpClaim)$' ./internal/service
                                                            → ok 16.527s EXIT=0
node scripts/check-docs-integrity.mjs                       → 58/58 solutions、失效 0、EXIT=0
docker rm -f t633pg                                         → EXIT=0
```

新增测试单独跑（注入前）：`ok 2.376s`，日志 `并发窗口：20 个 worker，峰值同时在飞 20`、`赛季任务并发领取：成功 1 次，金币 2000 → 2500（增量 500）`。

## 工作树

仅新增 `laiyipao/server/internal/service/season_claim_concurrency_test.go`；`game.go` 无改动。未 commit/push。

## 后续

无待修缺陷。若将来落地「赛季排行榜」独立任务，需按本审计口径补赛季维度的榜单互斥与切换边界测试（当前榜单无赛季维度，本任务范围内不成立）。
