# Dependabot 开放 PR 分诊（2027-01-01）

- 类型：维护记录；范围：`app/dependabot` 针对 `main` 的依赖升级 PR。
- 结论：均为常规依赖版本升级，没有需要在本次测试服刷新中抢先合入的阻塞项；已关闭 1 个指向已删除子项目的过期 PR，其余 25 个分支已更新到最新 `main` 并保持开放，未使用管理员权限绕过必需检查。

## 1. 起始状态与处置

- 起始：`gh pr list --state open` 共 26 个，全部为 `app/dependabot`，base 均为 `main`，且全部落后于 `main`（`BEHIND`）。
- `#704 chore(deps): bump node-cron from 4.6.0 to 4.6.2 in /auto-checkin`：`main` 已在 `60d8f9e65`（`chore: 移除 auto-checkin 子项目及 CI 集成`）删除该子项目，PR 处于 `CONFLICTING/DIRTY`，已关闭并留言说明过期。
- 其余 25 个：逐一执行 `gh pr update-branch` 更新到最新 `main`（`ff368a3f6`，含 PR #797 统一主题与 PR #799 统计修复），全部变为 `MERGEABLE`；更新后 GitHub Actions 重新触发。

## 2. 更新后检查状态（2027-01-01 16:18 左右快照）

25 个全部为 `MERGEABLE / BLOCKED`，没有 `CONFLICTING` 或 `DIRTY`。

| PR | 依赖与范围 | 版本变化 | 失败/阻塞的检查（快照） |
|---|---|---|---|
| #798 | augmentor/web minimatch（npm_and_yarn group） | 11.0.12 → 11.0.31 | Dependency vulnerability gate、frontend-qa；其余多数已完成或排队 |
| #716 | laiyipao/admin vite | 8.4.1 → 8.4.6 | Dependency vulnerability gate、sbom |
| #715 | laiyipao/admin typescript-eslint | 8.75.0 → 8.77.0 | Dependency vulnerability gate、sbom |
| #714 | laiyipao/admin pinia | 4.1.0 → 4.1.1 | Dependency vulnerability gate、npm-audit、Supply-chain security gate、Backend tests & coverage、frontend-qa、sbom |
| #713 | augmentor langchain-core | >=1.9.6 → >=1.9.7 | Dependency vulnerability gate、python-lock-consistency |
| #712 | laiyipao/admin @vitejs/plugin-vue | 6.0.11 → 6.1.2 | Dependency vulnerability gate、sbom |
| #711 | oa4rust Cargo async-trait | 0.1.92 → 0.1.95 | Dependency vulnerability gate、sbom |
| #710 | docs/site oink | 1.9.1 → 1.9.2 | Dependency vulnerability gate、sbom |
| #709 | laiyipao/server pgx/v5 | 5.13.0 → 5.14.1 | Dependency vulnerability gate、sbom |
| #708 | laiyipao/admin element-plus | 2.14.9 → 2.14.10 | Dependency vulnerability gate、sbom |
| #707 | laiyipao/admin vue-router | 5.5.3 → 5.7.7 | Dependency vulnerability gate |
| #706 | laiyipao/admin vue | 3.5.46 → 3.5.48 | 快照时仍排队，无已出失败 |
| #705 | laiyipao/admin vue-tsc | 3.3.14 → 3.4.5 | 快照时仍排队 |
| #703 | .github/workflows/repository-audit.yml dorny/paths-filter | v3.0.2 → v4.0.3（主版本升级） | 快照时仍排队；建议单独评估破坏性变更后合入 |
| #702 | augmentor/web @vitejs/plugin-react | 6.3.1 → 6.4.0 | 快照时仍排队 |
| #701 | laiyipao/admin axios | 1.22.0 → 1.23.0 | 快照时仍排队 |
| #700 | oa4rust Cargo zip | 9.10.0 → 9.10.1 | 快照时仍排队 |
| #699 | laiyipao/miniapp vue-tsc | 3.4.4 → 3.4.5 | 快照时仍排队 |
| #698 | augmentor/web antd | 6.7.4 → 6.7.5 | 快照时仍排队 |
| #697 | augmentor/web react-router-dom | 7.18.7 → 7.18.8 | 快照时仍排队 |
| #696 | oa4rust Cargo uuid | 1.29.3 → 1.30.0 | 快照时仍排队 |
| #695 | augmentor/web vite | 8.4.5 → 8.4.6 | 快照时仍排队 |
| #694 | oa4rust Cargo thiserror | 2.0.21 → 2.0.24 | 快照时仍排队 |
| #692 | augmentor anthropic | >=2.24.0 → >=2.25.0 | 快照时仍排队 |
| #691 | augmentor fastapi | >=0.168.4 → >=0.168.5 | 快照时仍排队 |

## 3. 阻塞原因与证据

- 主要阻塞是 `laiyipao CI` 的 `Dependency vulnerability gate` job 在步骤 `Audit gates must not regress` 失败。该步骤（`.github/workflows/laiyipao-ci.yml` 约 465 行起）在 `laiyipao/miniapp` 与 `laiyipao/admin` 执行 `pnpm audit`，用 `laiyipao/scripts/audit-gate.cjs` 对照 `laiyipao/audit-baseline.ini` 检查漏洞计数与 overrides。
- 该失败是 `main` 既有状态，不是本次依赖升级引入：`main` 在 `ff368a3f6` 的 `laiyipao CI` 运行（run 53105773374）同样在 `Dependency vulnerability gate → Audit gates must not regress` 失败，随后 `laiyipao CI gate` 失败；同一提交上 `AI platform CI`、`OA4Rust web quality`、`pr-incremental-audit` 也处于 failure。
- 以 #714 为例，`npm-audit` 日志显示 4 个 high 来自 `@dcloudio/uni-mp-*` 传递依赖的 `ws`（GHSA-25qv-j4h4-x525，位于 miniapp 锁文件），不是 pinia 升级引入；其余 `sbom`、`python-lock-consistency`、`Supply-chain security gate`、`Backend tests & coverage`、`frontend-qa` 等失败/排队同样在多个互不相关的 PR 上重复出现，属于全仓门禁基线问题。
- 因此这些 PR 即使分支已最新且可无冲突合并，也无法通过分支保护正常合入；强行 `gh pr merge --admin` 会绕过必需检查，本次未这样做。

## 4. 建议的后续处理

1. 先由安全/维护负责人处理 `main` 上的 `Dependency vulnerability gate` 基线（例如评估 miniapp 中 `ws` 传递依赖的修复或受控更新 `audit-baseline.ini`），让 `main` 恢复绿色。
2. 基线修复后，按依赖域分批重跑并合入补丁/次版本升级：#714–#716、#706–#708、#712（laiyipao admin 一组）；#691、#692、#695、#698、#702、#713（augmentor 一组）；#694、#696、#700、#711（Cargo 一组）；#697、#701、#709、#710、#798 等其余项。
3. #703 为 GitHub Actions 主版本升级（v3 → v4），单独评审其输入/输出与权限变更后再合入，不与补丁升级混批。

## 5. 与测试服刷新的关系

- 测试服当前部署的是发布分支合并 `origin/main` 后的 `3310e9b8a`（详见 `docs/work/cross/ops/2027-01-01-testserver-latest-refresh.md`），已包含 `main` 最新业务代码；上述 bot PR 只是依赖版本更新，未合入不影响本次刷新。
- 全程未修改任何 bot 分支内容、未关闭仍有效的升级 PR、未绕过分支保护。