# main 合入 PR #800 与测试服最新部署（2027-01-01 21:30）

- 类型：合并与部署记录（人工执行，非 CI；真实域名/主机/凭据不入库、不回显）。
- 触发：修复 main 既有 CI 基线失败后，提交完整 PR 合并到 main，并把三个子项目在测试服的版本刷新到最新 main。

## 1. PR #800 合入

- 最终 head：`c418790de`（`fix(ci): 消除枚举测试跨秒时间戳抖动`）；PR 检查结果：62 项 SUCCESS、9 项 SKIPPED，无失败/待定。
- 合并方式：`gh pr merge 800 --merge --admin`（合并时仓库策略仍要求管理员放行，全部必需检查已绿）。
- main 合并提交：`6701a778c55536da80ce6ed484444d410666745a`（`Merge pull request #800 from annsshadow/dsh-1df2d021-06da`），已 `git fetch origin` 确认 `c418790de` 是 `origin/main` 祖先。
- 运行代码基准：本次构建部署统一取自 `origin/main` 的 `6701a778c`；工作树干净，未提交 `tmp/` 产物。

## 2. CI 基线修复摘要（PR #800 内已合入）

- 漏洞依赖：实际升级 glob 15.0.21、minimatch 11.0.33 等 overrides，重生成锁文件，审计用例计数归零；同步 SBOM、许可证头与基线测试。
- 门禁漂移：同步 gitleaks 忽略指纹、ratchet 常量、processplatform handler 路径提取与字段清单快照；修复字段清单自检对 `#[cfg(test)] mod` 内 `json!` 的误注入。
- 生成器与 CodeQL：`generate_handler_tests.py` 的 ws 用例恢复 `dead_pool()`；收紧 `silent-failure-scan.mjs` 的 HTML 正则；清除 OAuth 断言/口令测试夹具触发的 CodeQL 告警。
- 不稳定断言：System 文案断言归一化空白；枚举测试比对响应体时排除秒级 `date` 时间戳字段，保留其余逐字段一致性。
- 移动端覆盖率：补充 `pctShellH5` 的嵌入与标题栏主题用例，statements 覆盖率 99.19%。

## 3. 本地构建（基于 main 6701a778c）

| 项目 | 构建动作 | 本地产物与哈希 |
|---|---|---|
| augmentor Web | `VITE_BASE=/augmentor/ VITE_API_BASE=/augmentor-api/api npm run build:check` | 入口 `assets/index-naWgoeXi.js`，md5 `070fd6ad166b37688e5d657d3f842bb3`，dist-check 通过 |
| oa4rust Web | `pnpm --filter @oa4rust/desktop exec vite build` | 入口 `assets/index-Dygx_vEF.js`，md5 `c697ce4ead8a50947b9ec49df6e7394b` |
| oa4rust H5 | `pnpm --filter @oa4rust/mobile build:h5` | 入口 `assets/index-KfLb278e.js`，md5 `bdfdf1559028d6ba2af84dc3011d7c76` |
| oa4rust 后端 | Docker `rust:1.100.1-bookworm`：`cargo build --release --locked --bin oa4rust`（耗时 7m56s） | 二进制 `oa4rust`，md5 `9cc2e5788beb51236961027bcafeb1cc` |
| laiyipao admin | `pnpm install --frozen-lockfile` + `VITE_API_BASE=/laiyipao-api/api/v1 npm run build:only` | 入口 `assets/index-1T99broZ.js`，md5 `4e2ea805099ae5b3187e76a0ec8a8905` |
| laiyipao H5 | `pnpm install --frozen-lockfile` + `VITE_API_BASE=/laiyipao-api/api/v1 npm run build:h5` | 入口 `assets/index-Bw_PbVA8.js`，md5 `0d6ec6f0398ee02a1dd1c8cfa4e8ee54` |
| laiyipao server | `CGO_ENABLED=0 GOOS=linux GOARCH=amd64 go build -ldflags '-s -w' -o ../deploy/bin/lyp-server-amd64 ./cmd/api` | 二进制 `lyp-server-amd64`，20,107,426 B，md5 `21a8ebeede5c8b62903a11a2db341f84`（与上轮一致） |

## 4. 测试服部署（时间戳 20270101-2130）

归档位于本地 `tmp/deploy-main-20270101-2130/`（未入库），上传到远端 `/tmp/oa-merge-20270101-2130/` 后 md5 与本地逐一一致：

| 文件 | 大小 | md5 |
|---|---|---|
| `aug-new-20270101-2130.tgz` | 1,320,239 B | `cf23e08e71aac34320842e2c0067df13` |
| `oa-web-20270101-2130.tgz` | 261,100 B | `1c24db40d95de8e52fe978ee750a1861` |
| `oa-h5-20270101-2130.tgz` | 215,735 B | `cd9239c9b6f17bd58f3a81161feb2989` |
| `lyp-admin-20270101-2130.tgz` | 554,837 B | `362bb6a109616c1308de012db75d7a17` |
| `lyp-h5-20270101-2130.tgz` | 394,318 B | `57f4f091ee03c6007901c748d31ed997` |
| `oa4rust-backend-20270101-2130.tar.gz` | 28,697,382 B | `4a6b3203c5c332a500a00c96937bb4bd` |
| `lyp-server-amd64` | 20,107,426 B | `21a8ebeede5c8b62903a11a2db341f84` |

### 4.1 远端切换与备份

- augmentor（`/usr/local/augmentor`）：`backups/aug-backup-20270101-2130.tgz`、旧前端 `web/dist.old-20270101-2130`；替换 `augmentor/`、`api/`、`cli.py`、requirements 与 `web/dist` 后重启，未触碰 `config.yaml`、`data`、`venv`、`etc`、`checkpoints`、`.env`，未重装 Python 依赖。
- oa4rust（`/usr/local/oa4rust`）：旧二进制 `oa4rust.bak-20270101-2130`，旧前端 `web.bak-20270101-2130`/`h5.bak-20270101-2130` 与 `web.old-20270101-2130`/`h5.old-20270101-2130`；解压校验后原子切换并重启。
- laiyipao（`/usr/local/laiyipao`）：旧二进制 `bin/lyp-server-amd64.bak-20270101-2130`，旧前端 `admin.bak-20270101-2130`/`h5.bak-20270101-2130` 与 `admin.old-20270101-2130`/`h5.old-20270101-2130`；替换二进制与前端后重启，`nginx -t` 通过并 reload。
- 未修改远端 nginx/systemd 配置、数据库结构或业务数据；未做登录后业务流 E2E。

## 5. 部署后验证（全部通过）

- `systemctl is-active augmentor oa4rust laiyipao` → `active active active`；近 3 分钟日志错误计数均为 0。
- 回环健康：augmentor `:8000/api/health` 200 `{"status":"ok","version":"3.0.0"}`；oa4rust `:3010/health` 200 `ok`；laiyipao `:9020/healthz` 200 `{"ok":true,...}`。
- nginx 经回环 + Host 校验：`/oa4rust/`、`/oa4rust-h5/`、`/augmentor/`、`/laiyipao-admin/`、`/laiyipao-h5/` 均 200，入口 JS 均 200；`/oa4rust-api/health`、`/augmentor-api/api/health`、`/laiyipao-api/healthz` 均 200。
- 远端文件哈希：五个前端入口 md5 与本地一致；`/usr/local/oa4rust/oa4rust` 及运行进程 `/proc/<MainPID>/exe` md5 均为 `9cc2e5788beb51236961027bcafeb1cc`；laiyipao 服务端二进制 md5 为 `21a8ebeede5c8b62903a11a2db341f84`；`augmentor/augmentor/statistics.py` md5 为 `299636b11084925ad2acd22c9f977323`。

## 6. 回滚

- augmentor：`systemctl stop augmentor && cd /usr/local/augmentor && rm -rf augmentor api && tar xzf backups/aug-backup-20270101-2130.tgz && mv web/dist web/dist.bad-2130 && cp -a web/dist.old-20270101-2130 web/dist && systemctl start augmentor`。
- oa4rust：`systemctl stop oa4rust && cd /usr/local/oa4rust && install -m 0755 oa4rust.bak-20270101-2130 oa4rust && mv web web.bad-2130 && cp -a web.bak-20270101-2130 web && mv h5 h5.bad-2130 && cp -a h5.bak-20270101-2130 h5 && systemctl start oa4rust`。
- laiyipao：`cd /usr/local/laiyipao && install -m 0755 bin/lyp-server-amd64.bak-20270101-2130 bin/lyp-server-amd64 && mv admin admin.bad-2130 && cp -a admin.bak-20270101-2130 admin && mv h5 h5.bad-2130 && cp -a h5.bak-20270101-2130 h5 && systemctl restart laiyipao`。
