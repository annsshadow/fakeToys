# t246：跨列身份 OR 守卫的语义与覆盖强化

- 元数据补录（t267）：任务 t246 ｜ attempt 未记录（原台账未记录） ｜ 执行主体 未记录（原台账未署名） ｜ 日期 2026-12-23（:3） ｜ 父提交 未记录（原台账未声明） ｜ 判定 未记录（仅 GREEN 计数，无 verdict）

日期：2026-12-23 · 任务：t246（承接 t245 保留意见 / t188 ⑤）

## 改动（仅测试守卫，无业务逻辑改动）

`oa4rust/backend/tests/r656c_identity_resolution_contract.rs`：

1. **语义判据**：`six_legacy_sites_use_shared_identity` 不再做原始字符串 anchor 匹配，而是先用
   `code_only()` 去掉注释与字符串字面量，再要求代码里真实出现 `helper(` 调用点。
   新增反证 `identity_helper_must_be_called_not_mentioned`：注释里的 helper 名、字符串里的
   helper 名都不算。
2. **SQL 片段扫描**：`sql_segments()` 抽取每个 Rust 字符串字面量（普通串 / raw 串 / 跨行续行），
   `sql_tokens()` 做 SQL 词法（小写、保留 `$N`、`{…}`、字符串、`::`、`||`），
   `cross_column_or_segment()` 解析比较原子（`=` / `IN`，含函数包裹的左值）并在同一 RHS 身份 token
   重叠且两者之间存在 `OR` 时判定命中。覆盖：
   - 多行 OR、小写 `or`、反序；
   - `CAST($1 AS TEXT)` / `$1::text`；
   - `COALESCE(col, '') = COALESCE($1, '')`；
   - `IN ($1)` / `IN ($1, $2)`；
   - `'p_' || $1` 字符串拼接；
   - 括号分组。
3. **扫描范围**：从 `crates/` 扩到 `crates/` + `src/` + `tests/`（本守卫文件自我豁免，因为文件内
   含变异反证片段）。
4. **白名单 + 计数冻结**：`CROSS_COLUMN_WHITELIST` 记录路径后缀、冻结命中数与理由；命中数必须完全
   相等，新增例外或修掉旧例外都会失败。

## 发现（未在本任务修业务）

扩展扫描在 `crates/control/src/person.rs:53` 命中真实遗留：
`person_flag_clause` 仍用 `(id = $N) OR (unique_id = $N) OR (name = $N)` 解析人员 flag。
该函数服务管理端人员接口，改变解析语义属于业务修复，故白名单冻结为 1 并注明理由（t185 身份矩阵
已知遗留，需独立任务）。

## 验证

- 变异反证：`cross_column_or_bypass_variants_are_flagged` 覆盖上述 9 种绕过写法，全部命中（红）。
- 正常代码：`cross_column_or_normal_code_stays_green` 覆盖 7 种正常写法（不同占位符、AND、无关列、
  `<>`、`IS NULL`），全部不命中（绿）。
- 全仓扫描：6/6 通过（白名单计数 1 与 `person.rs:53` 一致）。
- 环境阻塞：HEAD 的 `src/main.rs:303` 存在未使用变量 `session`（`-D warnings` 下 bin 编译失败），
  与本改动无关；`cargo test --test r656c_identity_resolution_contract` 无法构建。
  改用容器内 toolchain `rustc --test` 独立编译运行同一文件（`CARGO_MANIFEST_DIR=/work/backend`），
  6 passed / 0 failed；`rustfmt --check` 通过。已在回报中把 HEAD 编译失败交给 captain 处理。

## 结果（t267 补录）

原台账无独立结果节，按「验证」节归纳（未新增读数）：r656c 定向 6 passed / 0 failed，`rustfmt --check` 通过；HEAD 的 bin 编译失败当时交由 captain 处理。

> 注（t267）：:41-44 的「HEAD main.rs:303 未使用 session 导致 bin 构建失败」已由 t250 复核为瞬时态且当前不存在（`cargo test --test r656c` 6 passed，见 2026-12-23-mcp-session-bin-build.md）。

## 遗留

- `control/src/person.rs:53` 的跨列 OR 仍在（白名单冻结 1）。
- `cargo test` 级别的验证要等 HEAD 的 bin 编译错误修复后重跑。
