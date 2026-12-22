# llm-lab 评测可复现性最小落地

- 日期：2026-12-21
- 任务：t886（attempt 3，attempt_id `f7b72da9-b5f9-4c7b-b685-9a6540c206de`）
- 来源：round4 调研候选 #6（评测口径）；线上对标 LLM eval harness parity（2026-07-14）、MLflow 可复现评测（2026-09-10）

## 1. 只读盘点

| 项 | 现状 |
| --- | --- |
| 目录 | `llm-lab/`：`minigrad/`（纯 NumPy 原理轨）、`torchgpt/`（PyTorch 实战轨）、`experiments/`（尺度实验）、`tests/`、`data/`、`checkpoints/` |
| 评测脚本 | 只有 `torchgpt/eval.py` 的 `perplexity(model, data, block_size, ...)`；无 CLI `eval` 子命令（`torchgpt/main.py` 只有 `train`/`sample`） |
| 数据格式 | `data/tiny_corpus.txt` 字符级语料；`minigrad/data.py` 采样 batch |
| 结果存储 | `experiments/scaling_law.py` 写 `experiments/scaling_results.csv`（gitignored）；训练只打印统计；checkpoint（`minigrad/checkpoint.py`）打包参数+配置+词表 |
| 种子 | `minigrad/train.py:58,73-74`：`seed=1337`，`np.random.RandomState(seed)` + `np.random.seed(seed)`；`torchgpt/config.py:43` `TrainConfig.seed=1337`，`torchgpt/train.py:116` `torch.manual_seed(tc.seed)` |
| 环境记录 | 无：CSV 没有 seed/时间/git commit/依赖版本；`pyproject.toml` 只有 pytest/ruff 配置，明确「torch 不锁版本，可复现性靠记录当时验证过的版本」 |

## 2. 对标差距（3-5 条）

1. **结果文件不可追溯**：`scaling_results.csv` 只有 `size/params/final_train_loss/final_val_loss/vocab_size`，没有 seed、git commit、numpy/torch 版本、Python/平台、生成时间。换个环境重跑出的数没法判断是否同一口径。
2. **无统一评测入口与指标口径**：只有困惑度一个函数，且没有 CLI；训练统计、尺度实验、困惑度各自输出各自的格式。
3. **无 baseline 对比/回归阈值**：没有保存的参考结果，也没有「超过阈值即失败」的判定，指标变化无法区分噪声与退化。
4. **无方差/多次重复/pass@k**：单种子单次运行，没有置信区间或重复次数，无法判断差异是否显著。
5. **训练元数据不落盘**：`minigrad.train` 的 stats 只返回/打印，checkpoint 有模型配置但没有环境快照。

## 3. 本次最小落地（可复现性）

新增 `llm-lab/experiments/repro.py`：

- `collect_env(now=None, repo_root=None)` → `created_at`（UTC ISO）、`python`、`platform`、`numpy`、`torch`（未装为 null）、`git_commit`（取不到为 `unknown`，不抛异常）。只记录版本与平台名，不含用户名/绝对路径。
- `write_result(path, seed=, params=, results=, env=None)` → 统一 payload `{"schema": "llm-lab/result@1", "seed", "params", "results", "env"}`，用同目录临时文件 + `os.replace` 原子写盘（失败清理临时文件）。
- `package_version(name)` / `git_commit(repo_root)` 作为可测试的小单元。

接线 `llm-lab/experiments/scaling_law.py`：

- `run(..., out_meta=None, seed=1337)`：CSV 照旧写，另写 `scaling_results.meta.json`（默认与 CSV 同名 `.meta.json`），包含 seed、steps/batch_size/block_size/SIZES、结果行、环境快照。
- CLI 新增 `--seed`。
- `.gitignore` 忽略默认的 `experiments/scaling_results.meta.json`。

冒烟测试 `llm-lab/tests/test_repro_l95.py`（5 条，不调用真实模型，用 `FakeModel`）：

1. `collect_env` 只含约定键、时间戳确定、无本机路径/用户名；
2. 非 git 目录 `git_commit` 返回 `unknown`；
3. 假评测同种子逐位相同、不同种子不同；`write_result` 落盘内容与返回值一致；
4. 尺度实验的 meta 带 seed/params/results/env；
5. 尺度实验同种子两次运行结果行完全相同。

## 4. 验证

| 命令 | 结果 |
| --- | --- |
| `python -m pytest tests/test_repro_l95.py tests/test_experiment.py -q` | 6 passed |
| RED：把 `scaling_law.py` 临时还原为 HEAD 版本后跑 `-k scaling` | `test_scaling_sidecar_carries_seed_params_results_and_env` 失败：`FileNotFoundError ... scaling.meta.json`（旧实现只写 CSV）；同种子用例在旧代码也绿，属预期 |
| 还原 SHA256 | `0E1F77A8A3763B1F34A0961DE514A81302A78D3693736C60D0E70AEAF1ABCDCA` 前后一致 |
| `python -m pytest tests/ -q` | 172 passed，exit 0 |
| `python -m ruff check experiments/repro.py experiments/scaling_law.py tests/test_repro_l95.py` | All checks passed |
| `node scripts/check-docs-integrity.mjs` | 见交付时的门禁输出 |

## 5. 其余缺口 → 待办

- [ ] 统一评测入口：`python -m llm-lab.eval`（或 `torchgpt.main eval`）输出同一 schema，复用 `repro.write_result`。
- [ ] perplexity 结果落盘并带 `stride/block_size/max_blocks/device` 与模型 checkpoint 摘要（参数数、config）。
- [ ] baseline 对比：保存参考 JSON，新增 `--baseline` 比较并给出阈值失败。
- [ ] 多种子重复：`--repeats N` + 均值/标准差（或 pass@k），结果里记录每次 seed。
- [ ] 训练统计落盘（`minigrad.train`/`torchgpt.train` 的 stats 写 JSON，带 env 与 seed）。
- [ ] 数据指纹（语料 SHA256）写入结果，防止换语料不可见。

## 6. 纪律

未碰 `.local.keys`；未写真值；未做任何 git 操作。
