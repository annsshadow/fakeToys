# 多副本就绪矩阵与 SLO 守卫：可执行运维 SOP

- 日期：2026-12-18
- 脚本：`scripts/multi-instance-check.mjs`、`scripts/check-slo.mjs`
- 为什么有这份文档：两个脚本都没有任何 CI 调用（普查见 `docs/work/cross/audits/2026-12-18-001-gate-matrix-orphans.md`），因为它们要真实 PG + 双实例 / 真实压测结果。**保持不进 PR CI**，但需要的时候要能真的跑起来、看懂结果。
- 本文的命令都在本机实际执行过；跑不到的部分贴的是**真实报错原文**，并明确标注「未验证到这一步」。没有任何编造的输出。

## 0. 通用前置

- Node ≥ 18（实测 v24.20.0），Go 工具链（`multi-instance-check` 会 `go build`，实测 go1.26.3）。
- 在仓库根目录执行（脚本用 `import.meta.url` 找子项目，但 SLO 的参数是相对当前目录的路径）。
- 占位符：`<YOUR_PG_HOST>` / `<YOUR_PG_PORT>` / `<YOUR_PG_USER>` / `<YOUR_PG_PASSWORD>` / `<YOUR_DB>` / `<YOUR_REPO_ROOT>`。**不要把真实地址或口令写进文档或 shell 历史。**
- Windows PowerShell 注意：原生命令接 `| Select-Object -First N` 会提前终止管道，`$LASTEXITCODE` 可能拿不到。**先重定向到文件再读**，退出码才可靠：
  ```powershell
  node scripts/check-slo.mjs ... > "$env:TEMP\out.txt" 2>&1; $code=$LASTEXITCODE; Get-Content "$env:TEMP\out.txt"
  ```

---

## 1. `scripts/multi-instance-check.mjs`（多副本就绪矩阵）

### 它做什么

起两个真实 API 实例（同库、不同端口），实测六类进程内状态：①限流 ②缓存新鲜度 ③singleflight ④幂等键（PG）⑤看板/榜单（PG）⑥access 聚合。输出矩阵并给退出码。

### 输入（读源码确认）

| 来源 | 内容 | 默认值 |
|---|---|---|
| 参数 `--dsn` | PostgreSQL DSN | `postgres://postgres@127.0.0.1:5432/laiyipao?sslmode=disable` |
| 参数 `--port-a` / `--port-b` | 双实例端口 | 18090 / 18091 |
| 环境变量（脚本注入给子进程） | `DATABASE_URL=<dsn>`、`ADDR=:<port>`、`LOG_LEVEL=error`、`METRICS_ENABLED=true` | — |
| 文件系统 | `<tmp>/r87-multi/api.exe`（`go build ./cmd/api` 产物）、`a.log` / `b.log`（两个实例的 stderr） | `<TEMP>\r87-multi`（Windows） |

### 前置条件

1. 可连接的 PG，且 `<YOUR_DB>` 已 **migrate + seed**，含引导账号 `admin` / `admin12345`（脚本 `:111-114` 用它登录管理端）。
2. 一个**名为 `lyp-pg` 的容器**：脚本 `:78-83` 的 `psql()` 写死了 `docker exec lyp-pg psql -U postgres -d <db>`。没有这个容器，④⑤ 两项一定跑不了（这是脚本的限制，不在本任务里改）。
3. 18090 / 18091 端口空闲。
4. Go 能构建 `laiyipao/server/cmd/api`。

### 命令（可复制）

先确认 PG 容器与端口：

```powershell
docker ps -a --filter name=lyp-pg --format "{{.Names}} | {{.Status}} | {{.Ports}}"
```

本机实测输出（**没有 lyp-pg**，只有别的成员起的库）：

```text
（无输出：本机不存在名为 lyp-pg 的容器）
```

确认有可用 PG（任意容器/实例都行，只要 DSN 能连）：

```powershell
Test-NetConnection -ComputerName <YOUR_PG_HOST> -Port <YOUR_PG_PORT> -InformationLevel Quiet
```

本机对 `127.0.0.1:5432` 实测输出：`True`（端口有 PG 在听，但见下方认证失败）。

跑矩阵：

```powershell
cd <YOUR_REPO_ROOT>
node scripts/multi-instance-check.mjs --dsn "postgres://<YOUR_PG_USER>:<YOUR_PG_PASSWORD>@<YOUR_PG_HOST>:<YOUR_PG_PORT>/<YOUR_DB>?sslmode=disable"
```

自定义端口（被占用时）：

```powershell
node scripts/multi-instance-check.mjs --dsn "<YOUR_DSN>" --port-a 28090 --port-b 28091
```

本机实测（`--dsn "postgres://postgres@127.0.0.1:5432/laiyipao?sslmode=disable" --port-a 28090 --port-b 28091`）：`EXIT=2`、61.8s、输出同为 `构建 api …` + `Error: A 启动超时`（端口参数被正确接受，失败原因仍是 PG 不可用）。

### 本次实测输出（真实）

命令：`node scripts/multi-instance-check.mjs`（默认 DSN，本机 5432 上有别人的 PG）

```text
构建 api …
Error: A 启动超时
    at waitReady (file:///D:/WORKSPACE/fakeToys/scripts/multi-instance-check.mjs:73:44)
    at process.processTicksAndRejections (node:internal/process/task_queues:104:5)
    at async main (file:///D:/WORKSPACE/fakeToys/scripts/multi-instance-check.mjs:107:5)
EXIT=2 ELAPSED=62.6s
```

**本机无可用 PG 实例（对应该 DSN），未验证到六项矩阵。** 顶层错误只有「A 启动超时」，真正原因在子进程日志里：

```powershell
Get-Content "$env:TEMP\r87-multi\a.log"
```

真实日志原文：

```text
FATAL: 连接数据库: ping database: failed to connect to `user=postgres database=laiyipao`: 127.0.0.1:5432 (127.0.0.1): failed SASL auth: FATAL: password authentication failed for user "postgres" (SQLSTATE 28P01)
```

`b.log` 同样内容（两个实例同因失败）。

### 期望输出形态

源码 `record()`（`:50-53`）每条固定四行，矩阵标题见 `:202-203`：

```text
✓ ④ 幂等键（PG 表）
    单实例: 重放同响应
    双实例: B replay=true 字节同=true 余额=2100
    判定: 多副本就绪（天然共享）（无（若 FAIL 则资金级事故，必须单实例））
...
================ 就绪矩阵 ================
┌─────────┬──────────────────────────────┬────────┐
│ 项      │ 判定                          │ 严重度  │
...
就绪矩阵全绿：④⑤为共享正确性（硬约束）；①②③⑥为标定项（部署时按注释处理）。
部署约束：单实例为默认；多副本时 ① RATE_LIMIT_SCALE=1/N，⑥ metrics 用 sum() 聚合。
```

（以上是根据源码格式推导的形态，**不是**本机实测的成功输出。）

### 退出码语义

| 退出码 | 含义 |
|---|---|
| 0 | 矩阵全绿（④⑤ 共享正确性通过；①②③⑥ 是标定项） |
| 1 | 矩阵里有 `FAIL` 项（`:204-207`），表示当前形态必须单实例 |
| 2 | 脚本自身崩了/实例起不来（`main().catch` `:216`）——通常先看 `a.log`/`b.log` |

### 失败判读

- `Error: A 启动超时` / `B 启动超时` → 实例 60s 内没就绪。读 `<TEMP>\r87-multi\a.log`：DSN 错、库不存在、未 migrate、端口被占都会在这里。
- ④ 幂等键 FAIL → 资金级问题，**必须单实例**部署。
- ⑤ 看板不一致 → 检查是否同一个库。
- ① 不是 FAIL：双实例合计额度翻倍是预期，解法是 `RATE_LIMIT_SCALE=1/N`。

### 常见坑

1. **`docker exec lyp-pg` 是硬编码的**。没有同名容器时，即使 PG 可用，④⑤ 也会在 psql 处失败。要用的话起一个名为 `lyp-pg` 的容器，或者接受这两项跑不了。
2. 默认 DSN 不带口令，且指向 5432 的 `laiyipao` 库；本机常被别的任务的 PG 占用该端口。
3. 需要 `admin/admin12345` 引导账号；没 seed 时登录失败（`:114`）。
4. 会在库里**写入**用户、钱包、公告和授权记录（`:160-170`，账号名带 `r87mi_` 前缀），别指向共享的重要库。
5. 首次 `go build` 慢；之后复用 `<TEMP>\r87-multi\api.exe`。
6. 结束时脚本会 kill 两个子进程（`:103-104`），异常退出也一样；若手工中断，检查 18090/18091 是否残留。

---

## 2. `scripts/check-slo.mjs`（玩家主链路 SLO 守卫）

### 它做什么

把一次 `cmd/playertest -json` 的实测结果与入库基线 `laiyipao/server/scripts/slo_baseline.json` 逐路径对比，三条判据：预算线（p95 > budget）、漂移线（p95 > 基线 ×1.2）、错误率（err_rate > 0）以及「基线表里没有这条路径」。

### 输入（读源码确认）

| 来源 | 内容 |
|---|---|
| 位置参数 1 | `baseline.json`（入库基线：`{ meta, paths: { "<path>": { budget_ms, p50_ms, p95_ms, p99_ms, qps } } }`） |
| 位置参数 2 | playertest 结果 JSON：**数组**，每项 `{ label, budget_ms, p50_ms, p95_ms, p99_ms, qps, err_rate }` |
| `--update` | 用本次结果刷新基线（逐路径打印新旧差；>+5% 需要 `--force`） |
| `--force` | 配合 `--update` |

压测数据来源：`cmd/playertest`，需要 **1M 仿真库（perf_seed.sql）+ API 以 `RATE_LIMIT_SCALE=100` 启动**（见脚本头 `:29`）。这一步本机做不了（需要 1M 仿真库与运行中的 API），所以下面用**由基线派生的合成探针 JSON** 验证脚本的三条分支，并明确标注那是合成输入、不是真实压测。

### 前置条件

- Node ≥ 18。
- 仓库里的基线文件：`laiyipao/server/scripts/slo_baseline.json`。
- 真实的 `playertest` 结果 JSON（或临时探针文件）。

### 命令与本次实测（全部真实执行）

**1) 无参数 → 用法错误**

```powershell
node scripts/check-slo.mjs
```

```text
用法: node scripts/check-slo.mjs [--update] [--force] <baseline.json> <playertest-result.json>
EXIT=2
```

**2) 结果文件不存在 → 未捕获异常**

```powershell
node scripts/check-slo.mjs laiyipao/server/scripts/slo_baseline.json "$env:TEMP\slo-sop-probe\no-such.json"
```

```text
node:fs:484
    return binding.readFileUtf8(path, stringToFlags(options.flag));
                   ^
Error: ENOENT: no such file or directory, open '...\slo-sop-probe\no-such.json'
    at readFileSync (node:fs:484:20)
    at file:///D:/WORKSPACE/fakeToys/scripts/check-slo.mjs:45:28
EXIT=1
```

**3) 对照：结果与基线一致 → 全绿**

先由基线生成探针（合成输入，不是压测）：

```powershell
@'
const fs = require('fs'), path = require('path')
const dir = process.argv[2]
const base = JSON.parse(fs.readFileSync('laiyipao/server/scripts/slo_baseline.json', 'utf8'))
const rows = Object.entries(base.paths).map(([label, v]) => ({
  label, budget_ms: v.budget_ms, p50_ms: v.p50_ms, p95_ms: v.p95_ms, p99_ms: v.p99_ms, qps: v.qps, err_rate: 0,
}))
fs.writeFileSync(path.join(dir, 'result-ok.json'), JSON.stringify(rows, null, 2))
fs.writeFileSync(path.join(dir, 'result-drift.json'), JSON.stringify(rows.map((r, i) => i === 0 ? { ...r, p95_ms: r.p95_ms * 1.3 } : r), null, 2))
fs.copyFileSync('laiyipao/server/scripts/slo_baseline.json', path.join(dir, 'baseline-copy.json'))
'@ | node - "$env:TEMP\slo-sop-probe"
```

```powershell
node scripts/check-slo.mjs laiyipao/server/scripts/slo_baseline.json "$env:TEMP\slo-sop-probe\result-ok.json"
```

真实输出（节选，共 8 条）：

```text
ok   /auth/guest          p50=30.00 p95=35.43ms (预算 500ms / 基线 35.43ms，×1.00) qps=659.3
ok   /auth/login          p50=74.75 p95=81.27ms (预算 400ms / 基线 81.27ms，×1.00) qps=266.7
...
SLO 守卫：全部路径在预算内且漂移 ≤20%。
EXIT=0
```

**4) 注入漂移（第一条 p95 ×1.3）→ 必须红**

```powershell
node scripts/check-slo.mjs laiyipao/server/scripts/slo_baseline.json "$env:TEMP\slo-sop-probe\result-drift.json"
```

```text
FAIL /auth/guest: p95 46.06ms vs 基线 35.43ms（×1.30，劣化 >20%）
...
SLO 守卫：有路径不达标 —— 按 R82 规则，这必须成为下一轮的复核/优化目标。
EXIT=1
```

**5) `--update` 想把 +30% 的劣化刷进基线 → 拒绝**

在**临时副本**上跑，绝不改仓库基线：

```powershell
node scripts/check-slo.mjs --update "$env:TEMP\slo-sop-probe\baseline-copy.json" "$env:TEMP\slo-sop-probe\result-drift.json"
```

```text
/auth/guest          p95 35.43 → 46.06ms (+30.0%)
...
有路径 p95 上涨 >5% —— 这会把劣化后的数字写进基线、拆掉守卫。
确认这次上涨是「有意变更」再加 --force；否则先去归因，别刷基线。
EXIT=2
```

### 退出码语义

| 退出码 | 含义 |
|---|---|
| 0 | 全部路径在预算内、漂移 ≤20%、无错误率、路径都在基线表 |
| 1 | 有 FAIL（超预算 / 漂移 >20% / err_rate>0 / 基线缺该路径），或输入文件读不到（未捕获异常） |
| 2 | 用法错误（参数个数不对），或 `--update` 遇到 >+5% 上涨但没给 `--force` |

### 失败判读

- `超预算` → SLO 超标，立即归因。
- `劣化 >20%` → 下一轮必须复核/优化，不要直接刷基线。
- `err_rate=...（样本被错误污染）` → 延迟数字不可信，先修错误。
- `基线表里没有这条路径` → 新路径未登记，用 `--update` 登记（先确认数值合理）。
- `ENOENT` → 路径写错或 playertest 没产出结果。

### 常见坑

1. **不要为了让门禁变绿而 `--update --force`**：脚本就是为拦这件事设计的。
2. 结果 JSON 必须是**数组**，字段名必须是 `label` / `p95_ms` / `err_rate` 等；playertest 的 `-json` 输出才符合。
3. 基线测量需要 1M 仿真库 + `RATE_LIMIT_SCALE=100` 的 API，普通本地库的数字没有可比性。
4. PowerShell 管道里 `| Select-Object -First N` 会提前杀掉进程、丢退出码；用重定向到文件再读。

---

## 3. 登记表现状（`scripts/ci-workflow-gate.py` 的 `UNWIRED_CHECKS`）

`UNWIRED_CHECKS` 是给 **check-warnings 的 CHECKS id** 用的登记表，只接受 CHECKS 里存在的 id：多一条会触发「登记表腐烂」判据（`orphan_check()` 的 `已不在 CHECKS`），少理由也会红。`multi-instance-check.mjs` / `check-slo.mjs` 不是 CHECKS id，**不能**作为条目加进去（加了 gate 必红）。

因此本轮的登记方式是：在 `UNWIRED_CHECKS` 旁加注释，写明这两个脚本级孤儿不接线的理由并指向本文档；登记表本身保持原样（其腐尸/空理由自检仍由 `--self-test` 覆盖）。

## 4. 限制（如实记录）

- 六项矩阵**没有跑通**：本机没有名为 `lyp-pg` 的容器，默认 DSN 也连不上（贴了真实错误原文）。
- SLO 的**真实压测数据**本机产生不了（需 1M 仿真库 + API）；已验证的是脚本对基线/结果 JSON 的三条判据分支，用的是**合成探针输入**，不是真实测量值。

---

## 5. CI dispatch 怎么跑

两个脚本现在有一个手动入口：`.github/workflows/warnings-gate.yml` 的 `workflow_dispatch` 与 `ops-checks` job（P0-3）。

### 为什么放在 warnings-gate 而不是新建 workflow

- `warnings-gate` 已经是「跨子项目、非 paths 过滤也能常驻」的门禁载体，运维专轨与它共用同一套 gate 分类；`scripts/workflow-gate-contract.yml` 已支持 `optional`（dispatch-only）分类，不需要新造一套契约。
- 新建 workflow 还要再养一个 gate job 与一份 contract，收益为零；而 PR/push 行为完全不变（`ops-checks` 带 `if: github.event_name == 'workflow_dispatch'`）。

### 输入项（与 workflow 的 `inputs` 逐项同名）

| input | 用途 | 默认 |
|---|---|---|
| `ops_check` | 跑哪个：`slo` / `multi-instance` / `both` | `slo` |
| `pg_host` / `pg_port` / `pg_user` / `pg_database` | 拼 DSN 用的连接参数（运行时输入，不入库） | `127.0.0.1` / `5432` / `postgres` / `laiyipao` |
| `port_a` / `port_b` | 多实例矩阵的两个 API 端口 | `18090` / `18091` |
| `slo_baseline` | 入库基线路径 | `laiyipao/server/scripts/slo_baseline.json` |
| `slo_result` | `cmd/playertest -json` 的结果文件（`slo` 必填） | 空 |
| `slo_update` / `slo_force` | 是否刷新基线 / 是否确认 >+5% 的上涨 | `false` |

口令不进 inputs：用仓库 secret **`OPS_PG_PASSWORD`**（Settings → Secrets and variables → Actions）。job 内拼出 DSN 后立刻 `::add-mask::`，不会出现在日志里。

### 触发命令

```bash
# 只跑 SLO 守卫（需要先有一份 playertest 结果文件）
gh workflow run warnings-gate.yml \
  -f ops_check=slo \
  -f pg_host=<YOUR_PG_HOST> -f pg_port=<YOUR_PG_PORT> \
  -f pg_user=<YOUR_PG_USER> -f pg_database=<YOUR_DB> \
  -f slo_result=<PATH_TO_PLAYERTEST_JSON>

# 只跑多副本就绪矩阵（自定端口）
gh workflow run warnings-gate.yml -f ops_check=multi-instance -f port_a=28090 -f port_b=28091
```

也可以走 Actions 页面：`warnings-gate` → Run workflow → 填表单。

### job 内实际执行的命令（与脚本 argv 契约逐字对应）

多实例（`scripts/multi-instance-check.mjs:16` 的用法是 `[--dsn …] [--port-a N] [--port-b N]`）：

```bash
node scripts/multi-instance-check.mjs --dsn "$PG_DSN" --port-a "<port_a>" --port-b "<port_b>"
```

SLO（`scripts/check-slo.mjs:34-41`：`args[0] === '--update'` 判 update、`--force` 任意位置、位置参数过滤后必须恰好 2 个）：

```bash
node scripts/check-slo.mjs [--update] [--force] "<slo_baseline>" "<slo_result>"
```

⚠️ 参数顺序有讲究：`--update` 必须在**第一个**（`doUpdate = args[0] === '--update'`）。顺序错了**不会报错**，而是静默不执行 update、只做一次普通检查（实测 `--force --update <baseline> <result>` → exit 0 且基线未变）——这种「看起来跑了、其实没跑」比用法错误更难发现。workflow 里按 `--update` → `--force` → 位置参数 的顺序拼。

### 失败可见

脚本非 0 退出直接让 `ops-checks` job 红（没有任何 `|| true`），gate 会把 failure 判成红。`both` 模式下第一步失败会停下，不会继续跑第二步（GitHub 默认行为）。

### CI 上仍有的限制（不是本入口能解决的）

- `multi-instance-check.mjs` 的 ④⑤ 两项硬编码 `docker exec lyp-pg`（`scripts/multi-instance-check.mjs:80`）：hosted runner 上要么没有这个容器（两项跑不了），要么自己先 `docker run --name lyp-pg …`。本入口不自带 PG 容器，连接参数由 inputs 给出。
- SLO 需要真实压测结果（1M 仿真库 + `RATE_LIMIT_SCALE=100` 的 API，见脚本头 `:29`）；CI 只负责在拿到结果文件后跑判据。

### 本机等价命令（未实跑 dispatch，只能本地等价验证）

```powershell
# 多实例矩阵（需要一个可连的 PG）
node scripts/multi-instance-check.mjs --dsn "postgres://<YOUR_PG_USER>:<YOUR_PG_PASSWORD>@<YOUR_PG_HOST>:<YOUR_PG_PORT>/<YOUR_DB>?sslmode=disable" --port-a 18090 --port-b 18091

# SLO 守卫（需要 playertest 结果 JSON）
node scripts/check-slo.mjs laiyipao/server/scripts/slo_baseline.json "<PLAYERTEST_RESULT_JSON>"
```

**未实跑说明**：本次没有触发真实 dispatch（需要远端 Actions 与仓库 secret），也没有跑通多实例矩阵（本机无 `lyp-pg` 容器，见 §1/§4）。workflow 里的 argv 已按上面的脚本源码契约逐项核对。


