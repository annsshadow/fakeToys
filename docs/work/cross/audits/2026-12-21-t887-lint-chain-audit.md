# lint 清零链审计（T887）

- 日期：2026-12-21
- 性质：只读取证 + **一项最小修复**（见 §4）。未碰 `.local.keys`，未 git 操作。

## 1. 现有 lint/警告门禁清单（file:line）

| 面 | 门禁 | 位置 | 备注 |
|---|---|---|---|
| DSH 根脚本 | `check-warnings.mjs`（多检查项）、`check-docs-integrity.mjs`、`check-license-headers.mjs`、`check-slo.mjs`、`multi-instance-check.mjs`、`ci-workflow-gate.py`、`ci-yaml-check.py`、`assert-no-warnings.sh`、`rust-env.sh`、`security-baseline-tools.py` | `scripts/` | 仓库根**没有** `package.json`，这些是独立 Node/Python 脚本 |
| 聚合 CI（warnings-gate） | 三组 `--only`：`license,docs-integrity,script-paths,admin-config-drift` / `rust-lints,llm-lab,llm-lab-tests,augmentor-web` / `generated-tests,openapi-paths,generated-artifacts,r7-readonly-cross-check` | `.github/workflows/warnings-gate.yml`（三处 `run:`） | 这是全仓最集中的“清零链” |
| augmentor web | `eslint . --max-warnings 0` + `prettier --check src` + `tsc` | `augmentor/web/package.json` scripts；CI 在 `.github/workflows/ai-platform-ci.yml:195-202` | 本地两条均 0 |
| augmentor Python | 仅字节码编译 + pytest（无 ruff/flake8/mypy 配置） | warnings-gate 的 Python 项 / ai-platform-ci | 缺口见 §3 |
| oa4rust 前端 | Biome `lint` / `format:check` / 递归 `typecheck` | `oa4rust/package.json`、`oa4rust/biome.json` | **CI 不跑**：`oa4rust-web.yml:99-102` 明文「Biome 门禁已退休（2026-12-14）… 该门禁自加入起从未绿过」 |
| oa4rust Rust | clippy `--all-targets` deny warnings + rustfmt | `.github/workflows/oa4rust-ci.yml:103-104` | |
| laiyipao Go | `go vet ./...` + `gofmt -l` | `.github/workflows/laiyipao-ci.yml`（go vet 一行） | 本地两条均 0 |
| laiyipao admin / miniapp | **无 lint 脚本**：只有 `type-check`（admin/miniapp）、`a11y:check`/`size:check`/`sfx:check`（miniapp） | `laiyipao/admin/package.json`、`laiyipao/miniapp/package.json` | 缺口见 §3 |
| auto-checkin | 只有 `typecheck` | `auto-checkin/package.json` | 缺口 |
| llm-lab | 无 `package.json`；`pyproject.toml`；CI 跑 compileall + pytest | warnings-gate | 未见独立 linter 门禁 |

## 2. 实跑读数（只读；2026-12-21 本机）

| # | 命令 | exit | 摘要 |
|---|---|---|---|
| 1 | `node scripts/check-warnings.mjs --only license,docs-integrity,script-paths,admin-config-drift` | **1 → 0** | 改前 admin-config-drift FAIL（ACTION_LABEL 缺服务端审计 action `update_season`）；§4 修复后 1 项全 PASS |
| 2 | `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |
| 3 | `python scripts/ci-workflow-gate.py` | 0 | 13 个 workflow |
| 4 | `python scripts/ci-yaml-check.py .github/workflows/*.yml` | 0 | 全部可解析 |
| 5 | `node --test scripts/tests` | 0 | 35 tests / 35 pass |
| 6 | `cargo fmt --all -- --check`（oa4rust/backend） | 0 | |
| 7 | `gofmt -l .`（laiyipao/server） | 0 | 无输出 |
| 8 | `go vet ./...`（laiyipao/server） | 0 | 无输出 |
| 9 | `npm run lint`（oa4rust，biome） | **1** | 664 infos（warnings），`--error-on-warnings` 判红 |
| 10 | `npm run format:check`（oa4rust，biome） | **1** | 有文件未格式化 |
| 11 | `npm run lint`（augmentor/web，eslint） | 0 | |
| 12 | `npm run format:check`（augmentor/web，prettier） | 0 | |
| 13 | `node scripts/check-warnings.mjs --only rust-lints,llm-lab,llm-lab-tests,augmentor-web` | **1** | augmentor-web FAIL：Vite 构建告警 `(!) Some chunks are larger than 1200 kB after minification`（其余三项 PASS） |
| 14 | `node scripts/check-warnings.mjs --only generated-tests,openapi-paths,generated-artifacts,r7-readonly-cross-check` | **1** | generated-tests FAIL：`processplatform_service_processing` 的 `tests_generated.rs` 与生成器不一致（已提交 :1470 `async fn test_touch_urge()` vs 生成 `async fn test_review_create_work()`） |

未跑并说明原因：`cargo clippy`（需全量编译，成本高；rustfmt 已跑）、`check-slo.mjs` / `multi-instance-check.mjs` / `assert-no-warnings.sh`（需要运行中的服务或参数，本轮无服务）。

## 3. 缺口清单

1. **聚合门禁当前是红的，三处**：
   - `admin-config-drift`：本轮已修（§4）。
   - `augmentor-web`：chunk > 1200 kB 的 Vite 告警。正确修法是拆包；把 `chunkSizeWarningLimit` 再调高属于压制，不建议。
   - `generated-tests`：真漂移（生成器产物与已提交产物不一致）。属 oa4rust/backend 生成物，需要重新生成并提交，本轮最小修复原则下未动。
2. **没有 lint 门禁的面**：laiyipao admin、laiyipao miniapp、auto-checkin（都只有 type-check）；augmentor 的 Python 只有 compileall，没有 ruff/flake8/mypy 配置。
3. **未接入 CI 的门禁**：oa4rust 前端的 Biome（被明文退休，理由见 oa4rust-web.yml:99-102）；根 `scripts/` 里的 `check-slo.mjs`、`multi-instance-check.mjs`、`assert-no-warnings.sh` 未见 workflow 调用。
4. **本地与 CI 口径不一致**：oa4rust 前端本地 `lint`/`format:check` 红、CI 不跑（有意退休）；augmentor web 两侧一致（都跑且绿）。
5. **已知豁免是否仍有效**：Biome 的豁免理由「自加入起从未绿过」**仍然成立**（本地现量 664 infos + format 红）；但它意味着债务在累积，是否重启该门禁是产品决定。
6. **mobile / 其它 package**：根 `mobile/package.json` 不存在（实际在 `oa4rust/mobile`），本轮未展开，需确认它是否在 lint 覆盖面内。

## 4. 最小修复（本轮唯一改动）

`laiyipao/admin/src/views/ContentView.vue` 的 `ACTION_LABEL`（:758 起）补一行：

```ts
update_season: '更新赛季',
```

依据：服务端真实审计动作 `update_season`（`laiyipao/server/internal/service/season.go:168`，并有 `season_test.go:238` 查询它）。admin 枚举映射与服务端白名单的一致性由 `check-warnings` 的 `admin-config-drift` 项守护。

复跑（对应 lint）：

```
node scripts/check-warnings.mjs --only admin-config-drift
- laiyipao admin 枚举映射与服务端白名单一致 … PASS
1 项检查：1 通过 / 0 失败 / 0 跳过   exit=0
```

## 5. 门禁

- `node scripts/check-docs-integrity.mjs` → 失效 0，EXIT=0。
- 对应 lint：`admin-config-drift` → EXIT=0（见 §4）。

## 6. 待办（未做，留给后续单）

- 重新生成 oa4rust/backend 的 `tests_generated.rs` 并提交（generated-tests 转绿）。
- 决定 augmentor/web 的 chunk 拆分或告警上限口径。
- 给 laiyipao admin/miniapp、auto-checkin、augmentor Python 选型并接入 lint（需产品拍板工具链）。
- 决定是否重启 oa4rust 前端 Biome 门禁（或正式关闭并归档 biome.json）。
