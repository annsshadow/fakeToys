# Dependabot 2 告警（1 moderate / 1 low）可达性判定与处置

- 日期：2026-12-19
- 渠道：GitHub → Repo → Security → Dependabot（只读；本会话 gh scope 无 `security_events`，未做 dismiss）
- 范围：`annsshadow/fakeToys` default branch 的 2 条 open Dependabot 告警
- 性质：只读盘点 + 可达性判定；**未改任何依赖、未 dismiss、未 git add/commit**

## 0. 结论速览

| 告警 | 严重度 | 包 | 结论 | 建议处置 |
|---|---|---|---|---|
| GHSA-x8qp-wqqm-57ph（CVE-2025-53892）| moderate | `@intlify/core-base@9.1.11`（经 `@dcloudio/uni-cli-shared` 进入 `oa4rust/pnpm-lock.yaml`）| **不可达**：应用运行时是 `vue-i18n@11.4.24`，9.1.11 只是 uni 构建链的 lockfile 可选映射，代码路径不使用它；且无 `escapeParameterHtml` 调用面 | dismiss（tolerable_risk，理由见 §3）|
| GHSA-8rc2-428q-7ww3 | low | 同上 `@intlify/core-base@9.1.11` | **不可达**：同上；应用侧 `vue-i18n@11.4.24 > 11.4.14` 修复版 | dismiss（tolerable_risk，同理由）|

> 一句话：这两条都不是「漏接」，而是 uni-app 工具链把 `@intlify/core-base` 钉死在 9.1.11 造成的**声明面告警**；真正的运行时用 11.4.24，已在 t211（2026-12-17）升级过并且构建产物里零命中。**升级不可行已被实测**（见 §3），因此建议 dismiss 而不是改版本。

## 1. 告警读取（确定性）

本会话有 `gh` 登录（账号 `annsshadow`，scope：`gist, read:org, repo, workflow`；**无** `security_events` → 只能读不能 dismiss）：

```
gh api repos/annsshadow/fakeToys/dependabot/alerts?state=open
```

返回恰好 **2 条** open 告警，与 GitHub 推送提示一致：

| # | 编号 | state | 严重度 | advisory | 包 | 引入锁文件 | 修复线 | 可达性声明 |
|---|---|---|---|---|---|---|---|---|
| 1 | 347 | open | moderate | GHSA-x8qp-wqqm-57ph | `@intlify/core-base` 9.1.11 | `oa4rust/pnpm-lock.yaml` | 9.x ≥ 9.14.5；11.x ≥ 11.1.10 | `verdict: disabled` |
| 2 | 291 | open | low | GHSA-8rc2-428q-7ww3 | 同上 | 同上 | 11.4.14（上游明确 v9/v10 不修）| `verdict: disabled` |

Dependabot 自身对两条都判 `disabled`（运行库不可达），这正是 vacuum-x86 老架构下的「lockfile-only 告警」形态。

dismiss API（供 captain/有 `security_events` 的账号使用，本会话无权限）：

```
gh api -X PATCH repos/annsshadow/fakeToys/dependabot/alerts/347 \
  -f state=dismissed -f dismissed_reason=tolerable_risk \
  -f dismissed_comment="@intlify/core-base@9.1.11 is a lockfile-only mapping of the uni-app build toolchain; app runtime uses vue-i18n@11.4.24 and the 9.x module is not imported (resolve.js alias is dead code in this env). No patched 9.x chain exists without breaking mp-weixin build; upstream v9 is EOL."
# 291 同命令，换编号与理由：upstream explicitly does not fix v9/v10; app-side vue-i18n@11.4.24 is already patched.
```

## 2. 可达性证据（运行时）

### 2.1 应用侧不消费 9.1.11

- `oa4rust/mobile` 源码对 `vue-i18n` / `useI18n` 的导入：**0 处**（`git grep` 全 mobile 目录）。
- `pnpm why @intlify/core-base`：9.1.11 的全部引入路径都经过 `mobile > @dcloudio/* > @dcloudio/uni-cli-shared > @intlify/core-base`；应用侧 `vue-i18n@11.4.24`（`sdk` 包声明）是独立解析树。
- uni 运行时 i18n 来自其自带 `@dcloudio/uni-i18n`（0 依赖），不经 intlify。

### 2.2 uni-cli-shared 的 9.x 映射是死代码

`oa4rust/node_modules/.pnpm/@dcloudio+uni-cli-shared@*/dist/resolve.js`：

```js
resolveVueI18nDependencies(): // 仅当
  process.env.UNI_APP_X === 'true' && resolveProjectVueI18n() === undefined
  // 时返回别名 → 指向 uni-cli-shared 自带的 lib/dom2 副本（vendored 11.4.6），
  // 从不指向 node_modules 里的 9.1.11。
resolveVueI18nAlias() // 由 uni-app-vite/index.js L24、uni-mp-vite/index.js L58 展开
```

本仓判据：
1. **无 `UNI_APP_X`**：全仓（构建脚本、CI、文档）0 处引用；mobile 走 `uni build` / `uni -p mp-weixin`，非 uni-app-x 工程 → 恒为空。
2. **项目声明了 vue-i18n**：`sdk/package.json:28` 有 `vue-i18n ^11.4.24`，`resolveProjectVueI18n` 命中 → 同样返回 `{}`。

⇒ 别名从未注入，`@intlify/core-base@9.1.11` 不进入任何构建模块图。

### 2.3 下发产物里没有泄漏副本

`oa4rust/mobile/dist/`（2026-12-18 19:11 构建，含 `build/h5` 与 `build/mp-weixin`，101 个 JS 文件 + 全部产物文件）：

- `escapeParams` / `sanitizeTranslatedHtml` / `@intlify/core-base` 标记：**0 命中**。
- 结合 §2.2，产物里既没有 9.1.11 的代码，也没有调用点。

### 2.4 触发这些 CVE 的应用前置条件不存在

- 两条 RHS 都要求应用自己调用 `escapeParameterHtml` / `escapeParameter + 命名参数插值`。
- 全仓 `escapeParameter` 调用点：**0**（前端/mobile/SDK 均无 `v-html`，见下）。
- 全仓 `v-html` 只在 `laiyipao/admin` 的**注释与 CSP 测试**里出现（明示「本项目 0 XSS sink」），oa4rust 前端/mobile 无 `v-html`。

## 3. 为什么「升级」不是可选项（实测）

2026-12-17（t211）已实测三条路，结论记录在 `oa4rust/pnpm-workspace.yaml` overrides 注释（L11-31、L107-110）与 `docs/work/cross/ops/2026-11-08-002-cross-subproject-optimization-backlog.md`：

| 方案 | 实测结果 |
|---|---|
| 9.1.9 → 9.1.11（当前）| 修掉 GHSA-p2ph-7g93-hw3m，告警从 4 降回本 2 条 |
| → 9.14.5 | `pnpm audit` 反涨到 **8 条（5 high）**——9.14.5 自身命中 escapeParameter XSS 系列 |
| → 11.4.24 | `mp-weixin` 构建**被打断**（9.x `handleFlatJson` 导出缺失），需改 uni-cli-shared 内部行为 |

⇒ 上游 9.x 已 EOL 不修（291 的修复线只有 11.4.14），任何「升级到修复版」要么引入更多高危、要么破坏移动端构建。叠加 §2 的不可达结论，处置应是 **dismiss(tolerable_risk) + 保留 9.1.11**，而不是改锁文件。

历史一致性：旧告警 279/280/281 与 291 曾在 2026-11-08 前后的 backlog 记录中被 dismiss，理由相同；本次只是 GitHub 在推送时把它们重新报出（state=open）。

## 4. 本地确定性扫描矩阵（排除其它同类漏网）

| 范围 | 工具 | 结果 |
|---|---|---|
| 仓库根 `pnpm-lock.yaml`（playwright 组）| `pnpm audit` | EXIT=0，0 条（3 deps）|
| `oa4rust/` | `pnpm audit` | EXIT=1，**恰 2 条** = 本报告 §1 的两个 GHSA，全部经 `@dcloudio/uni-cli-shared` |
| `laiyipao/admin` | `pnpm audit` | EXIT=0，0 条（291 deps）|
| `laiyipao/miniapp` | `pnpm audit` | EXIT=0，0 条（883 deps；该锁为 `@intlify/core-base@11.4.22`，非 9.x）|
| `laiyipao/server`（Go）| `govulncheck ./...`（govulncheck v1.9.0 / go1.26.3）| `No vulnerabilities found.` |
| `oa4rust/backend`（Cargo）| `cargo audit` | EXIT=1，**1 条** RUSTSEC-2026-0459 `libsqlite3-sys 0.30.1`（lockfile-only，详见 §5）|
| `augmentor/web` | `npm audit` | EXIT=0，0 条（369 deps）|
| `auto-checkin` | `npm audit` | EXIT=0，0 条（137 deps）|
| `augmentor`（Python）| `pip-audit` | **环境缺工具** → 跳过；requirements 只有 `>=,<` 下限区间，lock 只存包名+sha256，无可扫的精确版本集 |
| `llm-lab`（Python）| `pip-audit` | 同上跳过（`requirements.txt` 只有 numpy/pytest 下限）|

## 5. 附带发现：RUSTSEC-2026-0459 已进既有例外（无需新增动作）

`oa4rust/backend/security/rustsec-exceptions.toml` 已有条目：`libsqlite3-sys@0.30.1`，created 2026-12-15，**expires 2027-01-14**，理由与 `compensating_control` 写明「lockfile-only、sqlx 的 sqlite feature 从不启用、cargo tree 无输出」。本轮复核：

- `cargo tree -i libsqlite3-sys` → `nothing to print`；`--target all` 同样无输出。
- workspace 的 sqlx 全部用 `sqlx-postgres`（`backend/Cargo.toml:234`、`crates/shared/Cargo.toml`、`crates/shared_db/Cargo.toml`、`crates/shared_http/Cargo.toml`）。
- 生产库是 PostgreSQL；该 crate 副本不会被编译/链接。

⇒ 属于同一类「lockfile-only、不可达」，既有 30 天重 triage 机制已覆盖；本次不新增例外、不改依赖。到期前若 sqlx 升级到可携带 `libsqlite3-sys >= 0.39.0` 的版本再做跟进。

## 6. 建议动作清单

1. 用有 `security_events` scope 的账号（或 GitHub 网页）对 **#347 与 #291** 执行 §1 的 dismiss(tolerable_risk)，comment 用本文件里的理由。
2. 两个告警不再复现；若 uni 工具链将来改行为或项目切换 uni-app-x（`UNI_APP_X=true`），需重新 triage。
3. 无需改锁文件；`oa4rust/pnpm-workspace.yaml` overrides 的现状（11.4.x → 11.4.24）保持不变。

## 7. 数据缺口（如实记录）

- `gh` 无 `security_events` scope → 无法在 CI/本地自动 dismiss，只能读状态；本次仅只读核对。
- `pip-audit` 未安装且 Python 依赖无精确锁 → 两个 Python 子项目的漏洞面本轮未覆盖（不影响 GitHub 告警结论，告警只涉及 Node）。
