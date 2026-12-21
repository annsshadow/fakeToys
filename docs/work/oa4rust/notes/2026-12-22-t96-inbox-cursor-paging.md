# t96 消息收件箱游标分页（offset 跳条修复）

## 现象与根因
移动端消息中心按 `GET /message/assemble/communicate/message/inbox/paging/{page}/size/{count}` 的 `OFFSET` 分页续页。
在读取第 1 页（20 条）后若顶部插入一条新消息，整表按 `create_time DESC` 下移一位，第 2 页 `OFFSET 20` 会漏掉原第 2 页首行并重复一条；同 `create_time` 时缺少 id tie-breaker，并列顺序不稳定。

## 证据（文件:行号）
- 后端旧实现：`oa4rust/backend/crates/message_assemble_communicate/src/lib.rs:2627-2696`，`ORDER BY m.create_time DESC LIMIT $1 OFFSET $2`，参数 `&[&limit,&offset,&actor]`。
- 移动端旧分页：`oa4rust/mobile/src/services/index.ts:618-619` `listMine: (count = 20, page = 1) =>`；`oa4rust/mobile/src/pages/message/message.vue:165-191` `loadMore` 按 `page+1` 请求。
- 复现路径：消息中心加载首页（满 20 条）→ 收到/插入一条更新的消息 → 点「加载更早的消息」→ 原先第 2 页首条消息被跳过、且末条重复。

## 修复（RED→GREEN，两笔独立提交）
1. 后端 `ec6555d57`：
   - 复用 `shared::db::keyset::KeySet` 约定（cursor = 上一页末行 id），定义 `INBOX_KEYSET` 为 `(m.create_time DESC, m.id DESC)`；`Query` 读 `?cursor=`，非空时走 keyset 谓词并将 offset 归零，空 cursor 保留旧 offset 分页兼容；非法游标（>128 字节或含非白名单字符）400。
   - 迁移 `128_message_inbox_keyset.sql` / `128_message_inbox_keyset_rollback.sql`：`(COALESCE(create_time,'') DESC, COALESCE(id,'') DESC) WHERE deleted_at IS NULL` 复合部分索引。
   - 带库 RED→GREEN 测试 `tests_u2.rs::u2_tests::t96_inbox_cursor_paging_no_skip_on_new_message`：首插新消息后续页不跳条/不重复、同 create_time 按 id DESC 稳定、非法游标 400、不存在游标空页、旧 offset 兼容。
   - 附带修复 `dto/message_row.rs:72` 的 DTO 契约测试在 CRLF 检出的工作树上把续行 `\\\r\n` 解析成空别名的问题（仅测试工具归一化换行，断言不变）。
2. 移动端 `278740cdd`：
   - `services/index.ts` 新增 `listMineByCursor: (count = 20, cursor?: string)`，URL 带 `?cursor=${encodeURIComponent(cursor)}`；保留 `listMine` 原签名与 R519 契约。
   - `message.vue` 新增 `cursor = ref('')`，`load()` / `loadMore()` 满页时记录末行 id、短页清空；顺序续页走 `listMineByCursor`，显式跳页退回 `listMine`；失败不推进游标，`retryFailedPage` 复用同一游标重试。
   - 新增 `message.cursor.test.ts`（4 用例，含顶部插入新消息续页不跳条、失败重试复用游标、尾页清空游标），并给 `message.pagination.test.ts` harness 补 `cursor` ref（既有断言未改）。

## 验证
- 后端（Linux 容器 `oa4rust-t115-rust`，rustc/cargo 1.100.1，`CARGO_TARGET_DIR=target-linux`，`DATABASE_URL=postgres://postgres:postgres@172.17.0.7:5432/oa4rust_t96`，无自定义 RUSTFLAGS/linker）：
  `cargo test -p message_assemble_communicate --lib` → 95 passed; 0 failed；`cargo fmt --all -- --check` 绿。
- 移动端：`node D:/WORKSPACE/fakeToys/oa4rust/node_modules/vitest/vitest.mjs run` → 144 files / 1014 tests passed；`node .../typescript/bin/tsc --noEmit` 绿。
- 未覆盖：H5/真机端与后端联调（需运行服务与真实会话），此项为未验证。

## 遗留风险
- 旧客户端不带 cursor 仍走 offset 分页，跳条问题仅在升级后的移动端消除；服务端兼容旧调用是刻意保留。
- 本次未运行全后端 workspace 测试（仅受影响 crate + fmt），也未部署迁移到共享库（仅 scratch DB `oa4rust_t96`）。
