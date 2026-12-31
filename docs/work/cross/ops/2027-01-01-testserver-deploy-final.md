# 2027-01-01 测试服部署最终记录（三项目跨项目冒烟，t21）

- 日期：2027-01-01
- 任务：`t21`（attempt `db970e5d-6646-4c7d-8d38-534d130a207e`）最终收口；`t31`（oa4rust）、`t32`（augmentor）并行部署已完成并经 captain 确认，laiyipao 由本任务部署。
- 类型：测试服部署与跨项目冒烟记录（人工执行，非 CI；真实域名/主机/IP/凭据一律写作占位符，不入库不回显）。

## 0. 一句话结论

| 项目 | 部署提交 | 服务状态 | 冒烟结果 |
|---|---|---|---|
| oa4rust | `b2cf3834e` | `systemctl is-active oa4rust` = active | 回环 `/health` 200 `ok`；`/oa4rust/` 200（`assets/index-BwyAxC07.js`）；`/oa4rust-h5/` 200（`assets/index-BrJs6dD9.js`）；`/oa4rust-api/health` 200 |
| laiyipao | `47c5e6e4f` | `systemctl is-active laiyipao` = active | `127.0.0.1:9020 /healthz`、`/readyz` 200；`/laiyipao-admin/` 200（`assets/index-BGD1Exk-.js`）；`/laiyipao-h5/` 200（含 `id="app"`）；`/laiyipao-api/healthz` 200 `{"ok":true,...}`；`/laiyipao-api/api/v1/config` 200 |
| augmentor | `b1c3ff4f4` | `systemctl is-active augmentor` = active | `/augmentor-api/api/health` 200 `{"status":"ok","version":"3.0.0"}`；`/augmentor/` 200（`assets/index-XNJCHZcq.js`） |

- 提交历史可追溯：`b2cf3834e` → oa4rust 143 项修复；`47c5e6e4f` → laiyipao 64 项修复；`b1c3ff4f4` → augmentor 81 项修复。
- 工作区最终只剩未跟踪的 `tmp/` 目录（`augmentor/tmp/`、`oa4rust/tmp/`、`oa4rust/mobile/tmp/`），无未提交业务改动；本轮未新增 commit/push。

## 1. 前置验证

- `t29`（oa4rust 143 项，verification-round-2）通过：5 条后端 verify exit 0，`pnpm test` 419 文件/2771 测试、`pnpm test:mobile` 151 文件/1059 测试、`pnpm typecheck`、`pnpm build` 全绿。
- `t23`（augmentor 81 项，verification-round-2 verdict=pass）：Python 全量 11341 passed/8 skipped，Web 759/759 + lint + build。
- `t20`（laiyipao 64 项）通过：Go 22 包 go test/vet + admin/miniapp 全量全绿。

## 2. 提交与推送

- 按项目分 3 批提交并推送 `origin` 当前分支（EXIT=0）：
  - `b2cf3834e` fix(oa4rust)：165 文件
  - `47c5e6e4f` fix(laiyipao)：72 文件
  - `b1c3ff4f4` fix(augmentor)：75 文件
- 提交前逐批对 staged diff 做密钥/DSN/IP/私钥/Bearer 扫描，命中 0；`tmp/` 产物（`oa4rust/tmp/vitest.json`、`oa4rust/mobile/tmp/mobile-vitest.json`、`augmentor/tmp/`）在提交前 `git rm --cached` 排除。

## 3. 三项目部署与回滚点

### 3.1 oa4rust（t31，详见 `docs/work/cross/ops/2027-01-01-oa4rust-testserver-deploy.md`）

- 构建：Docker `rust:1.100.1-bookworm` 交叉编译后端（md5 `bb4767fb03f5093a369f2943976638f9`）；vite 构建桌面端、`build:h5` 构建 H5。
- 备份（TS `20270101-0237`）：`/usr/local/oa4rust/{oa4rust,web,h5}.bak-<TS>`。
- 回滚：`mv web web.bad && mv web.bak-<TS> web`（h5 同理）；`systemctl stop oa4rust && install -m 0755 /usr/local/oa4rust/oa4rust.bak-<TS> /usr/local/oa4rust/oa4rust && systemctl start oa4rust`。

### 3.2 laiyipao（本任务，详见 `docs/work/cross/ops/2027-01-01-testserver-deploy-laiyipao.md`）

- 构建：`CGO_ENABLED=0 GOOS=linux GOARCH=amd64 go build -ldflags "-s -w" -o ../deploy/bin/lyp-server-amd64 ./cmd/api`（md5 `641a940608ecb19bd908d6c7fa3bb8fe`）；admin `build:only`（base `/laiyipao-admin/`）；miniapp `build:h5`。API 基址由 `laiyipao/deploy/.local.keys` 的 `DOMAIN` 行在脚本内 in-process 拼出，值未打印。
- 产物 md5：admin `6a586b80dc657b5ca11755be5ec1d098`，h5 `d4240e9a0d4097f4b22f653cc83eef5f`。
- 备份（TS `20270101-022322`）：`/usr/local/laiyipao/bin/lyp-server-amd64.bak-<TS>`（备份前 md5 `2a88863e26a673757a7409ce1579ce2e`）、`admin.bak-<TS>`、`h5.bak-<TS>`。
- 部署：scp 上传并 md5 核对 → `install -m 0755` 二进制 → 前端解压校验后原子替换 → `systemctl restart laiyipao` → `nginx -t && systemctl reload nginx`。
- 回滚：`install -m 0755 <bin.bak> /usr/local/laiyipao/bin/lyp-server-amd64 && systemctl restart laiyipao`；admin/h5 用 `admin.bak-<TS>`/`h5.bak-<TS>` 替换。

### 3.3 augmentor（t32，详见 `docs/work/cross/ops/2027-01-01-augmentor-testserver-deploy.md`）

- 构建：`VITE_BASE=/augmentor/ VITE_API_BASE=/augmentor-api/api npm run build` + `build:check`，入口 `assets/index-XNJCHZcq.js`。
- 备份：`/usr/local/augmentor/backups/aug-backup-20270101-021456.tgz` 与 `/usr/local/augmentor/web/dist.old-20270101-021456`；`config.yaml`/`data/`/`venv/`/`checkpoints/` 未触碰。
- 回滚：还原 `web/dist.old-<TS>` 并还原备份包中的代码目录。

## 4. 最终跨项目冒烟（2027-01-01 02:44，脱敏）

- 三服务均 `active`：`laiyipao`、`oa4rust`、`augmentor`。
- HTTPS 回环（Host 用远端 `server_name`，域名不落盘不回显）：
  - laiyipao：`/laiyipao-api/healthz` 200、`/laiyipao-admin/` 200、`/laiyipao-h5/` 200。
  - oa4rust：`/oa4rust-api/health` 200、`/oa4rust/` 200、`/oa4rust-h5/` 200。
  - augmentor：`/augmentor-api/api/health` 200、`/augmentor/` 200。
- 入口资源确认：oa4rust web `assets/index-BwyAxC07.js`、oa4rust h5 `assets/index-BrJs6dD9.js`、laiyipao admin `assets/index-BGD1Exk-.js`、augmentor `assets/index-XNJCHZcq.js`。
- laiyipao H5 首页含 `id="app"`；接口体：laiyipao `{"ok":true,...}`、oa4rust `ok`、augmentor `{"status":"ok","version":"3.0.0"}`。
- laiyipao 近 5 分钟 `journalctl -u laiyipao` 无 ERROR/panic（0 条）。

## 5. 边界

- 未做登录后业务流 E2E；未触碰账号与真实业务数据。
- 未修改业务源码、远端 nginx/systemd 配置、数据库数据；未新增 commit/push。
