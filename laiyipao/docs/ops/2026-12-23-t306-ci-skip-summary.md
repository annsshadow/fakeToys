# t306 laiyipao CI 显式呈现守卫 SKIP

## 目标

让 `t.Skip`（"没执行"）在 CI 上可见、且不被当成"通过"：laiyipao 的 Go 测试步骤输出
JSON 事件流落盘，并在 Coverage gate 之前把 skip 事件汇总进 job summary。

## 依据

- t290/t293 收口链：secrets 守卫在 CI（没有 `laiyipao/deploy/.local.keys`）上会
  `t.Skipf`，而 `go test` **默认不打印**被 Skip 的用例，日志里只有一行 `ok`。
- 队长授权本任务修改仓库根 `.github/workflows/laiyipao-ci.yml`（仅此工作流 + 台账）。
- 该工作流的 server job 之前是 `go test ./... -p 1 ...`，没有任何 skip 汇总。

## 改动

只改了 `.github/workflows/laiyipao-ci.yml`（仓库根）：

- `:143-164` `Test (with coverage)` 步骤的 `run` 从单行命令改为
  ```bash
  set -o pipefail
  go test -json ./... -p 1 -count=1 -timeout 1200s -coverprofile=coverage.out -covermode=atomic 2>&1 | tee go-test.jsonl
  ```
  `-json` 输出测试事件；`tee` 同时保留日志与 `go-test.jsonl`；`set -o pipefail`
  保证判据是 `go test` 的退出码而不是 `tee` 的（否则测试失败会被管道吞掉）。
  参数（`-p 1`、`-timeout 1200s`、覆盖率 profile、`TEST_DATABASE_URL`）全部原样保留。
- `:165-188` 新增 `Summarize skipped tests` 步骤（`if: always()`，在 Coverage gate `:189` 之前）：
  - 没有 `go-test.jsonl`（测试步骤没跑）→ 写「没有 go-test.jsonl：测试步骤没有产出结果（不是「无 SKIP」）」；
  - 否则用内嵌 `python3` 逐行解析 JSON，筛 `Action == "skip"` 且有 `Test` 的事件，
    输出 `- <Package> <Test>`，末尾写「共 N 条 SKIP（没执行 ≠ 通过）」；
  - 没有任何 skip 事件时写「无 SKIP」。
  - 目标文件是 `$GITHUB_STEP_SUMMARY`（本地/缺省时退到 `/dev/stdout`）。
  - 不打印测试输出内容，只打印包名与用例名。

## 验证

- YAML 可解析：`python -c "import yaml; yaml.safe_load(open('.github/workflows/laiyipao-ci.yml'))"`
  → 通过；解析后的 server job 步骤顺序为 `… Test (with coverage), Summarize skipped tests, Coverage gate …`。
- 解析后的脚本核对：`Test` 步骤的 `run` 恰好两行（`set -o pipefail` + 上面的 `go test` 命令）；
  summary 步骤里 heredoc 终止符 `PY` 在 YAML 折叠后位于第 0 列（否则 shell 的 heredoc 不结束）。
- summary 逻辑本地实测（用从 YAML 里解析出的同一段 Python 跑样例 JSONL）：
  - 含 2 条 skip + 1 条 pass + 1 行非 JSON → 输出两行 `- <包> <用例>` 与「共 2 条 SKIP」；
  - 只有 pass、或空文件 → 输出「无 SKIP」。
- 验证边界（如实声明）：本机没有 Git Bash（`bash` 只有 WSL 存根且 WSL 未配置好），
  所以 `set -o pipefail` / heredoc 的 shell 行为只做了静态核对；GitHub Actions 也无法本地真跑。
  真正的端到端确认要等下一次 CI 运行（server job 日志 + job summary 页）。

## 遗留风险

- CI 尚未在真实 runner 上跑过：若 `python3`/heredoc 在 runner shell 下有问题，会在 summary 步骤暴露
  （步骤是 `if: always()` 且 `set -euo pipefail`，出错会使 job 红，而不是静默丢失汇总）。
- `go test -json` 的事件流包含所有输出，`go-test.jsonl` 体积与普通日志相当；未上传 artifact，随 job 结束丢弃。
- 其它子项目的工作流（oa4rust / augmentor / ai-platform 等）未动；同样的 skip 汇总若需要，应各自授权。
- 本卡片之外的守卫改进（高熵规则只认已知前缀、cfg(test) 区段启发式）不在本任务范围。
