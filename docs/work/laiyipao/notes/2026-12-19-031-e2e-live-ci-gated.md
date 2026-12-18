# 2026-12-19 t433 — laiyipao e2e-live 进 CI：gated job + Linux 可运行性核对

## 结论

e2e-live（真实服务端 + 真实 PostgreSQL 的 17 步端到端验收，脚本 `laiyipao/scripts/e2e.ps1`）已作为**独立、可选的** GitHub Actions 工作流落地：`.github/workflows/laiyipao-e2e-live.yml`。触发仅 `workflow_dispatch` + 每日定时（16:00 UTC），**不进 PR 必跑**，也不并入 `laiyipao-ci.yml` 的 required gate。

脚本完成了 S 级最小跨平台移植（仅路径变量），使其可在 ubuntu-24.04 上直接运行；移植经 Linux 容器实测 + 本机 Windows 全量回归双重验证。

## 1. 现有 CI 核对（避免重复）

`.github/workflows/` 共 12 个 yml（本任务后 13 个）。逐一确认：
- `laiyipao-ci.yml`（485 行）—— required gate（name `laiyipao CI gate`），三端 job 按 `changes` 输出 gated。**没有任何 e2e-live / 端到端 job**。
- 唯一可参考的 e2e-live 范本是 `oa4rust-web.yml:127`（`if: github.event_name == 'workflow_dispatch'`、ubuntu-24.04、timeout 45、gate 里 `OPTIONAL_JSON='["e2e-live"]'`）——即 dispatch-only、失败不进 required。
- 结论：laiyipao 侧确实没有 e2e-live CI，新增独立 workflow 不与任何现有 job 重复。

## 2. 为什么独立 workflow 而不是并入 laiyipao-ci.yml

`laiyipao-ci.yml` 文件头写明一条铁律：它是 required status check，GitHub 按分支无条件判定；任何带 `paths` 或把 dispatch-only job 塞进 gate `needs` 的改动，都会让只改其它子项目的 PR 卡在 `Expected — waiting for status` 而**永远无法合并**。e2e-live 是 dispatch/nightly 性质（~3 分钟 + 起真库真服务端），不应卡每个 PR。因此：
- 新建独立文件，触发只有 `workflow_dispatch` + `schedule`，无 `pull_request`。
- 不碰 `laiyipao-ci.yml` 的 gate job；本 job 失败只体现在自身工作流，不影响任何 required check。

## 3. e2e.ps1 在 Linux 上的可运行性核对（逐点）

原脚本有三处 Windows 假设，逐点核对 + 实测：

| 风险点 | 原写法 | 实测结果（Linux pwsh 容器） | 处置 |
| --- | --- | --- | --- |
| `$env:TEMP` | `"$env:TEMP\lyp-server.exe"` | Linux 上 `$env:TEMP` 为**空**，`Join-Path $env:TEMP` 直接报 null 参数错 | 改用 `[System.IO.Path]::GetTempPath()`（Win→`…\Temp\`，Linux→`/tmp/`） |
| Windows 反斜杠路径 | 字符串内 `\` 拼路径 | Linux 上 `"$env:TEMP\lyp-server.exe"` 变成坏路径 `\lyp-server.exe` | 全部改用 `Join-Path`，不手写分隔符 |
| `Start-Process` 重定向 | `-FilePath` + `-RedirectStandard*` | Linux 实测可用：`Start-Process /bin/sh -RedirectStandardOutput/-RedirectStandardError -Wait` exit=0 | 无需改；**这属于非放宽断言** |

实测环境：`mcr.microsoft.com/powershell:latest` 容器（local，无 `pwsh` 镜像时从 mcr 拉取）。关键输出：
```
OS=Unix; TEMP=[]; TMPDIR=[]
Join-Path $env:TEMP → Cannot bind argument to parameter 'Path' because it is null
[System.IO.Path]::GetTempPath() = /tmp/
Start-Process(/bin/sh, Redirect*, -Wait) → exit=0
```
另实测：Linux 上文件名带 `.exe` 后缀不影响执行（`Copy-Item /bin/echo $serverBin` 后直接调用成功）——故 `lyp-server.exe` 这个名字保留无害。

### 移植内容（仅路径，4 处）

`laiyipao/scripts/e2e.ps1`（line 37-44 新增，line 87/96-97/104 改）：
```powershell
$tmpDir   = [System.IO.Path]::GetTempPath()
$serverBin = Join-Path $tmpDir 'lyp-server.exe'
$apiOut   = Join-Path $tmpDir 'lyp-api.out'
$apiErr   = Join-Path $tmpDir 'lyp-api.err'
```
- `go build -o "$env:TEMP\lyp-server.exe"` → `go build -o $serverBin`
- `Start-Process -FilePath $serverBin -RedirectStandardOutput $apiOut -RedirectStandardError $apiErr`
- 错误分支 `Get-Content "$env:TEMP\lyp-api.err"` → `Get-Content $apiErr`

**未触碰任何断言、HTTP 判据、退出码语义**——移植的是路径可移植性，不是放宽验收。移植后 grep 复核：剩余 `Invoke-RestMethod`/`Start-Process`/`Stop-Process`/`Push-Location` 均为 PowerShell 跨平台 cmdlet，无遗留 Windows 专有路径。

### 双重验证

1. **Linux 容器实测**（路径解析 + .exe 后缀 + Start-Process 重定向）：
```
serverBin=[/tmp/lyp-server.exe]
apiOut=[/tmp/lyp-api.out]
SPAWN_EXIT=0 OUT=[]
BIN_OUT=binary-with-exe-suffix-runs
PROBE_DONE
```
2. **本机 Windows 全量回归**（移植后跑完整 17 步）：一次性 PG 容器 `lyp-t433-pg` @55443 + psql shim，跑 `pwsh -File scripts/e2e.ps1`：
```
=== 0. 重建数据库 === ... === 17. 未认证访问必须被拒 ===
===== 端到端验收全部通过 =====
=== E2E_EXIT=0 ===
```
17/17 步全绿，exit 0，证明移植未破坏 Windows 原行为。

## 4. workflow 设计要点

`.github/workflows/laiyipao-e2e-live.yml`：
- **触发**：`workflow_dispatch` + `schedule`（cron `0 16 * * *` = 次日 00:00 北京时间）。无 `pull_request`。
- **service**：`postgres@sha256:38fc304...`（postgres:16-alpine，pin digest），`POSTGRES_HOST_AUTH_METHOD=trust`，`ports: [5432/tcp]` 随机宿主端口 → 经 `job.services.postgres.ports[5432]` 传给脚本的 `PGPORT`（避免抢固定端口）。health-cmd `pg_isready`。
- **runner 工具**：ubuntu-24.04 自带 pwsh 与 psql（runner-images 预装，已 web 核实）；仍显式 `apt-get install postgresql-client` 求确定性（幂等），并 `pwsh --version` 打印佐证。
- **Go**：`setup-go` + `go-version-file: laiyipao/server/go.mod`。
- **执行**：`working-directory: laiyipao`，`pwsh -NoProfile -File scripts/e2e.ps1`，env `PGPORT`/`PGUSER=postgres`。脚本自己 DROP/CREATE 库、seed、build、启动、断言、Stop-Process 清理。
- **动作 pin 到 commit SHA**（全仓约定）：checkout `11bd719…`、setup-go `4469467…`。
- **timeout 15 分钟**（本机实测脚本 ~几十秒，留足余量）。

## 5. 门禁输出

| 门禁 | 结果 |
| --- | --- |
| YAML 语法（python yaml.safe_load） | `YAML OK`；on keys = `[workflow_dispatch, schedule]`；has pull_request = False |
| `node scripts/check-docs-integrity.mjs` | `EXIT=0`（失效 0；首次因流水线计数 12→13 失败，同步 README.md:320 后通过） |
| Linux 容器路径实测 | `PROBE_DONE`，SPAWN_EXIT=0 |
| 本机 Windows 全量 17 步 | `E2E_EXIT=0`，17/17 绿 |

### 连带修改

- `README.md:320`：`12 条 CI 流水线` → `13 条 CI 流水线`（新增 workflow 的直接后果；check-docs-integrity 从实际 workflow 数算期望值，不同步即失败）。

## 6. 边界与未做

- 未碰 `.local.keys` / 任何真值。
- 未 `git add` / `commit` / `push`。
- 未改 `laiyipao-ci.yml`（required gate 保持原样）。
- 未在本任务里让 CI 真正跑一次（无远端推送）；Linux 可运行性由容器内实测 + 本机全量回归 + 工具版本核对三重证明。若要 CI 首跑验证，需 captain 推送后手动 `workflow_dispatch`。
