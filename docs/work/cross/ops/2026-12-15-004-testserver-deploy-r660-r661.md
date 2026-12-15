# 测试服部署记录：laiyipao（r660）+ oa4rust（r661）

- 日期：2026-12-15（18:52–19:11）
- 类型：**测试服部署记录**（人工执行，非 CI；真值不入库，域名一律写作 `<YOUR_TEST_DOMAIN>`）
- 触发：用户「继续」→ 继续做测试服部署；路线图 R660 大验证后部署对应位置
- 执行：captain 直接执行（`ssh oa4rust-test`），所有操作均在本机完成构建后 scp 上传、远端替换、systemd 重启、nginx 子路径冒烟

## 0. 一句话结论

| 线 | 状态 | 新版本 | 冒烟结果 |
|---|---|---|---|
| laiyipao | **已部署** | 后端/迁移二进制 12-15 构建；admin + miniapp H5 重建 | healthz/readyz 200、admin/H5 新资源 200、`/api/v1/config` 返回新 version |
| oa4rust | **已部署** | Linux 二进制 md5 `8f665bcd…`（90,703,768 B）；web + h5 新资源 | `/oa4rust/` 200、`/oa4rust-h5/` 200、`/oa4rust-api/health` 200 ok |
| augmentor | **未部署**（通道阻塞） | — | 远端无 augmentor 目录/nginx/容器，无 docker；远程 CD 默认关闭且卡 GitHub Secrets |

## 1. laiyipao

- **备份**：`/usr/local/laiyipao/backups/pre-20261215-r660.dump`（`pg_dump -Fc`，421,272 B）；旧二进制/admin/h5 备份到 `/tmp/deploy-1215/bk-20261215-r660/`。
- **构建**：本地 `GOOS=linux GOARCH=amd64` 编 `lyp-server-amd64`（19,783,842 B）与 `lyp-migrate`（10,600,610 B）；admin `pnpm build:only`、miniapp `pnpm build:h5`，均 `VITE_API_BASE=https://<YOUR_TEST_DOMAIN>/laiyipao-api/api/v1` 烘焙。
- **迁移**：远端 `source /usr/local/laiyipao/etc/config.env` 后 `MIGRATIONS_ON_BOOT=false ./lyp-migrate` → 迁移完成，goose max version_id=33，新表 `client_events` / `mail_items` / `mailboxes` / `user_daily_state` 存在。
- **替换**：二进制原子替换 → `systemctl restart laiyipao` active；旧 admin/h5 移到 `/usr/local/laiyipao/admin.prev`、`h5.prev`，新目录 chmod a+rX。
- **冒烟**（经 nginx 回环 + 测试域名 Host 头）：`/laiyipao-api/healthz` 200、`readyz` 200；`/laiyipao-admin/` 200、`/laiyipao-h5/` 200；新资源 `admin/assets/index-sQ_8aXh6.js`、`h5/assets/index-BLd4o-iC.js` 200；`/api/v1/config` version `02fc00e76762b485`；JS 内烘焙 API base 正确。不带 Host 头直连 `127.0.0.1:9020` 的 `/laiyipao-admin/` 返回 404 属正常（仅按 Host 匹配的 server 块提供）。

## 2. oa4rust

- **构建**：`docker run --rm`（`rust:1.100-bookworm`，toolchain 1.100.1-x86_64-unknown-linux-gnu）`cargo build --release --locked --bin oa4rust`，Finished in 8m40s；产物 ELF 90,703,768 B，md5 `8f665bcd6214a4bdbeb2ffa82652a1df`。
  - 注意：挂载需 `MSYS_NO_PATHCONV=1` 且用 Windows 风格盘符路径（`<盘符>:\...`），否则 Git Bash 会改写容器内路径。
  - 选 Debian bookworm 镜像而非宿主同款：宿主机（Rocky 9.7）的 glibc 低于该二进制所需（`GLIBC_2.38 not found` 在 run.log 历史行里出现过，是此前误用宿主 glibc 编译的旧尝试残留，非本次）。
- **前端产物**：`oa4rust-web-1215.tgz`（216,720 B，来自 `oa4rust/frontend/dist/web`，入口 `index-De9k2jQ4.js`，含 `/oa4rust-api` 基址）；`oa4rust-h5-1215.tgz`（200,901 B，来自 `oa4rust/mobile/dist/build/h5`，入口 `index-CelnNq9N.js`）。
- **迁移**：二进制启动时自动跑迁移 → 日志 `migrations: 0 applied, 121 already applied (skipped)`；远端 `migrations/` 227 个 sql 与本地一致，schema 版本已到 `119_o10_projection_and_new_capabilities.sql`，本轮无新增迁移。
- **备份**：`/usr/local/oa4rust/oa4rust.bak-20261215-r661`、`web.bak-20261215-r661`、`h5.bak-20261215-r661`。
- **替换**：`install -m 0755` 新二进制到 `/usr/local/oa4rust/oa4rust`（md5 校验一致）→ 新目录先落到 `web.next` / `h5.next` 并 chmod → 目录原子换名 → 删除临时旧目录 `web.old-tmp` / `h5.old-tmp` → `systemctl restart oa4rust`。
- **冒烟**（经 nginx 回环 + 测试域名 Host 头）：
  - `/oa4rust/` → 200，HTML 引用 `assets/index-De9k2jQ4.js`；该 JS → 200（65,067 B）
  - `/oa4rust-h5/` → 200，HTML 引用 `assets/index-CelnNq9N.js`；该 JS → 200（268,192 B）
  - `/oa4rust-api/health` → 200 `ok`（直连 `127.0.0.1:3010/health` 也是 200 ok）
  - 注意：nginx 把 `/oa4rust-api/` 整个前缀剥掉后转给后端（`proxy_pass http://127.0.0.1:3010/;`），所以后端路由是 `/health`、`/api/...`，而不是 `/oa4rust-api/health` 或 `/oa4rust-api/api/health`（后者 404 属正常）。
- **nginx 前缀权威定义（补充部署通道审计的缺口）**：在远端 `/etc/nginx/conf.d/oa4rust/` 下三个文件 `10-desktop.conf` / `20-h5.conf` / `30-api.conf`，由 `ccy.conf` 内 `include /etc/nginx/conf.d/oa4rust/*.conf;` 引入；`nginx -t` 通过。仓库内仍无这三份文件的权威副本（沿用 `2026-12-15-003-deploy-channel-recon.md` 的文档缺口结论）。
- **遗留告警**：`run.log` 中 `GLIBC_2.38 not found` 共 23 行，全部位于 19:09:57 新进程启动行（`migrations: 0 applied...` / `listening on 0.0.0.0:3010`）之前，是旧二进制被 systemd 反复拉起失败的残留；新二进制 `ldd` 无 not found、`strings` 无 `GLIBC_2.38`，进程 PID 93483 自 19:09:57 起稳定存活。

## 3. augmentor（未部署）

- 远端无 `/usr/local/augmentor` 目录、无对应 nginx location、无容器运行时（无 docker）；`ai-platform-cd.yml` 的 deploy job 默认关闭且依赖 GitHub Secrets。
- 本轮不改变该结论；如需上测试服，需先确认 `AI_PLATFORM_*` 相关 secrets 与目标机部署形态（仓库内 `augmentor/deploy/README.md` 已有 nginx 片段与 compose 文件）。

## 4. 回滚指引

- laiyipao：`systemctl stop laiyipao` → 还原 `/tmp/deploy-1215/bk-20261215-r660/` 下的旧二进制/admin/h5 → `systemctl start laiyipao`；DB 备份用 `pg_restore` 恢复 `pre-20261215-r660.dump`。
- oa4rust：`cp -a /usr/local/oa4rust/oa4rust.bak-20261215-r661 /usr/local/oa4rust/oa4rust`；`mv web.bak-20261215-r661 web`、`mv h5.bak-20261215-r661 h5`（先移走当前目录）；`systemctl restart oa4rust`；无新迁移需回退。

## 5. 未做 / 边界

- 仅冒烟：未做登录后业务流 E2E（未触碰账号/真值数据）。
- 未清理远端 `/tmp/deploy-1215/` 下的构建产物（保留作回滚与复核）。
- 远端 `/usr/local/oa4rust/` 目录体积约 17 GB，存在大量历史 `.bak-*` / `h5.bak*` 目录（共 893 个顶层条目），本次未清理（属独立治理项）。
