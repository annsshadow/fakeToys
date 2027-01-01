# Dependabot PR 合并与测试服二次刷新（2027-01-01 17:00）

- 类型：维护与部署记录（人工执行，非 CI；真实域名/主机/凭据不入库、不回显）。
- 触发：用户指示先忽略 CI 红灯，把有效 bot PR 全部合入，并在全部 PR 处理完成后统一部署到测试服。

## 1. Bot PR 合并结果

- 起始：25 个开放 bot PR（#704 已于 16:11 因 `/auto-checkin` 子项目被删除而关闭，保持关闭，不合入）。
- 结果：**25 个全部 MERGED，开放 PR 数 = 0**。合并均使用 `gh pr merge --merge --admin`（按用户要求忽略当前失败/阻塞的 CI 检查）。
- 直接顺序合入 20 个：691、692、694、695、696、697、699、700、701、702、703、705、708、709、710、711、713、715、716、798。
- 因同目录锁文件冲突，先手工变基再合入 5 个（在 `tmp/` 下临时 git worktree 中基于最新 `origin/main` 应用 package.json 版本变更并重新生成锁文件，提交后 force-push 回对应 dependabot 分支，PR 变为 MERGEABLE 后 admin merge）：

| PR | 依赖 | 版本变化 | 锁文件处理 |
|---|---|---|---|
| #698 | augmentor/web antd | 6.7.4 → 6.7.5 | `npm install --package-lock-only --ignore-scripts` |
| #706 | laiyipao/admin vue | 3.5.46 → 3.5.48 | `pnpm install --lockfile-only --ignore-scripts` |
| #707 | laiyipao/admin vue-router | 5.5.3 → 5.7.7 | 同上 |
| #712 | laiyipao/admin @vitejs/plugin-vue | 6.0.11 → 6.1.2 | 同上 |
| #714 | laiyipao/admin pinia | 4.1.0 → 4.1.1 | 同上 |

- `main` 最终提交：`d3cb0cd17`（Merge PR #714）。
- 已将最新 `origin/main` 合并回发布分支，合并提交 `693848713`，并推送 `origin/dsh-1df2d021-06da`。

## 2. 依赖升级后的重新构建

| 项目 | 构建动作 | 产物与校验 |
|---|---|---|
| augmentor Web | `npm ci` + `VITE_BASE=/augmentor/ VITE_API_BASE=/augmentor-api/api npm run build:check` | 入口 `assets/index-naWgoeXi.js`，md5 `070fd6ad166b37688e5d657d3f842bb3`，dist-check 通过 |
| laiyipao admin | `pnpm install --frozen-lockfile` + `VITE_API_BASE=/laiyipao-api/api/v1 npm run build:only` | 入口 `assets/index-1T99broZ.js`，md5 `4e2ea805099ae5b3187e76a0ec8a8905` |
| laiyipao H5 | `pnpm install --frozen-lockfile` + `VITE_API_BASE=/laiyipao-api/api/v1 npm run build:h5` | 入口 `assets/index-Bw_PbVA8.js`，md5 `0d6ec6f0398ee02a1dd1c8cfa4e8ee54`（与上次一致） |
| laiyipao server | `CGO_ENABLED=0 GOOS=linux GOARCH=amd64 go build -ldflags '-s -w' -o ../deploy/bin/lyp-server-amd64 ./cmd/api`（下载 pgx/v5 v5.14.1） | 20,107,426 B，md5 `21a8ebeede5c8b62903a11a2db341f84` |
| oa4rust backend | Docker `rust:1.100.1-bookworm`：`cargo build --release --locked --bin oa4rust`（Cargo.lock 中 async-trait/thiserror/uuid/zip 已更新），耗时 7m27s | 91,352,984 B，md5 `90cec186554588a010ed9a12404089c8` |
| oa4rust Web / H5 | 本次 bot PR 未改其依赖，沿用 16:00 构建 | `assets/index-Dygx_vEF.js` / `assets/index-KfLb278e.js` |

- 说明：本轮仅重新构建并部署，未重跑全量测试套件；构建、依赖安装与 dist-check 均通过。

## 3. 测试服部署（TS=20270101-1700）

归档位于仓库 `tmp/deploy-merge/`（未入库），上传到远端 `/tmp/oa-merge-20270101-1700/` 后 md5 一致：

| 文件 | md5 |
|---|---|
| `aug-new-20270101-1700.tgz`（1,320,221 B） | `c42d4fcc6bb58f8e9dfcbb861a9e82f3` |
| `lyp-admin-20270101-1700.tgz`（554,825 B） | `fc8ad5c03ed4383d79a5a3132337e4f6` |
| `lyp-h5-20270101-1700.tgz`（394,322 B） | `bfee5b8d5cfff9d4e7aa5523537d7db4` |
| `oa4rust-backend-20270101-1700.tar.gz`（28,697,234 B） | `1abded5540ecd30c6247e85a1c5425f4` |
| `lyp-server-amd64`（20,107,426 B） | `21a8ebeede5c8b62903a11a2db341f84` |

### 3.1 augmentor

- 备份：`/usr/local/augmentor/backups/aug-backup-20270101-1700.tgz`；旧前端回滚点 `web/dist.old-20270101-1700`。
- 替换 `augmentor/`、`api/`、`cli.py`、5 个 requirements 文件，原子切换 `web/dist`（新入口 `index-naWgoeXi.js`），重启服务。
- Python 依赖：远端 venv 原为 fastapi 0.168.4 / anthropic 2.25.0 / langchain-core 1.9.6；先 `pip install --dry-run` 确认仅需变更两个包，再停服安装精确最小版本 `fastapi==0.168.5`、`langchain-core==1.9.7`（`--no-cache-dir`），启动服务。现版本 fastapi 0.168.5 / anthropic 2.25.0 / langchain-core 1.9.7，满足更新后的 requirements。

### 3.2 oa4rust

- 备份：`/usr/local/oa4rust/oa4rust.bak-20270101-1700`。
- 新二进制解压到 incoming 目录；因 Windows 打包的 tar 条目无可执行位，远端 `chmod +x` 后 `install -m 0755` 替换并重启 `oa4rust`。Web/H5 目录未动（内容与上一轮相同）。

### 3.3 laiyipao

- 备份：`admin.bak-20270101-1700`、`h5.bak-20270101-1700`、`bin/lyp-server-amd64.bak-20270101-1700`；旧目录另保留为 `admin.old-20270101-1700`、`h5.old-20270101-1700`。
- 新 admin/H5 解压校验 `index.html` 后原子替换，新二进制 `install -m 0755`，`systemctl restart laiyipao`，`nginx -t` 通过并 reload。
- 未修改 nginx/systemd 配置、数据库、账号或业务数据；`docs/site` 的 Go 模块升级与 CI workflow 改动随 main 合入仓库，不涉及测试服运行进程。

## 4. 部署后验证（全部通过）

- `systemctl is-active augmentor oa4rust laiyipao` → `active active active`；augmentor 近 2 分钟日志 `traceback|error` 计数 0。
- 回环健康：augmentor `:8000/api/health` 200 `{"status":"ok","version":"3.0.0"}`；oa4rust `:3010/health` 200 `ok`；laiyipao `:9020/healthz` 200 `{"ok":true,...}`。
- nginx HTTPS（回环 + Host，域名不回显）：`/oa4rust/`、`/oa4rust-h5/`、`/augmentor/`、`/laiyipao-admin/`、`/laiyipao-h5/` 均 200，入口分别为 `assets/index-Dygx_vEF.js`、`assets/index-KfLb278e.js`、`assets/index-naWgoeXi.js`、`assets/index-1T99broZ.js`、`assets/index-Bw_PbVA8.js`，五个入口 JS 均 200；`/oa4rust-api/health`、`/augmentor-api/api/health`、`/laiyipao-api/healthz` 均 200。
- 哈希核对：远端 augmentor 入口、laiyipao admin 入口、laiyipao H5 入口、oa4rust 二进制文件及运行进程 `/proc/<pid>/exe`、laiyipao 服务端二进制均与本地构建 md5 一致。

## 5. 回滚

- augmentor：`systemctl stop augmentor && cd /usr/local/augmentor && rm -rf augmentor api && tar xzf backups/aug-backup-20270101-1700.tgz && mv web/dist web/dist.bad-1700 && cp -a web/dist.old-20270101-1700 web/dist && venv/bin/python -m pip install --no-cache-dir fastapi==0.168.4 langchain-core==1.9.6 && systemctl start augmentor`。
- oa4rust：`systemctl stop oa4rust && install -m 0755 /usr/local/oa4rust/oa4rust.bak-20270101-1700 /usr/local/oa4rust/oa4rust && systemctl start oa4rust`。
- laiyipao：`cd /usr/local/laiyipao && install -m 0755 bin/lyp-server-amd64.bak-20270101-1700 bin/lyp-server-amd64 && mv admin admin.bad && mv admin.old-20270101-1700 admin && mv h5 h5.bad && mv h5.old-20270101-1700 h5 && systemctl restart laiyipao`。

## 6. 边界

- 本次合并使用 admin 绕过仓库必需检查，属于用户明确要求“先不用管 CI”；合并后 main 的审计门禁基线问题仍未修复，见 `docs/work/cross/ops/2027-01-01-dependabot-triage.md`。
- 仅做构建产物部署与服务/静态入口/健康接口冒烟，未做登录后业务流 E2E，未触碰真实业务数据。