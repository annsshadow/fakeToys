# llm-lab 与 auto-checkin 子项目体检（t432）

- 日期：2026-12-19
- 性质：浅层体检，**只读**（本 note 之外无改动）。
- 环境：Windows 宿主，Python 3.12.10（已装 numpy / pytest / torch 2.14.1+cpu），Node + npm（auto-checkin 的 node_modules 已装）。

## 0. 结论速览

| 子项目 | 能跑？ | 文档一致？ | 明显缺口 |
|---|---|---|---|
| llm-lab | `python -m pytest tests` → **EXIT=0，167 passed in 7.94s** | **否**：README 的测试数与 torch 版本口径过期 | 2 个 M 级文档/依赖口径问题 |
| auto-checkin | `npm run typecheck` → **0**；`npm test` → **0（191 tests / 191 pass）**；`npm run test:ratchet` → **0** | 是（README/DEPLOY 的命令与 package.json 一一对应） | 无阻断；实站连通性无法在本机验证 |

## 1. 结构与文档一致性

### llm-lab
- 目录与 README「两条代码轨」一致：`minigrad/`、`torchgpt/`（`torchgpt/main.py` 存在）、`experiments/`、`tests/`、`data/tiny_corpus.txt`。
- **[M] README 的测试数字过期**（`llm-lab/README.md:23`、`:33`、`:38`）：README 写「62 passed, 10 skipped（未装 torch）」/「装 torch 后 95 passed」/「已在 Python 3.12.10 + torch 2.14.1+cpu 上实测 95/95 全绿」；当前同一环境下实测 **167 passed**（0 skipped）。
- **[M] torch 版本口径不一致**：`llm-lab/requirements-torch.txt` 写 `torch>=2.15.0`，而 README.md:38 声称的实测版本是 2.14.1+cpu（当前环境装的也是 2.14.1+cpu）。两者必居其一要改：要么把下限降到 2.14，要么把 README 的「实测版本」改成 ≥2.15。
- **[L] `pytest tests/ -q` 会吞掉汇总行**：`llm-lab/pyproject.toml` 的 `[tool.pytest.ini_options] addopts = "-q"` 与 README 命令里的 `-q` 叠加成 `-qq`，实测只打印进度点、没有 `167 passed`。建议 README 去掉 `-q`（或去掉 addopts）。
- 依赖：`requirements.txt`（numpy>=2.5.5、pytest>=9.2.0）与 README「只需 numpy + pytest」一致。

### auto-checkin
- `auto-checkin/package.json` 的 scripts 与 README.md / DEPLOY.md 里出现的命令一一对应：`start`、`run-once`、`run-site -- <site>`、`login -- <site>`、`setup:browser`、`repair:browser`、`verify:browser`、`test`、`test:coverage`、`test:ratchet`、`typecheck`。
- README「9 个模块各钉一条行覆盖地板」与 `coverage-baseline.json` 的 9 个键（justwoker/vyceai/agentrouter/newapi-client/runner/scheduler/server/lock/login）一致。
- **[L] 无法在本机验证的宣称**：README 开头「已接入三个站点（均已实测跑通）」需要联网 + 真实站点账号（`.env`，本任务不碰真值文件），本地只能验证单测与类型。

## 2. 能否构建/测试（实跑）

| 命令 | 退出码 | 归类 |
|---|---|---|
| `cd llm-lab && python -m pytest tests` | **0** | 167 passed in 7.94s（torch 已装；README 的 62/95 计数均过期） |
| `cd auto-checkin && npm run typecheck`（tsc --noEmit） | **0** | 通过 |
| `cd auto-checkin && npm test`（tsx --test test/*.test.ts） | **0** | tests 191 / pass 191 / fail 0 / skipped 0（7.1s） |
| `cd auto-checkin && npm run test:ratchet` | **0** | 9 个模块覆盖率均「持平地板」 |

没有任何「跑不动」的入口；两个项目的真实入口（pyproject/pytest、package.json scripts）都在。

## 3. 代码里的明显缺口

- **TODO/FIXME**：`llm-lab` 0 处；`auto-checkin` 的 `src/`、`test/` 0 处（仅 `src/browser.ts:76` 一处 `@ts-expect-error`，带注释说明是浏览器端全局兜底）。
- **未实现函数 / 单测空壳**：未发现。llm-lab 167 条测试全过；auto-checkin 191 条全过，`test/` 下 188 个 `test(...)` 声明（其余由循环生成）。
- **死配置**：未发现。auto-checkin 的 `config.example.json` / `.env.example` 与代码读取的配置名一致（抽查 `--site`、`PANEL_TOKEN`、`browser.headless`）。
- 仓库卫生：auto-checkin 只跟踪 63 个文件（src/test/配置/文档），`data/`、`logs/`、`coverage/`、`.env` 均未入库；llm-lab 只跟踪 51 个文件，`.coverage`、`checkpoints/ckpt.pt` 未入库。

## 4. 与 docs/shared/solutions 的对照

| 已知方案 | 适用性 |
|---|---|
| `best-practices/browser-e2e-reverification-and-environment-independent-deployment.md` | **可对照**：auto-checkin 是 Playwright 浏览器项目，已有 `verify:browser`（退出码 20 = executable 缺失）与自动重装，思路同族；可把其中「环境独立部署」的检查清单对一遍。 |
| `best-practices/checkpoint-resume-actual-length-authority.md` | **不适用**：llm-lab 的 `minigrad/checkpoint.py` 只做原子写 + 形状校验（无「续训全集 = 盘上 total_items」语义）。 |
| `best-practices/auto-snapshot-retention-cap.md`、`append-only-history-retention-cap.md` | **部分适用**：auto-checkin 的 `logs/`、`data/`、`coverage/tmp/` 只增不减（本地未入库），可参考保留策略。 |
| `best-practices/test-hygiene-ast-triage-and-coverage-traps.md` | auto-checkin 的覆盖率棘轮已用 ratchet 思路，无重复实现。 |

未发现「重复造轮子」的实证：两个项目都各自用项目内工具，不依赖其它子项目。

## 5. 下一步最值得做的 3 件事

1. **（M）llm-lab 文档口径一次修完**：`README.md:23/:33/:38` 的测试数改为实测 167，并统一 torch 口径（`requirements-torch.txt` 的 `torch>=2.15.0` 与 README 的 2.14.1 实测版本二选一）。
2. **（M）auto-checkin 的实站闭环转成可触发轨**：把「三站点实测跑通」从 README 宣称变成 `workflow_dispatch`/本地 SOP（需联网 + 凭证），并在 README 标注「未复测时以单测与类型为准」。
3. **（L）统一 pytest 调用口径**：llm-lab README 去掉 `-q`（或删 pyproject 的 `addopts`），让 `167 passed` 汇总行可见；同时把 `npm run test:ratchet` 写进 auto-checkin 的 CI 说明。

## 6. 门禁

`node scripts/check-docs-integrity.mjs` → EXIT=0（见任务回报）。未碰 `.local.keys`，未 git add/commit/push。
