# oa4rust t358 — testing.rs rustfmt 门禁修复台账

- 项目：oa4rust
- 任务：t358（修复 t340 独立验收 t297 的唯一失败项）
- 日期：2026-12-23
- 写域：oa4rust/backend/crates/shared_testkit/src/testing.rs、oa4rust/docs/ops/2026-12-23-db-required-ci.md、本文件
- 提交：6e690a644（格式修复）；本文件所在提交（台账）
- 状态：已完成

## 1. 依据

- t340 独立验收结论：t297（16aaf2de6 / 31ed5e5c3）功能逻辑、20 passed 与三项变异均通过，唯一失败为 rustfmt 门禁；隔离快照在 `rustfmt 1.11.0-stable --edition 2024` 下报告 testing.rs 三处新 diff。
- 主树检查：`git status` 中 testing.rs 无他人未提交改动；主树 `rustfmt 1.10.0-stable --edition 2024 --check` 对同一文件给出同样的三处 diff，故按既有版本配置重新格式化即可，不改功能逻辑。
- 16aaf2de6 已被后续引用，不改写历史，采用追加提交。

## 2. 改动

- `oa4rust/backend/crates/shared_testkit/src/testing.rs`：
  - `test_pool()` 中 `dbname` 折叠 `if p.is_empty() { "oa4rust" } else { p }` 为单行（3 行减至 1 行）；
  - `send()` 与 `send_request()` 内 `use axum::http::{header, Request};` 恢复为 `{Request, header}`（两处）。
- `oa4rust/docs/ops/2026-12-23-db-required-ci.md`：末尾追加 t358 修复记录（不改原五段式结论）。
- 全量差异为 3 insertions / 7 deletions，无无关行改动。

## 3. 验证

- RED：`rustfmt --edition 2024 --check oa4rust/backend/crates/shared_testkit/src/testing.rs` 修复前 exit 1，输出上述三处 diff；与 t340 隔离快照 3 处一致。
- GREEN：`rustfmt --edition 2024 --check` 同一文件 exit 0。
- `cargo clippy -p shared_testkit --all-targets --no-deps -- -D warnings`：exit 0。
- `cargo test -p shared_testkit --lib`：**20 passed / 0 failed / 0 ignored**（与 t297 自报一致）。
- `git diff --cached --check`：无空白错误；未使用 Docker，未触碰浏览器令牌或其他子项目。

## 4. 结果

t297 的 rustfmt 门禁失败已闭环；功能逻辑零改，真实计数 20/0/0，clippy 与 rustfmt 均通过。历史提交 16aaf2de6/31ed5e5c3 保持原样，修复以追加提交 6e690a644 落地。

## 5. 遗留风险

1. 本地工具链为 `rustfmt 1.10.0-stable`，t340 隔离快照为 `1.11.0-stable`；两者对这三处输出一致，但后续 rustfmt 小版本升级仍可能引入新的格式差异。
2. 有库分支（t297 RED③ true 路径）与 t340 原记录一致，本地无库未覆盖，由 CI 真库环境覆盖。
3. t297 其余遗留风险（RED② 依赖不可达回环地址与 libtest 过滤器名、子进程耗时、`ENV_LOCK` 覆盖范围）不变。
