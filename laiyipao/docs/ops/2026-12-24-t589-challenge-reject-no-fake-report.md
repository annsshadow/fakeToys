# t589 修复 challengeDefense 上报被拒后伪造 0 战报与全零 hash

## 1. 背景与问题证据
- t584 巡检候选 1：`laiyipao/miniapp/src/pages/me/me.vue` 原 `challenge()` 的 `catch`（HEAD 版本约 :1748-1761）在 `api.challengeDefense` 上报被拒后构造并写入伪造的 `ChallengeOutcome`（`seed: '0'`、`replay_hash: '0000000000000000'`、`kills: 0`、`leaked: 0`、`hp_left_pct: 100`、`duration_ms: 0`、`won: false`）赋给 `lastChallenge`，仅在对象上附带 `error`。
- 模板 `laiyipao/miniapp/src/pages/me/me.vue:363-385` 的 `v-if="lastChallenge"` 卡片把该对象渲染为「挑战结果 · 未能攻破」、击杀/漏怪 `0 / 0`、防线剩余血量 `100%`、用时 `0.0s`，并展示「回放哈希 0000000000000000」。
- 后果：上报失败被伪装成真实战败，全零假 hash 与「回放哈希」标签并存，玩家可能拿假 hash 去验真页验真或据此误判自身构筑战力。
- 旧契约锁定错误行为：`laiyipao/miniapp/src/pages/me/me.test.ts:508` 原用例「上报失败 → 页面兜底构造失败战报并展示错误」显式断言页面包含「未能攻破」。
- 合同路径笔误与更正记录：t589 原始 `inScope` / `verify` 写成 `laiyipao/miniapp/src/pages/me.vue`、`src/pages/me.test.ts`（漏 `/me/`）。原 `verify` 命令 `cd laiyipao/miniapp && npx vitest run src/pages/me.test.ts --config vitest.config.ts` 实测失败（`No test files found, exiting with code 1`，exitCode 1）。已报告 captain，由 captain 使用 `agent_teams_amend_task`（revision 1）更正 `inScope` 为 `laiyipao/miniapp/src/pages/me/me.vue`、`laiyipao/miniapp/src/pages/me/me.test.ts`，`verify` 定向 vitest 路径更正为 `src/pages/me/me.test.ts`。

## 2. 根因与方案
- 根因：把「服务端未确认回执」混同于「战斗失败」，在请求 `catch` 分支用占位数值拼出符合 `ChallengeOutcome` 形状的假对象写进正式战报状态 `lastChallenge`，前端没有区分「本地模拟报错」「服务端上报被拒」与「真实战果」。
- 最小方案（不虚构业务规则、不改后端接口）：
  1. 删除 `catch` 中伪造的 `ChallengeOutcome` 字面量，改为 `lastChallenge.value = null` + `challengeError.value = (e as Error)?.message || '网络异常，请稍后重试'`；开始新一次挑战时先清 `challengeError.value = ''` 并记录 `challengeRetryTarget.value = target`。
  2. 新增独立错误卡（`v-if="challengeError"`、`v-show="meTab === 'main'"`、`role="alert"`）：标题「挑战结果提交失败」、显示真实错误信息、明确说明「未获取到服务端确认回执，不展示未经确认的战果或回放哈希。」，不展示任何击杀/血量/hash 数值。
  3. 提供可重试入口 `.challenge-error-retry`（`role="button"`、`tabindex="0"`、`:aria-disabled` 随 `simulating` 变化，click / Enter / Space 统一调用 `retryChallenge()`，文案「重试挑战 / 模拟中」）。`retryChallenge()` 在 `simulating` 非 0 时直接返回防重入，否则复用原 `challenge(target)` 完整流程（本地模拟 + 上报 + 既有成功刷新链路）。
  4. 已有旧战果后再次挑战若上报失败，同时清掉旧 `lastChallenge` 并展示错误卡，避免旧真战果与本次失败原因混淆。

## 3. 改动清单（仅 laiyipao/）
- `laiyipao/miniapp/src/pages/me/me.vue`：新增 `challengeError` / `challengeRetryTarget` 状态、错误提示卡（`me.vue:340-364`）、`retryChallenge()`（:1787-1791）；`challenge()` 开始时重置错误态（:1731-1732），`catch` 改为诚实失败反馈（:1777-1780），不再构造或写入伪造战报。
- `laiyipao/miniapp/src/pages/me/me.test.ts`：替换原 :508 旧用例为两条 t589 用例——①上报失败无 `0000000000000000` / 「未能攻破」 / `0 / 0`，出现含「上报失败」的 `role="alert"` 与 `.challenge-error-retry`，点击重试后 `challengeDefense` 共调用 2 次、错误消失并展示真实战报（`攻破防线`、`aaaabbbb`）；②先成功一次再失败，旧真战果 `aaaabbbb` 不残留、无假 hash。
- 本台账：`laiyipao/docs/ops/2026-12-24-t589-challenge-reject-no-fake-report.md`。

## 4. 验证结果
- 原合同 verify 实测（路径笔误未修订前）：`cd laiyipao/miniapp && npx vitest run src/pages/me.test.ts --config vitest.config.ts` → `No test files found, exiting with code 1`（exitCode 1）。经 captain 修订合同为 `src/pages/me/me.test.ts` 后执行通过。
- RED（改 `me.vue` 之前，仅写入新测试）：`cd laiyipao/miniapp && npx vitest run src/pages/me/me.test.ts --config vitest.config.ts` → 2 failed | 32 passed (34)；两条 t589 用例均失败在 `AssertionError: expected '...挑战结果未能攻破击杀 / 漏怪0 / 0防线剩余血量100%用时0.0s回放哈希0000000000000000...' not to contain '0000000000000000'`。
- GREEN（修订后 verify 命令）：`cd laiyipao/miniapp && npx vitest run src/pages/me/me.test.ts --config vitest.config.ts` → 1 文件通过 / 34 用例通过（34 passed）。
- 关联测试：`npx vitest run src/pages/me/me.test.ts src/pages/me/me_challenge_inflight.test.ts src/pages/R578.meKeyboardA11y.contract.test.ts src/pages/replay_hash_terminology.test.ts --config vitest.config.ts` → 4 文件通过 / 48 用例通过（48 passed）。
- 变异撤修可复现失败：临时用 `git show HEAD:laiyipao/miniapp/src/pages/me/me.vue` 覆盖 `me.vue`（保留新测试）执行 `npx vitest run src/pages/me/me.test.ts --config vitest.config.ts -t "t589"` → 2 failed | 32 skipped (34)，vitest 退出码 1（`MUTATION_EXIT_CODE=1`），两条均在 `not.toContain('0000000000000000')` 处失败；随后从备份恢复修复后的 `me.vue` 并复跑上述 GREEN 通过。
- 静态门禁（均在 `laiyipao/miniapp` 下执行）：`npm run type-check`（`vue-tsc --noEmit`）exit 0、`npm run lint`（`eslint`）exit 0、`npm run a11y:check` exit 0（`[a11y-gate] OK · 7 WCAG 2.2 AA rules · 3 fixed scenes`）。
- 全量测试：`pnpm test` → 332 文件通过 | 1 跳过（333）、2926 用例通过 | 2 跳过（2928），exit 0。

## 5. 遗留风险与边界
- 重试语义：因服务端未返回确认回执，前端不保留本地模拟结果；点击「重试挑战」会重新执行本地模拟并再次调用 `api.challengeDefense`（种子按分钟桶/随机规则生成，可能与首次相同或不同）。若属「服务端已落库但响应丢失」的超时场景，重试会由服务端既有 `can_challenge` / 今日剩余次数规则校验；若次数已用尽，页面如实展示服务端拒绝原因，不伪造成功也不绕过限制。这是不虚构「重放原请求」业务规则的取舍。
- 成功上报后的 `refreshWallet` / `loadDefenses` / `loadChallengeHistory` / `loadDefenseChallengeHistory` 内部均自行 catch 吞错，不会误入本 `catch`；本地 `runChallenge` 主动报错仍走既有 `if (outcome.error)` 分支展示模拟战报不上报，行为未变。
- 未做真机浏览器走查，验证基于 jsdom 挂载、全量 vitest 与静态门禁。
