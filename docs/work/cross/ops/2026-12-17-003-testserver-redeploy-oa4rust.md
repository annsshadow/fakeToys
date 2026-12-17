# 测试服重部 oa4rust 后端（2026-12-17）

- 日期：2026-12-17
- 类型：**测试服部署记录**（人工执行，非 CI；真值不入库，主机/域名一律写作 `<TEST_HOST>` / `<YOUR_TEST_DOMAIN>`）
- 触发：goal 持续迭代里「必要时部署测试服」——把 12-16 之后累计的 oa4rust 后端改动（DTO 收敛、字段清单工具硬化、supply-chain 门禁修正等）送上测试服验证可启动
- 执行：captain 直接执行（`ssh oa4rust-test`），本机 docker 内交叉编译后 scp 上传、远端替换、systemd 重启、回环健康检查

## 0. 一句话结论

| 线 | 状态 | 新版本 | 冒烟结果 |
|---|---|---|---|
| oa4rust 后端 | **已部署** | Linux 二进制 md5 `283a478fd0a2d4a6b0a2c8551f294f53`（90,268,152 B） | `systemctl is-active` = active；`/health` 200 `ok`；远端 md5 与本地一致 |
| oa4rust H5 | 未重部署 | — | 本轮无 H5 源码改动需求 |
| oa4rust web | 未重部署 | — | 同上 |
| laiyipao | 未动（本记录） | — | 同轮已单独部署，见 `2026-12-17-002` |

- 对应源码：`oa4rust/backend` 最后改动 `4f10d6e33`（chore(oa4rust-backend): 本地复现脚本纳入字段清单门禁）。

## 1. 构建

- 命令（Git Bash，必须 `MSYS_NO_PATHCONV=1` + Windows 盘符路径）：
  `docker run --rm -v '<DRIVE>:\...\oa4rust\backend:/work' -w /work rust:1.100-bookworm bash -c 'cargo build --release --locked --bin oa4rust'`
- 耗时：**7m48s**（容器内全新编译；首次 rustup 同步 TLS EOF 失败，重试成功）。
- 坑（沿用 Later 轮记录）：镜像里 cargo 在 `/usr/local/cargo/bin`，用 `bash -lc` 登录 shell 会重置 PATH 报 `cargo: command not found`（exit 127），必须 `bash -c`。
- 产物：`target/release/oa4rust`，90,268,152 B，md5 `283a478fd0a2d4a6b0a2c8551f294f53`。

## 2. 部署

- 上传：`scp oa4rust oa4rust-test:/tmp/oa4rust-new`，远端 md5 核对一致。
- 备份：`cp -a /usr/local/oa4rust/oa4rust /tmp/oa4rust.bak-1797484900`。
- 替换：`systemctl stop oa4rust` → `install -m 0755 /tmp/oa4rust-new /usr/local/oa4rust/oa4rust` → `systemctl start oa4rust`。
- 迁移：无新增迁移（远端 `/usr/local/oa4rust/backend/migrations/` 仍是既有数量，最高 120）。

## 3. 验证

- `systemctl is-active oa4rust` → `active`。
- `curl http://127.0.0.1:3010/health` → `ok`。
- 远端二进制 md5 = 本地 = `283a478fd0a2d4a6b0a2c8551f294f53`；运行中进程的 exe md5 与之一致。
- 上一版为 `b7fd4df1a4dd3ccae54c968c73368a62`（见 `2026-12-16-006`）。

## 4. 回滚

`systemctl stop oa4rust && install -m 0755 /tmp/oa4rust.bak-1797484900 /usr/local/oa4rust/oa4rust && systemctl start oa4rust`。

- 本轮无数据库迁移，回滚只换二进制即可。

## 5. 未做 / 边界

- 只做健康检查，未做登录后业务流 E2E（不触碰账号与真值数据）。
- nginx 域名级冒烟本轮略过（回环健康检查已覆盖进程可用性；域名不打印）。
- H5 / web 未重发布。
- 部署后本地 `.deploy-tmp/` 已删除。
