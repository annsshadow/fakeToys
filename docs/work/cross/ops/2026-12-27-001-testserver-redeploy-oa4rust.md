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

## 12. 六次重部：审批闭环 `766d549d1` 前后端同步（2026-12-27 20:24）

- 触发：`766d549d1`（发起流程可列可发起流程、指定审批人、表单与首个任务同事务落库；审批/驳回可携带表单修正；退回生成发起人补正任务、补正后回到原审批人；撤回/终止同步取消在办任务并写流转记录；待办/已办/我发起的支持分页与流转查看；新增 `oa-general-approval` 通用申请流程）。
- 后端构建：Linux release 二进制 `oa4rust`（MD5 `2404435342d2f8b8af335ce3485e3f5b`，90,855,568 B），与源码一致；仅测试模块文件在构建后有改动，不进入二进制。
- 前端构建：`pnpm build` → 入口 `index-B0h1MWe1.js` / `index-CM_0TnwL.css`；web 包 `oa4rust-web-766d549d1.tgz`（MD5 `8e428c9884f0ed322c9ec04f0c74ff95`）。
- 迁移：上传并随服务启动应用 `129_backfill_calendar_createor_not_null.sql`、`130_general_approval.sql`（及各自 rollback 文件）；启动日志 `migrations: 2 applied, 130 already applied (skipped)`，数据库 `schema_migrations` 最新记录为 130。
- 部署：备份 `/usr/local/oa4rust/oa4rust.bak-20261227-202455`、`/usr/local/oa4rust/web.bak-20261227-202455`；替换二进制与 web，`systemctl start oa4rust` 后 `active`。
- 本地验证：后端真库测试 `processplatform_service_processing` 389 passed、`processplatform_assemble_surface` 826 passed（0 failed / 0 ignored）；前端 `vitest run` 406 文件 / 2714 用例全过，`pnpm typecheck`、`pnpm build` 通过。
- 部署验证：`systemctl is-active` = active；`/health` 200 `ok`；远端二进制与 `/proc/<pid>/exe` MD5 均等于本地 `2404435342d2f8b8af335ce3485e3f5b`；域名回环 `/oa4rust/` 200（`<title>OA4Rust</title>`），入口 JS `index-B0h1MWe1.js` 200 且远端/本地 MD5 一致（`6dda93de7c054b9c3ba864b7ce10bf8e`），CSS `index-CM_0TnwL.css` 200 MD5 `4d592502ba8fa06afe90de82dec03e04`；`/oa4rust/login`、`/oa4rust/approval/todo`、`/oa4rust/approval/started`、`/oa4rust/approval/start`、`/oa4rust/approval/done` 均 200；`/oa4rust-api/health` = `ok`、`authentication/captcha` 200、`authentication/who` 合法 JSON 信封；未登录访问 `/oa4rust-api/processplatform/service/processing/startable` 与 `/approvers` 均 401，确认新路由已注册。启动后 15 分钟内 `journalctl` 无 panic/ERROR。
- 真实接口冒烟（测试服已有管理员账号，仅只读查询 + 一条自建测试单）：`startable` 200 且含 `oa-general-approval`；`approvers?name=` 200 返回候选；`POST work` 200 `formSaved=true` 生成 work/task；任务详情 `formData.reason` 与提交一致；发起后流转记录含「提交申请」；`POST work/v3/retract` 200 `retracted=1`；撤回后 work 状态 `retracted`，流转记录含「撤回」「提交申请」。测试单停留在已撤回终态，不进入任何待办。
- 观察：Cookie 会话写请求缺少站点 `Origin` 时返回 403，属 CSRF 中间件预期行为；接口冒烟通过显式携带公开站点 Origin 完成（非绕过，未改动安全配置）。
- 回滚：后端 `systemctl stop oa4rust && install -m 0755 /usr/local/oa4rust/oa4rust.bak-20261227-202455 /usr/local/oa4rust/oa4rust && systemctl start oa4rust`；前端 `mv /usr/local/oa4rust/web /usr/local/oa4rust/web.bad && mv /usr/local/oa4rust/web.bak-20261227-202455 /usr/local/oa4rust/web`。数据库 129 仅回填非空约束、130 仅新增默认流程定义，回滚二进制不要求回滚迁移。
- 边界：本次只验证审批主链路最小闭环（发起 → 待办详情 → 撤回）；审批通过/驳回/退回补正在本地真库测试覆盖，测试服接口冒烟未使用他人账号推进任务；组织账号、消息通知、考勤、日历、文件、内容、会议、工作台等其他模块闭环仍待后续审计与重构。

## 13. 七次重部：站内通知消费 + P0/P1 断点修复 `6a28b4cb2` 前后端同步（2026-12-27 21:35）

- 触发：`6a28b4cb2`（站内通知 `x_message_instant` 列表/未读/已读闭环；回收站门面与写后刷新；头像 404；内容审核退回文案；考勤申诉刷新；日历误删写调用修复；下载 URL SDK 化、账号分页 total、团队负责人写回、组织详情错误口径）。另含已推送的 `7e27dbb8a` 日历月网格刷新。
- 后端构建：docker `rust:1.100.1-bookworm` release 二进制 `oa4rust`（MD5 `889458a2bdfa064cd5057ba5235f554a`，90,883,920 B），与 `/tmp/oa4rust-new` 一致。
- 前端构建：`pnpm build` → 入口 `index-f1fz49Pp.js`（MD5 `ceb48ce16af8a5ac23815dee0529854b`）/ `index-CM_0TnwL.css`；web 包 `oa4rust-web-6a28b4cb2.tgz`（MD5 `a638faf09580224df45a817a32e7e9a6`）。
- 部署：备份 `/usr/local/oa4rust/oa4rust.bak-20261227-213530`、`/usr/local/oa4rust/web.bak-20261227-213530`；停止服务 → 安装二进制 → 原子切换 web → 启动；`systemctl is-active` = active，`/proc/<pid>/exe` 与二进制 MD5 一致；启动日志 `migrations: 0 applied, 132 already applied (skipped)`、无 ERROR/panic。
- 本地验证：`message_assemble_communicate` 真库 98 passed；桌面 `pnpm typecheck` 与 `vite build` 通过；全量 vitest 297/298 文件、1801/1801 用例通过（唯一失败为 `e2e/approval-flow.spec.ts` 被 vitest 收集，属 Playwright 文件，非业务用例）。
- 域名回环冒烟：`/oa4rust/`、`/oa4rust/login`、`/oa4rust/approval/todo`、`/oa4rust/workbench/messages`、`/oa4rust/recycle`、`/oa4rust/personal` 均 200，`<title>OA4Rust</title>`，入口 JS 远端/本地 MD5 一致；`/oa4rust-api/health`、`authentication/captcha`、`authentication/who` 均 200；未登录访问两个新站内通知端点均 401。
- 真实接口冒烟（管理员会话，不回显凭据/域名）：`instant/notice/unread/count` 返回 2 条；`instant/notice/paging/1/size/20` 返回 2 条审批 SLA 超时自动化通知（此前生产端已写 `x_message_instant` 但前端无消费）；`POST instant/notice/read` 返回 `updated=2`，随后未读数为 0；`/recycle/list` 正常返回真实回收项。
- 回滚：后端 `systemctl stop oa4rust && install -m 0755 /usr/local/oa4rust/oa4rust.bak-20261227-213530 /usr/local/oa4rust/oa4rust && systemctl start oa4rust`；前端 `mv /usr/local/oa4rust/web /usr/local/oa4rust/web.bad && mv /usr/local/oa4rust/web.bak-20261227-213530 /usr/local/oa4rust/web`。本轮无新增迁移。
- 边界：管理员通知已读冒烟会改变管理员站内信已读态（2 条 SLA 超时通知），属测试服可接受状态变化；其余模块仍待后续审计与重构。

## 14. 八次重部：内容审核分页 + 考勤/日历/公告/设置/个人中心闭环 `b0e0b5f45` 前后端同步（2026-12-28）

- 触发：`0270661d6`（内容审核服务端真分页与筛选闭环）、`44692ca56`（日历读写门面收敛）、`ad6197b30`（公告/设置/个人中心门面收敛与密码错误中文化）、`0deea269f`（考勤申诉分页与明细/请假/申诉/导出门面收敛）、`b0e0b5f45`（桌面日历读写统一到单一事件源）。
- 后端构建：docker `rust:1.100.1-bookworm` release 二进制 `oa4rust`（MD5 `6191f9d36184852a8cd16981aea31600`，90,902,448 B，ELF），与源码一致；日志 `migrations: 0 applied, 132 already applied (skipped)`，无新增迁移。
- 前端构建：`pnpm --filter @oa4rust/desktop build` → 入口 `index-DXMCewq_.js`（MD5 `f34b6fc3ba466cc554e42573c6284296`）/ `index-CM_0TnwL.css`（MD5 `4d592502ba8fa06afe90de82dec03e04`）；web 包 `oa4rust-web-b0e0b5f45.tgz`（MD5 `fa22dd0dfb69f01aa686c72c4835555b`）。
- 部署：`TS=20261228-003828`，备份 `/usr/local/oa4rust/oa4rust.bak-20261228-003828` 与 `/usr/local/oa4rust/web.bak-20261228-003828`；停止服务 → 安装二进制 → 解压并原子切换 web → 启动；`systemctl is-active` = active，重启耗时约 0s，启动日志 migrations / single-instance / static frontend / listening 均正常且无新增 ERROR/panic。
- 部署验证：`/health` 200 `ok`；远端二进制与 `/proc/<pid>/exe` MD5 均等于本地 `6191f9d36184852a8cd16981aea31600`；域名回环 `/oa4rust/`、`/oa4rust/calendar`、`/oa4rust/attendance`、`/oa4rust/content/review`、`/oa4rust/personal`、`/oa4rust/login`、`/oa4rust/approval/todo` 均 200（`<title>OA4Rust</title>`），入口 JS/CSS 200 且远端/本地 MD5 一致；`/oa4rust-api/health`、`authentication/captcha`、`authentication/who` 均 200；未登录访问 `/oa4rust-api/attendance/appeal/list?page=1` 返回 401。
- 真实接口冒烟（管理员会话，不回显凭据/域名）：`GET /attendance/appeal/list?page=1&size=20` 200 且含 `count/size` 分页信封；`PUT /document/filter/list/1/size/20` 200 返回真实文档行；`POST /document/filter/list/1/size/20/manager` 200 返回含 `category_name` 的审核行；`PUT /calendar_assemble_control/event/list/filter` 200 返回真实日历事件；`GET /message/assemble/communicate/instant/notice/unread/count` 200 返回 `{"count":0,"person":"admin"}`（本轮只读，未改数据）。
- 本地验证：`cargo check --workspace --tests` 通过；`attendance` 12 单测 + `r597b_appeal_status_fix` 2 真库契约全绿；`cms_assemble_control` 469 单测 + R600 3 契约全绿；桌面 `pnpm typecheck`、`pnpm build`、297 文件 / 1801 用例（排除 Playwright 文件）全过。
- 回滚：后端 `systemctl stop oa4rust && install -m 0755 /usr/local/oa4rust/oa4rust.bak-20261228-003828 /usr/local/oa4rust/oa4rust && systemctl start oa4rust`；前端 `mv /usr/local/oa4rust/web /usr/local/oa4rust/web.bad && mv /usr/local/oa4rust/web.bak-20261228-003828 /usr/local/oa4rust/web`。本轮无新增迁移，回滚只换二进制/静态目录。
- 边界：未做登录后 UI 全流程 E2E；`AttendanceApp` 高级配置/游标族剩余直连、`JPushApp` 直连、后端 `LIMIT 200` 与 501/占位面收敛仍见审计 §7.8 遗留项。

## 15. 九次重部：#570 恢复与最终闭环 `2dbf210d2` 测试服部署（2026-12-28）

- 触发与来源：最终集成提交 `2dbf210d2`（`fix(oa4rust): sync attendance field inventory snapshot with real COUNT contract`），汇总 #570 恢复（`64a13e90d`、`e767581b0`、`8c98f670e`）及本轮分页/门面/后端闭环与文档同步；部署触发时间戳 `TS=20261228-144744`（UTC）。来源证据：t10 最终发布记录（oa-release，仅记录非敏感字段）。PR #690 保持 **OPEN**，待全量 CI（含 `security-regression`）全绿后再合并；本次部署产物已从该集成提交构建，未回退 #570 恢复项。
- 后端构建：Linux release 二进制 `oa4rust`，MD5 `6350285e538cf660c8c5ed1221566c87`，与源码提交一致。
- 前端构建：`pnpm --filter @oa4rust/desktop build` → 入口 `index-CYdlxGAU.js` / `index-CM_0TnwL.css`（CSS 与 §14 一致，JS 为本轮新入口）。
- 部署与备份：备份 `/usr/local/oa4rust/oa4rust.bak-20261228-144744` 与 `/usr/local/oa4rust/web.bak-20261228-144744`；按 §14 流程停止服务 → 安装二进制 → 解压并原子切换 web → 启动（不覆盖配置/凭据，凭据仅由部署环境注入）。
- 部署验证：`systemctl is-active` = active；`/health` 200 `ok`；远端二进制与 `/proc/<pid>/exe` MD5 均等于本地 `6350285e538cf660c8c5ed1221566c87`；域名回环 `/oa4rust/` 与 SPA 路由、入口 JS/CSS 均 200，入口文件名为 `index-CYdlxGAU.js` / `index-CM_0TnwL.css`；`/oa4rust-api/health`、`authentication/captcha`、`authentication/who` 均 200；未登录访问 `/oa4rust-api/attendance/appeal/list?page=1` 返回 401（门禁未回退）。全程仅使用占位符域名，不回显真实域名/IP/凭据。
- 冒烟与边界：本机完成 P0 冒烟（`/health` + 回环 + API 401 + 二进制 MD5）；PR #690 未合并，CI 全绿仍待最终确认；登录后 UI 全流程 E2E 与逐页独立验收见 t12（测试服独立验收工程师），本部署记录不替代该验收。501/legacy_success/SKIPPED 剩余项与 owner/期限沿用 `docs/work/oa4rust/audits/2026-12-28-001-oa4rust-live-endpoint-inventory-audit.md` §2.4，未将生成式 SKIPPED 计为通过。
- 回滚：后端 `systemctl stop oa4rust && install -m 0755 /usr/local/oa4rust/oa4rust.bak-20261228-144744 /usr/local/oa4rust/oa4rust && systemctl start oa4rust`；前端 `mv /usr/local/oa4rust/web /usr/local/oa4rust/web.bad && mv /usr/local/oa4rust/web.bak-20261228-144744 /usr/local/oa4rust/web`。本轮无新增迁移，回滚只换二进制/静态目录；不触碰配置/密钥。
