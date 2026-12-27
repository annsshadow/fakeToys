# 测试服重部 oa4rust 前后端（2026-12-27）

- 日期：2026-12-27
- 类型：**测试服部署记录**（人工执行，非 CI；真值不入库，主机/域名一律写作 `<TEST_HOST>` / `<YOUR_TEST_DOMAIN>`）
- 触发：把 `efcf9eeba`（表格迁移、数据闭环改善、视觉统一、时区固定）部署到测试服并验证
- 执行：直接执行（`ssh oa4rust-test`），本机 docker 内交叉编译后端、本机 vite 构建桌面端、scp 上传、远端备份替换、systemd 重启、回环与域名级冒烟

## 0. 一句话结论

| 线 | 状态 | 新版本 | 冒烟结果 |
|---|---|---|---|
| oa4rust 后端 | **已部署** | Linux 二进制 md5 `d81cb0154a992b650e1954fc935685e6`（90,781,088 B） | `systemctl is-active` = active；`/health` 200 `ok`；远端文件与运行进程 exe md5 均与本地一致 |
| oa4rust web（桌面端） | **已部署** | 入口 `index-FpgzhffK.js`（与本地 `oa4rust/frontend/dist/web` 一致） | HTTPS 域名级：`/oa4rust/` 200、入口 JS 200、SPA 路由 200 |
| oa4rust H5 | 未重部署 | — | 本轮无 H5 源码改动 |
| laiyipao | 未动（本记录） | — | — |

- 对应源码：`efcf9eeba89d7f0f247ae35c880f5948b6e2c9d7`（`origin/main` 已同步）。
- 后端相对上一版（12-26）新增：`shared_db` 会话时区固定改动；其余为桌面端视图与样式。

## 1. 构建

- 后端：`docker run --rm -v '<REPO>/oa4rust/backend:/work' -w /work rust:1.100.1-bookworm bash -c "cargo build --release --locked --bin oa4rust"`，耗时 **7m46s**，产物 `oa4rust/backend/target/release/oa4rust`。
- 前端：`pnpm --filter @oa4rust/desktop exec vite build`，耗时约 4s，产物 `oa4rust/frontend/dist/web`（82 个 assets 条目）。

## 2. 部署

- web：打包为 `oa4rust-web-efcf9ee.tgz` → `scp` 到远端 `/tmp`（md5 核对一致）→ 解压到 `web.incoming-<TS>` → `cp -a web web.bak-<TS>` → 原子切换 → 旧目录 `web.old-tmp-<TS>` 已清理。
- 后端：`scp` 到 `/tmp/oa4rust-new`（md5 核对一致）→ `cp -a /usr/local/oa4rust/oa4rust /tmp/oa4rust.bak-<TS>` → `systemctl stop oa4rust` → `install -m 0755` → `systemctl start oa4rust`。
- 迁移：`migrations: 0 applied, 130 already applied (skipped)`，无新增迁移。

## 3. 验证

- `systemctl is-active oa4rust` → `active`；`/health` → `ok`（200）；`/usr/local/oa4rust/oa4rust` 与 `/proc/<pid>/exe` md5 均 = `d81cb0154a992b650e1954fc935685e6`。
- HTTPS 域名级（`--resolve` 到 127.0.0.1，不打印域名）：`/oa4rust/` 200（`<title>OA4Rust</title>`）、`/oa4rust/assets/index-FpgzhffK.js` 200、`/oa4rust/approval/todo` 200、`/oa4rust-api/health` → `ok` 200、`/oa4rust-api/authentication/captcha` 200、`/oa4rust-api/authentication/who` 返回合法 JSON 信封。
- 重启日志正常：migrations、single-instance、static frontend mounted、listening on :3010。

## 4. 观察到的非阻塞问题

- `systemctl stop` 耗时约 90s：旧进程退出时日志出现 `ERROR automation outbox worker 未在排空窗口内退出，进程即将退出`，随后新进程才启动。部署可用，但优雅停机耗时偏长，记入后续审计（outbox worker 排空窗口/退出信号处理）。

## 5. 回滚

- web：`mv /usr/local/oa4rust/web /usr/local/oa4rust/web.bad && mv /usr/local/oa4rust/web.bak-<TS> /usr/local/oa4rust/web`（`web.bak-20261227-153623` 为上一版备份）。
- 后端：`systemctl stop oa4rust && install -m 0755 /tmp/oa4rust.bak-<TS> /usr/local/oa4rust/oa4rust && systemctl start oa4rust`。
- 本轮无数据库迁移，回滚只换二进制/静态目录即可。

## 6. 未做 / 边界

- 未做登录后业务流 E2E（不触碰账号与真值数据）；未重发布 H5。
- 域名级冒烟在远端回环执行，域名不落盘、不回显。
- 部署后本地 `.deploy-tmp/` 已删除。

## 7. 二次重部：前端热更 `faed2b8`（2026-12-27 16:41）

- 触发：`faed2b8f1`（分页信封统一拆包 `unwrapPage`、Pagination 未知总数、已办办理结果消费修复）仅改前端，后端无改动，无需重编后端。
- 构建：`pnpm --filter @oa4rust/desktop exec vite build` → `oa4rust/frontend/dist/web`，入口 `index-D_sHkjQx.js`。
- 部署：打包 `oa4rust-web-faed2b8.tgz`（md5 `8bdc8bf696aa7225f29c26ab7d58b3e5`）→ scp 到远端 `/tmp` → LF 部署脚本解压到 `web.incoming-<TS>` 校验入口后 `cp -a web web.bak-<TS>` 原子切换 → 清理旧临时目录。备份 `web.bak-20261227-164106`。
- 验证：`systemctl is-active oa4rust` = active；域名级回环冒烟：`/oa4rust/` 200（`<title>OA4Rust</title>`）、入口 `index-D_sHkjQx.js` 200 且远端/本地 md5 一致（`2bcffc28613fbdbb4adb8ca82bbb2f3a`）、SPA 路由 200、`/oa4rust-api/health` = `ok`、`authentication/captcha` 200、`authentication/who` 返回合法 JSON 信封。
- 回滚：`mv /usr/local/oa4rust/web /usr/local/oa4rust/web.bad && mv /usr/local/oa4rust/web.bak-20261227-164106 /usr/local/oa4rust/web`。
## 8. 三次重部：前端热更 `d4af76f`（2026-12-27 17:11）

- 触发：`d4af76fa3`（P0-1 收尾：草稿箱/文档/考勤明细/授权列表统一 `unwrapPage`、总数缺失不伪造、清理死门面 `countStarted`），仅前端改动。
- 构建：`pnpm --filter @oa4rust/desktop exec vite build` → 入口 `index-D3DTyN40.js`。
- 部署：`oa4rust-web-d4af76f.tgz`（md5 `d0e4ae658de70400edf1f53aa8e30be4`）→ 远端 `/tmp` → 同一 LF 原子切换脚本 → 备份 `web.bak-20261227-171151`。
- 验证：`systemctl is-active oa4rust` = active；域名级回环冒烟：`/oa4rust/` 200（`<title>OA4Rust</title>`）、入口 `index-D3DTyN40.js` 200 且远端/本地 md5 一致（`a2af6a01d0f9dd7461da1b8a3426b951`）、SPA 路由 200、`/oa4rust-api/health` = `ok`、`authentication/captcha` 200、`authentication/who` 返回合法 JSON 信封。
- 前端验证：`pnpm exec vitest run` 405 文件 / 2712 用例全过；`pnpm typecheck` 全过；vite build 成功。
- 回滚：`mv /usr/local/oa4rust/web /usr/local/oa4rust/web.bad && mv /usr/local/oa4rust/web.bak-20261227-171151 /usr/local/oa4rust/web`。
## 9. 后端重部 `a12a79b`：outbox 停机 90s 修复验证（2026-12-27 17:33–17:43）

- 触发：`a12a79b36`（automation outbox 停机信号改用 `send_replace`，修复 `watch::Sender::send` 无接收者时丢信号导致排空窗口等满 90s）。
- 构建：docker `rust:1.100.1-bookworm` 交叉编译 `cargo build --release --locked --bin oa4rust`，7m38s，产物 90,781,616 B，md5 `fb167fccc441432d64ed5ed87fc9b80e`。
- 部署：上传 `/tmp/oa4rust-new` → 备份 `/tmp/oa4rust.bak-20261227-173325` → `systemctl stop`（此时停的是**修复前旧进程**，仍耗时 90s，属预期）→ `install -m 0755` → `systemctl start`。
- 验证（修复后新进程）：
  - `systemctl restart oa4rust` 实测 **0s**（秒级完成，`pid_before=106203 → pid_after=107207`），`run.log` 无新增「未在排空窗口内退出」ERROR（历史 2 条为修复前旧进程记录）；
  - `systemctl is-active` = active；进程 exe md5 = `fb167fccc441432d64ed5ed87fc9b80e`（与构建产物一致）；`/health` 200 `ok`；
  - 域名级回环冒烟：`/oa4rust/` 200（`<title>OA4Rust</title>`）、入口 `index-D3DTyN40.js` 200、SPA 路由 200、`/oa4rust-api/health` = `ok`、`authentication/captcha` 200；
  - 回归单测：`cargo test -p processplatform_service_processing --lib t86_drain_tests` → 6 passed / 1 ignored（需 PostgreSQL）；新增 `worker_done_is_retained_without_receivers` 通过。
- 回滚：`systemctl stop oa4rust && install -m 0755 /tmp/oa4rust.bak-20261227-173325 /usr/local/oa4rust/oa4rust && systemctl start oa4rust`（注：旧二进制会恢复 90s 停机行为）。

## 10. 四次重部：前端热更 `0b4cf3c28`（2026-12-27 18:02）

- 触发：`0b4cf3c28`（P1 视觉统一：4 个桌面裸 `<table>` 全部迁至 `<DataTable>`，共享组件补行 Enter/空格键盘语义），仅前端改动。
- 构建：`pnpm --filter @oa4rust/desktop exec vite build` → 入口 `index-yh2IfXLx.js`。
- 部署：`oa4rust-web-0b4cf3c28.tgz`（md5 `59979b0ae79b5ae48bc44790eb893ee0`）→ 远端 `/tmp` → 同一 LF 原子切换脚本 → 备份 `web.bak-20261227-180200`。
- 验证：`pnpm exec vitest run` 406 文件 / 2714 用例全过；`pnpm typecheck` 全过；vite build 成功；`systemctl is-active oa4rust` = active；域名级回环冒烟：`/oa4rust/` 200（`<title>OA4Rust</title>`）、入口 `index-yh2IfXLx.js` 200 且远端/本地 md5 一致（`60d0eaa1c75cb232ee3d0a2d8e5d7d4d`）、SPA 路由 200（`/oa4rust/content/documents`、`/oa4rust/log/viewer`）、`/oa4rust-api/health` = `ok`、`authentication/captcha` 200、`authentication/who` 返回合法 JSON 信封。
- 回滚：`mv /usr/local/oa4rust/web /usr/local/oa4rust/web.bad && mv /usr/local/oa4rust/web.bak-20261227-180200 /usr/local/oa4rust/web`。

## 11. 五次重部：前端热更 `b38c2b5f1`（2026-12-27 18:14）

- 触发：`b38c2b5f1`（P1 旧 theme import 收敛至 `o2-design.css` 单一令牌源，补齐无障碍守卫与全局类；审计口径同步修正），仅前端改动，后端无改动。
- 构建：`pnpm --filter @oa4rust/desktop build` → 入口 `index-D-gPg5LU.js` / `index-CM_0TnwL.css`。
- 部署：`oa4rust-web-b38c2b5f1.tgz`（md5 `493eee75d102c4bfe274e1139a243773`）→ 远端 `/tmp` → 同一 LF 原子切换脚本 → 备份 `web.bak-20261227-181429`。
- 验证：`pnpm exec vitest run` 406 文件 / 2714 用例全过；`pnpm typecheck` 全过；vite build 成功；`systemctl is-active oa4rust` = active；域名级回环冒烟：`/oa4rust/` 200、入口 JS/CSS 200 且远端/本地 md5 一致（JS `094097268dc6e200eef8451fb8347108`，CSS `4d592502ba8fa06afe90de82dec03e04`）、SPA 路由 200、`/oa4rust-api/health` = `ok`、`authentication/captcha` 200、`authentication/who` 返回合法 JSON 信封。
- 回滚：`mv /usr/local/oa4rust/web /usr/local/oa4rust/web.bad && mv /usr/local/oa4rust/web.bak-20261227-181429 /usr/local/oa4rust/web`。
