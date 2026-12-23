# t294 oa4rust 秘密守卫 SKIP 语义修正

- 任务：t294
- attempt：ecad5545-469f-45de-9f83-a8ab8f8cc4ea
- 执行主体：oa-owner-2
- 日期：2026-12-23
- 父提交：2dda28da9（代码提交见 §2 之后的新提交）
- 判定：PASS

## 1. 依据

- t290 统一约定：SKIP 必须打印原因且不算通过（CI 可见）；命中不打印值或片段；白名单文件级并含理由与行号；扫描面统一 `git ls-files`；一处命中即失败；不做通用公网 IP/域名规则。
- t295 草图：真值检查拆成 `#[ignore]` 独立测试，默认显示 `ignored` 而不是静默绿；有真值时用 `--include-ignored`。
- 任务 t294：确认真值文件缺失场景、fmt/clippy、五段式台账。

## 2. 改动

- `oa4rust/backend/crates/secret_leak_guard/src/lib.rs`
  - 新增 `truth_value_skip_reason(values)`：真值为空时返回 SKIP 原因（列出候选文件），否则 `None`。
  - 新增 `line_of(text, needle)` 与 `pem_private_key_hit_lines` / `root_at_ip_hit_lines` / `jwt_hit_lines`：命中以 1-based 行号返回（PEM 报 BEGIN 行）；原 `*_hits` 保留为行数的薄封装，行为不变。
  - 更新模块文档与 `REAL_VALUE_FILES` 文档：命中统一 `文件:行: 规则名`，SKIP 不是通过。
- `oa4rust/backend/crates/secret_leak_guard/tests/secrets_leak.rs`
  - 结构规则测试 `no_secret_leaks` 不再包含真值逻辑：找不到仓库根时直接失败（原来 println 后返回），违规输出改为 `相对路径:行: 规则名`（不再输出真值来源之外的任何值/片段）。
  - 新增 `#[ignore] real_value_substring_no_leaks`：真值子串比对独立执行；被显式执行却没有真值文件时 panic「SKIP …（这条守卫没有执行，不是通过了）」。
  - 抽出 `for_each_text_file` 共用扫描循环；白名单（文件级、理由与行号）保持不变。

## 3. 验证

- RED：先加 `line_of` / `*_hit_lines` / `truth_value_skip_reason` 的单元测试，未实现时 `cargo test -p secret_leak_guard --lib` 编译失败（E0425 ×8：函数不存在）。
- GREEN：实现后 `cargo test -p secret_leak_guard --lib` = 3 passed / 0 failed（含行号精确断言与缺失真值原因断言）。
- 默认运行：`cargo test -p secret_leak_guard -- --nocapture` = lib 3 passed；集成 1 passed / 1 ignored，ignored 行打印原因（`ignored, 需要真值文件…`）。
- 有真值文件的本机：`cargo test -p secret_leak_guard -- --include-ignored --nocapture` = 2 passed / 0 failed，真值 3 个参与比对、扫描 8034 个文件、0 命中。
- 缺失场景（端到端）：HEAD 的临时 worktree（无真值文件）+ 本任务两个改动文件，`--include-ignored` 时 `real_value_substring_no_leaks` FAILED，panic 文本为 `SKIP 真值子串检查：… 都不存在或没有可解析的值（这条守卫没有执行，不是通过了）`；同次运行结构规则 1 passed。worktree 已删除。
- 门禁：`rustfmt --edition 2024 --check`（两个文件）exit 0；`cargo clippy -p secret_leak_guard --all-targets -- -D warnings` exit 0。

## 4. 结果

- 真值检查不再以「测试绿」掩盖未执行：默认输出显式 `ignored`（CI 日志可见），显式执行而缺真值文件时失败。
- 命中输出只含文件:行与规则名；扫描面、白名单（文件级+理由+行号）、一处命中即失败均保持不变。
- 未触碰 `.github/` 与 `shared_testkit`，不与其他任务的 CI 改动互相回退。

## 5. 遗留风险

- `oa4rust-ci.yml` 中守卫步骤的注释仍描述旧「真值文件缺失 → Skip」语义（`.github/` 不在本任务写域，需由 t288/t291 的 CI 批次同步）。
- `#[ignore]` 是 Rust 无原生 SKIP 状态下的等价手段：CI 默认只在输出里显示 `ignored`，不会因此变红；若要求缺失真值文件时 CI 硬失败，需由 CI 提供真值文件或改门禁（跨任务）。
- 「真值文件存在但全部是占位符」与「文件完全缺失」共用同一 SKIP 文案。
- 真值命中只报每文件首个命中行。
