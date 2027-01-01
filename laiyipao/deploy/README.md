# 来一炮 · 测试环境部署手册（laiyipao）

> 参考 `businessMatchingPlatformSvr` 的 `.bat`/`.ps1` 模式，把「后端 + 运营后台(admin) + 小程序 H5(miniapp)」三端部署到测试服务器。
> 本目录下的 `.local.keys`、`bin/`、`remote-config.env` 已被 `.gitignore` 拦截，**不含任何密钥**，可放心提交本目录下的 `.conf`/`.service`/`README.md`。

## 0. 占位符说明（开源仓库脱敏）

本文件里的 <YOUR_TEST_DOMAIN> 是占位符。真实测试域名（本团队实际值）保存在**不入库**的 laiyipao/deploy/.local.keys 的 DOMAIN 行。
部署前：DOMAIN=，再把文件里（及构建命令里）的占位符替换为该值。
仓库里**不含**任何真实域名 / IP / 口令。

## 1. 三端部署地址与账号

| 端 | 访问地址 | 账号 / 密码 |
|---|---|---|
| 运营后台 (admin) | `http://<YOUR_TEST_DOMAIN>/laiyipao-admin/` | `admin` / 见本地 `.local.keys` 的 `ADMIN_PASS` 行（不入库） |
| 小程序 H5 (miniapp) | `http://<YOUR_TEST_DOMAIN>/laiyipao-h5/` | 游客进入，无需账号 |
| 后端 API | `https://<YOUR_TEST_DOMAIN>/laiyipao-api/` | — |

- 后端 systemd 服务名：`laiyipao.service`（监听 `0.0.0.0:9020`）
- nginx location 片段：`/etc/nginx/conf.d/laiyipao/10-test.conf`（挂进 `home.conf` 的测试域名 server 块（`server_name` 含 <YOUR_TEST_DOMAIN>）；**禁止挂进 `ccy.conf`**，其 HTTPS 白名单校验会阻断 `/laiyipao-api/` 请求，与 `deploy/nginx/laiyipao-test.conf` 注释一致）
- 远端产物目录：`/usr/local/laiyipao/{bin,admin,h5,etc,logs}`
- 数据库：PostgreSQL `laiyipao`（专用账号 `laiyipao_app`，口令在远端 `config.env` 与本地 `.local.keys`，均不入库）

## 2. 密钥与本地覆盖（不入库）

`deploy/.gitignore` 拦截：

| 文件 | 内容 |
|---|---|
| `.local.keys` | `JWT_SECRET` / `ADMIN_PASS` / `DB_DSN`（含数据库口令） |
| `bin/` | 交叉编译的二进制 |
| `remote-config.env` | 上传到服务器的 `config.env` 副本（含数据库口令） |

远端 `/usr/local/laiyipao/etc/config.env`（`chmod 600`）含 `DATABASE_URL`、`JWT_SECRET`、`BOOTSTRAP_ADMIN_PASS`，只存在于服务器，不进仓库。

## 3. 复现部署的步骤（密钥从本地 `.local.keys` 读取，不在本文件里）

```powershell
# 1) 编译后端（Linux amd64，CGO 关闭）
cd laiyipao/server
$env:CGO_ENABLED="0"; $env:GOOS="linux"; $env:GOARCH="amd64"
go build -ldflags "-s -w" -o ..\deploy\bin\lyp-server-amd64 .\cmd\api
go build -ldflags "-s -w" -o ..\deploy\bin\lyp-migrate .\cmd\migrate
go build -ldflags "-s -w" -o ..\deploy\bin\lyp-seed    .\cmd\seed

# 2) 编译前端（烘焙 API 地址）
$env:VITE_API_BASE="https://<YOUR_TEST_DOMAIN>/laiyipao-api/api/v1"
cd ..\admin   ; npm run build:only
cd ..\miniapp ; npm run build:h5

# 3) 上传 + 安装（scp 序列见 git 历史）
#    - scp 二进制 → /usr/local/laiyipao/bin/
#    - scp admin/dist → /usr/local/laiyipao/admin
#    - scp miniapp/dist/build/h5 → /usr/local/laiyipao/h5
#    - scp deploy/systemd/laiyipao.service → /etc/systemd/system/
#    - scp deploy/nginx/laiyipao-test.conf → /etc/nginx/conf.d/laiyipao/10-test.conf
#    - home.conf 的 server 块里加 include /etc/nginx/conf.d/laiyipao/*.conf;
#      （不要挂进 ccy.conf：其 HTTPS 白名单校验会阻断 /laiyipao-api/ 请求）
# 4) systemctl restart laiyipao && nginx -t && systemctl reload nginx
```

## 4. 回滚

```bash
# 后端
systemctl stop laiyipao
mv /usr/local/laiyipao/bin/lyp-server-amd64{,.old} && systemctl start laiyipao
# 前端
mv /usr/local/laiyipao/admin{,.old}   # 或 h5
# nginx
mv /etc/nginx/conf.d/laiyipao/10-test.conf{,.bak} && systemctl reload nginx
# 数据库
psql -d laiyipao -f <备份>   # 见 docs/laiyipao/OPERATIONS.md §6
```

## 5. 安全备注

- `APP_ENV=prod`：远端 `config.env` 已显式覆盖 `JWT_SECRET` 与 `BOOTSTRAP_ADMIN_PASS`，`config.go` 的 prod 守卫不再 panic。
- `JWT_SECRET`（64 字节随机）与 `ADMIN_PASS` 存放在本地 `laiyipao/deploy/.local.keys`，已被 `.gitignore` 拦截，**不进仓库**。
- 数据库口令（`laiyipao_app` 用户）只存在于远端 `config.env`（600 权限）与本地 `.local.keys` 的 `DB_DSN` 行，**不进仓库**。
- 查看具体口令：服务器上 `cat /usr/local/laiyipao/etc/config.env`（600），或本地读 `laiyipao/deploy/.local.keys`。

## 6. 激活清单（C18 准备件：默认全部关闭）

> 触发条件：DAU 上千或需要滚动发布。触发前保持现状，本节只写「到点按哪个按钮、怎么验证、怎么回退」。
> 本清单**不改变任何默认值**；所有值均为占位符，真值由部署环境注入，仓库内不写真实主机/域名/凭据。
> 启用纪律：一次只开一个开关，先在测试环境验证，记录改动行，并准备好回退命令再重启。

| 项目 | 默认 | 何时启用 | 验证 | 回退 |
|---|---|---|---|---|
| `SINGLE_INSTANCE_LOCK` | 未设置（不放锁） | 多实例 / 滚动发布之前 | 第二个实例被拒绝启动 | 删除该行并重启 |
| `METRICS_ENABLED` | `false` | 需要指标观测时 | `curl` `/metrics` 有输出 | 设回 `false` 或删除并重启 |
| SLO 守卫 `check-slo.mjs` | 手动运行 | 性能相关改动后 / 发布前 | 全部路径 `PASS`，exit 0 | `git restore` 基线文件（跑过 `--update` 后） |
| CD dry-run `cd-dry-run.mjs` | 手动运行 | 每次发布上传前 | 7/7 PASS，exit 0 | 只读检查，无需回退 |
| 告警判据 `cmd/alertcheck` | 手动运行 | 有真实观测样本、要判断是否告警时 | 输出 `ok/breach/insufficient_data`，exit 0/1/2 | 只读评估，无需回退 |

### 6.1 `SINGLE_INSTANCE_LOCK`（单实例启动守卫）

- **何时**：准备多实例或滚动发布之前（新旧实例会重叠）。单实例部署不需要它。
- **怎么启用**：在远端 `<YOUR_APP_DIR>/etc/config.env`（`chmod 600`）增加一行，然后重启服务：
  ```bash
  SINGLE_INSTANCE_LOCK=<YOUR_LOCK_PATH>   # 必须是绝对路径，如 /var/lock/<YOUR_SERVICE_NAME>.lock
  ```
- **怎么验证**：
  1. 正常启动一次，`/healthz`、`/readyz` 均正常；
  2. 在同一台机上再启动一个实例，应立即失败并打印「单实例守卫拒绝启动」，不会双实例并存；
  3. 杀掉第二个实例，第一个实例不受影响。
  4. 该守卫只在 Linux 部署目标上真正加锁；开发机的 Windows 实现会明确报「不支持」，不要在那里验证。
- **怎么回退**：从 `config.env` 删除该行 → `systemctl restart <YOUR_SERVICE_NAME>`。锁文件可保留（进程退出时 OS 自动释放），也可手工删除空文件。
- **注意**：锁与「滚动发布」本身冲突——旧实例持锁时新实例起不来。触发后需要单独设计交接策略（先停旧再起新会有短暂停机窗口），这属于后续任务，不在准备件范围内。

### 6.2 `METRICS_ENABLED`（指标端点）

- **何时**：需要看指标（缓存命中率等）时。默认关闭：`/metrics` 根本不注册，少一个暴露面。
- **怎么启用**：`config.env` 增加 `METRICS_ENABLED=true`，重启。
- **怎么验证**：`curl -fsS http://127.0.0.1:<YOUR_API_PORT>/metrics`。只从本机或内网访问，不要把指标端点暴露到公网。
- **怎么回退**：设为 `false` 或删除该行，重启；`/metrics` 回到不注册（404）。

### 6.3 SLO 守卫（`server/scripts/check-slo.mjs`）

- **何时**：性能相关改动后、发布前；或需要复核基线漂移时。
- **怎么跑**（在 `laiyipao/server/`）：
  ```bash
  go run ./cmd/playertest -dsn "$DATABASE_URL" -api http://127.0.0.1:<YOUR_API_PORT> -json <YOUR_REPORT>.json
  node scripts/check-slo.mjs <YOUR_REPORT>.json
  ```
  退出码：0 = 全绿；1 = 存在 FAIL/REVIEW/MISSING；2 = 参数或文件错误。
- **怎么验证**：每条路径都是 `PASS`，末行是 `PASS：N 条路径全部达标`。
- **怎么回退**：正常检查只读基线、不改文件。若跑过 `--update` 刷新了 `scripts/slo_baseline.json`，用 `git restore scripts/slo_baseline.json` 回退；p95 上调超过 +5% 时必须 `--force` 并在提交信息里说明理由。

### 6.4 CD dry-run（`laiyipao/scripts/cd-dry-run.mjs`）

- **何时**：§3「上传 + 安装」之前，每次发布。
- **怎么跑**（仓库根目录）：`node laiyipao/scripts/cd-dry-run.mjs`（结构化输出加 `--json`）。
- **怎么验证**：7 项前置条件全 PASS、exit 0；有阻塞项时 exit 1，按输出补齐产物/配置后再继续。
- **怎么回退**：只读检查，不上传、不重启、不改任何东西，无需回退。
- **边界**：这是发布前门禁，不是自动 CD；真正的滚动发布属于触发后的任务。

### 6.5 告警判据离线出口（`server/cmd/alertcheck`）

- **何时**：拿到真实观测样本（run record 统计 / 池占用 / 结算统计）后，需要判断是否告警时。
- **怎么跑**（在 `laiyipao/server/`）：
  ```bash
  go run ./cmd/alertcheck -in <YOUR_SAMPLE>.json
  ```
  输入字段（全部可选，缺省即缺样本）：`run_p95_ms`、`failure_rate`、`http_5xx_rate`、`db_pool_busy`（0-1 比例）、`settle.total` / `settle.slow`。未知字段会被拒绝，防止拼错键名被当成缺样本。
  退出码：0 = ok；1 = breach；2 = insufficient_data；3 = 输入/用法错误。
- **怎么验证**：输出逐项状态；缺样本的维度必须是 `insufficient_data`，不得显示为 `ok`。
- **怎么回退**：只读评估，不采集、不投递、不改状态，无需回退。

### 6.6 告警出口与投递（尚未实现）

`cmd/alertcheck` 只评估、不投递。触发条件到达后再决定投递方式（如接告警平台或 CI 定时任务）；当前不引入任何外部依赖，也不常驻运行。
