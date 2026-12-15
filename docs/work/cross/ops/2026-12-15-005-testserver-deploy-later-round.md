# 测试服部署记录：Later 轮（oa4rust + laiyipao）

- 日期：2026-12-15（22:56–23:09）
- 类型：**测试服部署记录**（人工执行，非 CI；真值不入库，域名一律写作 `<YOUR_TEST_DOMAIN>`）
- 触发：用户「分组提交后记得部署到测试服」
- 执行：captain 直接执行（`ssh oa4rust-test`），本机构建后 scp 上传、远端替换、systemd 重启、nginx 冒烟
- 前置：六组提交 0d9a26254 / a93ba5a4a / eeb5097d6 / 099c98191 / 1b7c74817 / 36514b483（later-completion 团队 t11 终验 + t15 复审均 pass）

## 0. 一句话结论

| 线 | 状态 | 新版本 | 冒烟结果 |
|---|---|---|---|
| oa4rust 后端 | **已部署** | Linux 二进制 md5 `af2f64c28206bbfb6f7e2a41aa8d28e2`（90,867,688 B） | 迁移 120 已应用；`/oa4rust-api/health` 200 `ok` |
| oa4rust H5 | **已部署** | 入口 `assets/index-DTOZUPg5.js` | `/oa4rust-h5/` 200、新 JS 200 |
| laiyipao 后端 | **已部署** | `lyp-server-amd64` 19,701,922 B（`-s -w` 剥离） | `healthz` 200、`readyz` 200 |
| oa4rust web | 未重部署 | 前端源码未变（C10 只改 sdk/mobile） | `/oa4rust/` 200（旧产物 index-De9k2jQ4.js 仍可用） |

## 1. 备份（回滚用）

- oa4rust DB：`/usr/local/oa4rust/backups/pre-20261215-later.dump`（`pg_dump -Fc`，904,212 B；库约 24 MB）
- 二进制与 H5：远端 `/tmp/deploy-later/` 下 `oa4rust.bak`（90,703,768 B）、`h5.bak/`、`lyp-server-amd64.bak`（19,783,842 B）
- laiyipao 旧二进制另留 `/usr/local/laiyipao/bin/lyp-server-amd64.old-later`

## 2. oa4rust

- **构建**：`docker run --rm -v '<盘符>:\...\oa4rust\backend:/work' -w /work rust:1.100-bookworm bash -c 'cargo build --release --locked --bin oa4rust'`，Finished in 8m32s（容器内全新编译，无共享 cargo 缓存）。
  - 坑：镜像里 `cargo` 在 `/usr/local/cargo/bin`，用 `bash -lc` 登录 shell 会被重置 PATH 导致 `cargo: command not found`（exit 127）；必须用 `bash -c`。
  - 挂载需 `MSYS_NO_PATHCONV=1` + Windows 风格盘符路径。
- **迁移**：新增 `120_add_core_foreign_keys.sql`（及其 rollback）与修正后的 `111_..._rollback.sql` 先同步到远端 `/usr/local/oa4rust/backend/migrations/`（230 项）；重启日志 `migrations: 1 applied, 121 already applied (skipped)`。
- **FK 验证**：`pg_constraint` 查得三条新约束均已 convalidated：`fk_auth_person_role_person`（auth_person_role→auth_person）、`fk_x_bbs_user_info_person`（x_bbs_user_info→auth_person）、`fk_x_bbs_reply_topic`（x_bbs_reply→x_bbs_topic）。
- **替换**：`install -m 0755` 新二进制到 `/usr/local/oa4rust/oa4rust`（md5 与本地一致）→ `systemctl restart oa4rust` → active，`listening on 0.0.0.0:3010`。
- **H5**：新包解到 `h5.next` → chmod a+rX → 目录原子换名 → 删临时旧目录。
- **冒烟**（nginx 回环 + 真实 Host 头，https + `-k`）：`/oa4rust-api/health` 200 `ok`、`/oa4rust-h5/` 200、新入口 JS 200、`/oa4rust/` 200。
  - 坑：纯 HTTP + Host 会命中别的 server 块（404/502/301），必须以 https 访问并带正确 server_name；server_name 不打印，脚本内逐候选探测。

## 3. laiyipao

- **构建**：`GOOS=linux GOARCH=amd64 CGO_ENABLED=0 go build -trimpath -ldflags "-s -w" -o lyp-server-amd64 ./cmd/api`（按 `laiyipao/deploy/README.md` 的口径；首次漏了 `-ldflags "-s -w"` 得到 28,070,341 B，重编后 19,701,922 B 与历史量级一致）。
- **替换**：`install -m 0755` → 旧二进制改名 `old-later` → `systemctl restart laiyipao` → active。
- **冒烟**：直连 `127.0.0.1:9020` 的 `/healthz`、`/readyz` 均 200；经 nginx 的 `/laiyipao-api/healthz` 200。
- 本轮 laiyipao 无迁移变更，未跑 `lyp-migrate`。

## 4. 回滚指引

- oa4rust 后端：`install -m 0755 /tmp/deploy-later/oa4rust.bak /usr/local/oa4rust/oa4rust && systemctl restart oa4rust`；DB 需要时 `pg_restore` 恢复 `pre-20261215-later.dump`；120 迁移另有 `120_add_core_foreign_keys_rollback.sql`。
- oa4rust H5：移走当前 h5，`cp -a /tmp/deploy-later/h5.bak /usr/local/oa4rust/h5`。
- laiyipao：`cp -a /usr/local/laiyipao/bin/lyp-server-amd64.old-later /usr/local/laiyipao/bin/lyp-server-amd64 && systemctl restart laiyipao`。

## 5. 未做 / 边界

- 仅冒烟（健康检查 + 静态资源），未做登录后业务流 E2E（未触碰账号/真值数据）。
- oa4rust web 未重部署（源码未变）；如后续改了 web 再单独发布。
- 远端 `/tmp/deploy-later/` 与 `/usr/local/oa4rust/backups/` 保留作回滚与复核，未清理。
