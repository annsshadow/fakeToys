# t61 · laiyipao 第三轮自主排查

- 成员：laiyipao-dev
- attempt_id：163ef1e4-e8cf-4b31-b89a-dd603a7e6ffb
- 范围：仅 `laiyipao/`（未改 oa4rust / augmentor）
- 分支：opt1000/laiyipao-r660；不推远端、不部署

## 环境与基线

- 服务端带库测试：docker `lai-t61-pg`（postgres:16-alpine，127.0.0.1:55470）内建 `laiyipao` 库，migrate+seed 成功。httpapi e2e 要求 `TEST_DATABASE_URL` 指向**已迁移且带种子**的库：`e2eAdminDSN` 会把 DSN 里的 `/laiyipao` 换成 `/postgres` 去建临时库（`routes_failpath_e2e_test.go:37-53`），而 `handlers_admin_e2e_test.go:24-57` 直接向 admin_users 插数据。
- 全量 `go test ./internal/httpapi -count=1 -timeout 30m`：611.574s，**仅 1 个失败**：`TestParamValidationUsesBadInputCode/levelCoach_重复_window_days`（`error_code_consistency_test.go:63`，code=`http_error`，期望 `bad_input`）。
  - 该失败来自**他人未提交改动**：工作树里 `handlers_r21.go` 的重复分支被标了 `// INJECTED`；同批未提交的还有 `handlers_advice_action.go`、`handlers_r20.go`、`handlers_recommendation_impact.go`、`telemetry.go`、`httperr/error_entry_test.go`、`service/level_authority_cache_test.go`，且 `error_code_consistency_test.go` 未跟踪。按「不覆盖他人未提交改动」未动这些文件，只上报。
- 之前多包并发跑测时 `TestE2ER20BucketsUseBusinessDay`（`routes_e2e_r20_battle_efficiency_test.go:156`）曾 10 分钟超时 panic；单独运行 **3.05s PASS** → 并发资源争用，不是产品或测试缺陷。
- miniapp 全量 vitest 基线：313 files / 2746 tests 通过、2 skipped。
- admin vitest 基线：`tests/__t53_probe.test.ts` 1 failed（他人临时探针），其余 94 files / 1056 tests 通过。

## 本轮闭环项（1 项）

### 排行榜分差卡在名单外渲染空块、并吞掉说明

- 现象：榜单只回前 N 名，而我的名次可能在其后（例：rank=10、已加载 3 名）。`chaseGap` 返回 `{ toAbove: null, toBelow: null }` —— 对象恒真，模板渲染出空的 `.chase-gap`，同时把 `v-else` 的提示吞掉：有成绩的玩家既看不到分差，也看不到任何说明。名单只有自己一条时还会显示「打一局战斗积累成长值后就会出现在战力榜上」这种「尚未上榜」的误导文案。
- 文件：`laiyipao/miniapp/src/subPackages/extra/pages/rank/rank.vue`（`chaseGap` 计算 + 「我的排名」模板）
- 复现：进排行榜（战力榜），`/leaderboard` 只回 3 条、`/leaderboard/me` 回 rank=10 → 我的排名卡只有名次与分数，无分差、无提示。
- 修复：两个方向都没有可比对象时 `chaseGap` 返回 null；模板新增 `v-else-if="myRank.rank > 0"` 分支：名次在已加载名单外显示「你的名次在前 N 名之外，分差暂不可见。」，否则显示「分差暂不可用。」；只有 rank=0 才回落到 noScoreHint。
- 先红后绿：`rank.test.ts` 新增 2 例（名次在名单外；名单只有自己）。修前 2 failed / 18 passed；修后 20/20 passed。`vue-tsc --noEmit -p tsconfig.json` exit 0；eslint 对 test.ts 0 错误（rank.vue 被 eslint 配置忽略）。
- 提交：`2815534a7 fix(laiyipao-miniapp): 排行榜分差卡在名单外不再渲染空块 (t61)`

## 未闭环 / 风险

- 服务端唯一红测源自他人未提交的注入改动（`handlers_r21.go` 的 `// INJECTED`），需改动所有者或 captain 决定回滚还是补全后再提交；本轮不碰。
- 无其它遗留风险：本轮只改 miniapp 排行榜页与其测试。
