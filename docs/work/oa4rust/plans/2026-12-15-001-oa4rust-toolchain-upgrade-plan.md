# oa4rust 工具链全面升级计划（D5：edition 2024 + SQLx 0.9 + SeaORM 2 + lopdf）

> 日期：2026-12-15 · 性质：可执行 plan（**只读证据，未改任何业务代码 / Cargo.toml，未 git commit / push / 切分支，未跑全量测试**）
> 决策依据：路线图 `docs/work/cross/research/2026-12-14-next-evolution/09-roadmap-final.md`（下称「路线图」）D5（:197-200）原推荐 (a) 只做 patch 级；**用户已拍板改为 (b) 直接全面升级**。路线图 §7 C28 风险行（:219）与 §8（:228-229）为硬约束来源。
> 线上证据：`docs/work/cross/research/2026-12-14-next-evolution/02-ecosystem-signals.md`（下称「生态信号」）S01（:27-33）、S03（:43-49）、B1（:317）、B2（:318）、B3（:319）、复查清单（:295-303）、补充情报方法说明（:307）。
> 现状证据：`03-oa4rust-opportunities.md`、`oa4rust/backend/Cargo.toml`、`oa4rust/backend/rust-toolchain.toml`、各 crate `Cargo.toml`、`Cargo.lock`、`security/rustsec-exceptions.toml`、`.github/workflows/oa4rust-ci.yml`、`.github/workflows/oa4rust-supply-chain.yml`。
> 口径：**所有版本号、路径、数字均带 `文件:行号`**；人日 / 时长为推断（路线图 §8 :229 明确「均为推断未实测」）。外部网页 `web_fetch` 受 SSRF 拦截（生态信号 :228 / :307），线上结论以官方页**搜索摘要**为准，凡未确证处显式标注。

---

## 0. 决策背景与三条硬约束

0. **目标版本**：Rust edition `2021 → 2024`、工具链 `1.98.1 → 1.100.x`、SQLx `0.8 → 0.9`、SeaORM `1.0（锁 1.1.20）→ 2.0`；lopdf 单独处置（见 §4）。收益是移除 `rustsec-exceptions.toml` 中 rsa 0.9.10 / libsqlite3-sys 0.30.1 两条 lockfile 例外（:4-15、:17-28），代价是路线图 :200 所列「1.99 ICE / rustfmt 1186 hunk / SQLx 动态 SQL 破坏性 / SeaORM 实体重生成」逐项验证。
1. **edition 迁移与工具链升级必须拆成两个独立提交 / 两个分支**（路线图 :219「edition 迁移与工具链升级拆两提交」；生态信号 B1 :317「因 1.99 起 Cargo 继承 default-features 行为变化 + 1.98.1 的 rustfmt 基线，两者必须分离」）。第一阶段在**当前 1.98.1** 上完成 edition 迁移，第二阶段再单独验证 1.100.x。
2. **先本地实测 ICE，不靠传闻**：1.99.0 触发 openapi crate ICE（`rust-toolchain.toml:4`、CI 注释 `oa4rust-ci.yml:42-45`）；1.100.1 是否修复本仓 ICE **线上无法确证**（生态信号 :297、:33），必须以本仓 workspace `cargo +1.100.1 check -p openapi` 实测为准（§2 阶段 2.0）。
3. **不把「SQLx 动态 SQL 破坏性」照抄成「全仓 79 处必改」**：实测本仓直接 SQL 走 `deadpool-postgres` 的 `client.query(&str,..)` / `client.execute(&str,..)`（`shared/src/crud.rs:134/:155-157`），`sqlx` 仅作传递依赖（SeaORM `sqlx-postgres` feature，`Cargo.toml:231`）、错误类型（`shared/src/error.rs:50` `Database(#[from] sqlx::Error)`）与日志开关（`shared/src/db/mod.rs:429/:1215` `.sqlx_logging(false)`）；全仓 `sqlx::query` / `query_as!` / `query_scalar` / `sqlx::raw_sql` **零命中**，`sqlx::Error` 命中 11 处（生产 10 + 测试 1，如 `shared/src/db/mod.rs:367/:386/:393/:396/:399/:1124/:1143`）。故 B2（:318）的 `SqlSafeStr`（0.9 仅接受 `&'static str`）**不直接命中本仓调用点**；清单（§3）的真实价值是 SeaORM 2 迁移与 SQL 注入面收敛，按此如实定位（路线图 :219 的「全仓检索」照做，但结论按实测修正）。

---

## 1. 升级前基线（阶段 0，先留档再动手）

在**当前 1.98.1 + edition 2021** 下记录可复现基线，任何后续阶段失败都以本基线为回滚锚点。

| 项 | 命令 | 基线来源（现门禁） |
| --- | --- | --- |
| 工具链 | `cd oa4rust/backend && rustc --version && cargo --version && cargo fmt --version` | `rust-toolchain.toml:5` = 1.98.1；`components` 含 rustfmt / clippy（:6） |
| 格式 | `cargo fmt --all -- --check` | `oa4rust-ci.yml:60` |
| 静态检查 | `cargo clippy --workspace --all-targets -- -D warnings` | `oa4rust-ci.yml:64`（基线 0 告警，:63） |
| 单元测试 | `cargo test --workspace --lib --no-fail-fast` | `oa4rust-ci.yml:139`（`--no-fail-fast` 理由 :131-135） |
| 定向门禁 | `cargo test --test quoted_key_guard` | `oa4rust-ci.yml:70`（守护 81 处 row.get panic / 115 处响应键，:68-69） |
| 启动存活 | `cargo build --bin oa4rust` 后按 `oa4rust-ci.yml:397-405` 的 /health 15s/30s 存活断言 | `oa4rust-ci.yml:399` |
| 依赖例外 | `python scripts/validate_rustsec_exceptions.py security/rustsec-exceptions.toml` + `cargo +1.88.0 audit --file Cargo.lock --db <pinned> --no-fetch --no-yanked --deny unsound $(python scripts/validate_rustsec_exceptions.py security/rustsec-exceptions.toml --print-args)` | `oa4rust-supply-chain.yml:56-61`；钉 1.88.0 + cargo-audit 0.22.2（:33-36） |
| 依赖树锚点 | `cargo tree --edges all -i rsa`、`cargo tree -i libsqlite3-sys`、`cargo tree -i lopdf` | `rustsec-exceptions.toml:13/:21/:39` 把 `cargo tree` 无输出作为「lockfile-only / 不可达」补偿控制 |

> 环境注意：单测需 `DATABASE_URL` / `DATABASE_DIALECT=postgres` / `RUST_MIN_STACK=67108864` / `RUST_LOG=warn`（`oa4rust-ci.yml:140-148`）；Windows 主线程 `/STACK` 与 Linux runner 栈差异见 :143-147。

---

## 2. 分阶段实施（每阶段单独提交、单独可回滚）

> 全部在**独立专项分支**进行（路线图 :219「独立分支」；用户约束：本 plan 不代为切分支 / commit，实施者执行）。**任何阶段不得夹带业务改动**（生态信号 B1 :317「不能与业务改动混在一起」）。

### 阶段 1 · edition 2024 迁移（工具链仍是 1.98.1）—— 提交 ①

- 1.1 根 `Cargo.toml` 的 `[workspace.package] edition = "2021"`（`Cargo.toml:176`）改为 `"2024"`；`rust-version = "1.85"`（:177）满足 edition 2024 最低要求（生态信号 S01 :32 / B1 :317）。
- 1.2 显式写死 edition 的 crate 单独改：`crates/base_core_project/Cargo.toml:5`、`crates/organization_assemble_control/Cargo.toml:5` 均为 `edition = "2021"`，不走 workspace 继承，漏改会形成 edition 混用。
- 1.3 跑 `cargo fix --edition --workspace --allow-dirty`（生态信号 B1 :317「`cargo fix --edition` 只能自动修一部分，靠 `rust-2024-compatibility` lint 组」），再人工核对官方列出的破坏点：RPIT 生命周期捕获 `use<..>`、`gen` 保留字、unsafe attributes / extern / 新 unsafe 函数、`static mut` 引用禁用、`if let` 与尾表达式临时值作用域、prelude 引入 `Future`/`IntoFuture` 同名冲突、match ergonomics、Cargo 键名统一（B1 :317）。
- 1.4 **预期 rustfmt 大 hunk**：1.99 vs 1.98.1 已实测相差 1186 hunk / 45 文件（`rust-toolchain.toml:3-4`）；edition 2024 会再叠加格式变化。本阶段**接受**格式大 diff，但必须与工具链升级分离，便于 `git revert` 单提交回滚。
- 验证：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace --lib --no-fail-fast`、`cargo test --test quoted_key_guard`（命令来源见 §1 表）、`git diff --stat` 确认仅 edition / 语法修复 / 格式。
- 回滚：`git revert <提交①>`；因工具链未变，回滚后 rustfmt 基线回到 `rust-toolchain.toml:5` 的 1.98.1，无版本漂移。

### 阶段 2 · 工具链升级 1.98.1 → 1.100.x —— 提交 ②（前置探针 2.0 不落盘）

- 2.0 **ICE 探针（先做，失败则停在 1.98.1 + edition 2024 组合）**：临时 `rustup toolchain install 1.100.1 && cargo +1.100.1 check -p openapi`（openapi crate 注册于 `Cargo.toml:267`，即 ICE 触发点，`rust-toolchain.toml:4`）。若复现 1.99.0 同款 SIGSEGV / stack overflow（CI 注释 `oa4rust-ci.yml:42-44`），则不升级工具链，只保留提交①，并记录探针结果到 `02-ecosystem-signals.md:297` 的复查项；线上 openapi-generator 曾有「Adapt Rust 1.100.x: fix lint error due to Never type」上游提交，但本仓 crate 是否同源未核实，**不作为可通过的依据**。
- 2.1 探针通过则改 `rust-toolchain.toml:5` `channel = "1.98.1" → "1.100.x"`（版本以探针实测的可编译 patch 为准；线上最新 1.100.1，发布 2026-11-27，生态信号 :29）。
- 2.2 同步核对 CI 钉版本注释（`oa4rust-ci.yml:42-45`）与 supply-chain 的 scanner 钉版（`oa4rust-supply-chain.yml:33-36`，钉 1.88.0 仅用于 cargo-audit / deny，**不必跟随升级**，保持审计工具稳定性）。
- 2.3 Cargo 行为变化复核：生态信号 B1 :317「Rust 1.99 起，2024 edition 包继承依赖的 `default-features` 覆盖 workspace 值」——本仓大量 `xxx.workspace = true`（如 `shared/Cargo.toml:9/:43`），需确认无 feature 意外增减。
- 验证：`cargo fmt --all -- --check`（新 rustfmt）、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace --lib --no-fail-fast`、`cargo test --test quoted_key_guard`、`cargo build --bin oa4rust` + 存活断言。
- 回滚：`git revert <提交②>` 恢复 `rust-toolchain.toml:5` 的 1.98.1；提交①（edition）保留，二者独立。

### 阶段 3 · SQLx 0.9 + SeaORM 2.0 升级 —— 提交 ③（建议同批，二者耦合）

- 3.1 改 workspace `sea-orm = "1.0"`（`Cargo.toml:231`）→ `2.0`；`crates/shared/Cargo.toml:13` `sqlx = "0.8"` → `"0.9"`，feature 维持 `runtime-tokio-rustls, postgres, macros, chrono`。注意 SeaORM 2 feature 名变化（生态信号 B3 :319「默认 feature 不再带 TLS；sea-orm-cli 仍带 native-tls 默认值需显式关闭」），用 `runtime-tokio-rustls` + `sqlx-postgres` 显式锁 TLS 后端（`Cargo.toml:231` 现状即如此）。
- 3.2 **实体重生成 + diff**：36 个含 `DeriveEntityModel` 的实体文件、分布 15 个 crate（实测，典型 `crates/organization_core_entity/src/entities/org_person.rs:4/:6`），是 SeaORM 2 的主要迁移面（路线图 :219「SeaORM 实体重生成」；生态信号 B3 :319「2.0 引入 dense entity 格式与 three-query loader」）。先 `cargo install sea-orm-cli` 对应版本，`sea-orm-cli generate entity --entity-format dense` 到临时目录，`diff` 现有实体，人工审阅后再合入，**不整目录覆盖**。
- 3.3 **SQLx 0.9 破坏性核对**：B2（:318）`query/query_as/query_scalar/raw_sql` 改 `impl SqlSafeStr`、仅 `&'static str` 实现。本仓无 `sqlx::query*` 直接调用（§0.3 实测），但 `sqlx::Error` 的 11 处使用（生产 10 + 测试 1，如 `shared/src/error.rs:50`、`shared/src/db/mod.rs:386`）、`.sqlx_logging(false)`（`shared/src/db/mod.rs:429/:1215`）需确认 0.9 API 兼容；`Cargo.lock` 中 sqlx 0.8.6 相关条目（:5570-5571/:5584/:5625/:5638/:5663/:5710/:5753）将整体换血。
- 3.4 迁移后按 §3 清单把动态 SQL 调用点纳入回归，尤其 `shared/src/crud.rs:111/:153` 这类公共 CRUD 与 A 类 32 处动态子句拼接。
- 验证：`cargo tree -i sqlx`、`cargo tree -i sea-orm` 确认单一 0.9 / 2.0 链，`cargo clippy --workspace --all-targets -- -D warnings`，`cargo test --workspace --lib --no-fail-fast`，`cargo test --test quoted_key_guard`，`cargo build --bin oa4rust`，`cargo +1.88.0 audit ...`（新 lockfile 必须过门禁）。
- 回滚：`git revert <提交③>` 恢复 `Cargo.toml:231` / `shared/Cargo.toml:13` / 实体 / `Cargo.lock`；SeaORM 实体 diff 单独留档便于二次审阅。

### 阶段 4 · lopdf / genpdf 独立处置 —— 提交 ④（独立，见 §4）

- 4.1 workspace `lopdf = "0.48"`（`Cargo.toml:269`，锁 0.48.0，`Cargo.lock:2975-2976`）已是 patched（>0.42，生态信号 S03 / `rustsec-exceptions.toml:39`），`crates/signature/Cargo.toml:20` 的 `lopdf.workspace = true` **无需升级**。
- 4.2 真正的漏洞链是 `crates/processplatform_assemble_surface/Cargo.toml:28` `genpdf = { version = "0.2.0", features = ["images"] }` → `Cargo.lock:2045-2046` genpdf 0.2.0 → `Cargo.lock:2957-2958` lopdf 0.26.0。按 `rustsec-exceptions.toml:39` 的 follow-up「replace genpdf or drop the export feature」二选一。
- 验证：`cargo tree -i lopdf` 确认无 0.26.0 链，`cargo +1.88.0 audit ... --deny unsound` 无 RUSTSEC-2026-0187 命中。
- 回滚：`git revert <提交④>`。

### 阶段 5 · 清理 rustsec 例外 + 收尾 —— 提交 ⑤

- 5.1 阶段 3 成功后，删除 `rustsec-exceptions.toml:4-15`（RUSTSEC-2023-0071 / rsa 0.9.10）与 `:17-28`（RUSTSEC-2026-0459 / libsqlite3-sys 0.30.1）两条（`:13` 与 `:26` 的 reason 明确以「升 sea-orm 2.x / sqlx 0.9」为前提）。**注意 :26 / :27 指出需 libsqlite3-sys ≥ 0.39.0 才修，须在 `cargo tree -i libsqlite3-sys` 确认新链已满足后再删，否则门禁会红**。
- 5.2 阶段 4 成功后，删除 `:30-41`（RUSTSEC-2026-0187 / lopdf 0.26.0；注意其 `expires = 2026-12-30`，:38，是三条中最早到期的，最紧迫）。
- 5.3 校验脚本 `scripts/validate_rustsec_exceptions.py` 对空 / 精简例外文件的容忍度（`oa4rust-supply-chain.yml:56-57` 先 validate 再 `--print-args`）。
- 验证：`python scripts/validate_rustsec_exceptions.py security/rustsec-exceptions.toml`、完整 supply-chain 门禁、§1 全表复跑。
- 回滚：`git revert <提交⑤>` 恢复例外条目（若依赖升级保留，恢复例外只是临时掩盖，需同步评估）。

---

## 3. `format!` 拼接 SQL 全清单（路线图 :219 要求「全仓检索」）

检索口径：`oa4rust/backend` 下全部 `.rs`，排除 `target/`、测试文件与测试目录，匹配 `format!` 且含 SQL 关键字并去除错误信息 / URL / metrics 噪声 → **生产代码 67 处，分布 16 个 crate**（含测试的全仓命中 146 处；本清单只列生产）。这些是 `deadpool-postgres` 调用（非 sqlx，§0.3）；改造优先级按「SQL 注入面 / SeaORM 2 迁移碰到的概率」排序，不按 SQLx 0.9 直接破坏性排序。

### A 类 · 动态 WHERE / ORDER BY / 列名 / 谓语拼接（最高优先，改「白名单枚举 + 绑定参数」）

以「动态子句特征」正则（`WHERE {}` / `ORDER BY {}` / `where_clause` / `cond` / `col` / `set_parts` / 谓语常量等）复核，在 67 处中命中 **32 处**；下表按主题合并列出行号（含脚本未匹配但同属动态列拼接的 `endpoints_person2.rs:547`、`shared/src/crud.rs:97/:123`），未逐处展开的以行号列表给出。

| # | 位置 | 现状 | 改造方向 |
| --- | --- | --- | --- |
| 1 | `crates/attendance_assemble_control/src/lib.rs:2762` | `WHERE {} ... ORDER BY {}` 拼条件与排序列 | 条件走固定表达式，`ORDER BY` 列走 `match` 白名单 |
| 2 | `crates/attendance_assemble_control/src/lib.rs:2830` | 同上 | 同上 |
| 3-12 | `crates/attendance_assemble_control/src/lib.rs:3805/:3862/:3922/:3975/:4028/:4082/:4139/:4196/:4253/:4311` | statisticshow 十条 `WHERE {} ... ORDER BY {}` | 抽公共白名单函数，值全部 `$n` 绑定 |
| 13 | `crates/cms_assemble_control/src/lib.rs:337/:355` | `format!(" WHERE {}", where_clause)` | 预定义 clause 常量表，禁外部拼串 |
| 14 | `crates/cms_assemble_control/src/lib.rs:434/:450` | `format!(" WHERE {}", filter_only)` | 同上 |
| 15 | `crates/cms_assemble_control/src/lib.rs:9215` | `WHERE {where_sql}` | 白名单 + 绑定 |
| 16 | `crates/organization_assemble_control/src/u2_helpers.rs:297` | `SELECT {cols} FROM {table} ...` | cols / table 走常量白名单 |
| 17 | `crates/organization_assemble_control/src/u2_misc.rs:467` | `WHERE {cond}` | 白名单枚举 |
| 18 | `crates/organization_assemble_control/src/u2_person.rs:971` | `WHERE {total_cond}` | 白名单枚举 |
| 19 | `crates/organization_assemble_express/src/endpoints.rs:544` | `SELECT COUNT(*) ... {where_clause}` | 白名单 + 绑定 |
| 20 | `crates/organization_assemble_express/src/endpoints_person2.rs:547` | `SELECT {select} ...` | 固定 select 常量 |
| 21 | `crates/personal/src/u2.rs:882/:916/:921` | `COALESCE(...) LIKE ${}` / `WHERE {}` / 动态 where_clause | 绑定参数 + 白名单 |
| 22 | `crates/processplatform_assemble_surface/src/lib.rs:26394` | `WHERE {where_clause}` | 白名单 + 绑定 |
| 23 | `crates/processplatform_assemble_surface/src/lib.rs:28154` | `WHERE {where_clause}` | 同上 |
| 24 | `crates/processplatform_assemble_surface/src/lib.rs:28337/:28339` | `"{col}" IS NOT NULL` | 列名白名单校验 |
| 25 | `crates/shared/src/crud.rs:111/:124-130` | `SELECT 1 FROM {} WHERE id = $1{}` + UPDATE `set_parts.push(format!("{db}=${}", ...))`（:97/:123） | 公共 CRUD：表名 / 列集合走 spec 白名单，值走绑定；改动波及所有调用方，优先加回归 |
| 26 | `crates/attendance_core_entity/src/lib.rs:295` | `DELETE FROM x_attendance_record WHERE {RECORD_OWNER_PREDICATE}` | 谓语常量改为固定 SQL 片段白名单 |
| 27 | `crates/general_core_entity/src/lib.rs:771/:1050` | `DELETE FROM x_general_file/x_general_invoice WHERE {CREATOR_OWNER_PREDICATE}` | 同上 |
| 28 | `crates/general_assemble_control/src/lib.rs:92` | `SELECT {owner_column} FROM {table} WHERE id = $1` | 列名 / 表名白名单 |

### B 类 · 表名 / 固定常量列插值（其余 ~35 处，低风险但需审阅来源）

- `crates/attendance_assemble_control/src/lib.rs:230` `FROM {table}`；`:5171/:5213` `DELETE FROM {} WHERE id = $1`；`:5197` `SELECT creator_person FROM {}`；`:7566` `DELETE FROM {} WHERE 1 = 1`（detail_table）。
- `crates/cms_assemble_control/src/lib.rs:504` DELETE table；`:9056/:9075` `FROM {table} WHERE id = $1 AND deleted_at IS NULL`；`src/queryview_u4.rs:542` 同型。
- `crates/cms_core_entity/src/lib.rs:512` `UPDATE {table} SET deleted_at = NOW()`；`crates/general_core_entity/src/lib.rs:93`；`crates/hotpic_assemble_control/src/lib.rs:42`；`crates/hotpic_core_entity/src/lib.rs:47`；`crates/organization_core_entity/src/lib.rs:50`；`crates/processplatform_service_processing/src/lib.rs:767` 均为 `SELECT EXISTS(SELECT 1 FROM {table} WHERE id = $1) AS row_exists` 同型。
- `crates/file_assemble_control/src/lib.rs:5878` `format!("{U2_SHARE_SELECT} WHERE id = $1")`（常量拼接）；`crates/organization_assemble_control/src/u2_helpers.rs:98/:177/:194/:210/:227`（table / cols）；`crates/organization_assemble_control/src/u2_org.rs:736/:747/:986/:997`（GROUP_TABLE / ROLE_TABLE 常量）；`crates/processplatform_assemble_surface/src/lib.rs:76/:111/:25229/:25295/:26817`；`crates/processplatform_service_processing/src/u2.rs:399`；`crates/shared/src/crud.rs:153`。

> 说明：B 类多数 `{table}` 来自代码内常量或按业务分支赋值的可信字符串，注入风险低于 A 类；但 SeaORM 2 迁移若把这些调用改为 `sea_orm` 查询，会直接撞上 B2 的 `SqlSafeStr` 约束（生态信号 :318），届时须改为 `&'static str` 常量 + bind。本阶段仅登记，不强制全部改写。

---

## 4. lopdf 单独处置（不做「直接升 lopdf」）

- **结论**：lopdf **本身不需要升**。workspace `lopdf = "0.48"`（`Cargo.toml:269`）→ 锁 0.48.0（`Cargo.lock:2975-2976`）已 > 0.42 patched 线（`rustsec-exceptions.toml:39`）；`crates/signature/Cargo.toml:20` 复用该版本处理不可信 PDF 解析 / 签名，是补偿控制（:40）。
- **漏洞来源**：`crates/processplatform_assemble_surface/Cargo.toml:28` 的 `genpdf = "0.2.0"` → `Cargo.lock:2045-2046` → `Cargo.lock:2957-2958` lopdf 0.26.0。`rustsec-exceptions.toml:39` 已核实 genpdf 0.2.0（2021-06-17）仍是最新、fork genpdfi 0.2.7 仍 pins lopdf ^0.26，无 patched 升级链；genpdf 只做 PDF 生成（字体 / 段落 / 图片），不暴露 `lopdf::Document::load*`，攻击面不可达。
- **两条处置路径（择一，实施前需产品确认 PDF 导出是否必需）**：
  - (a) 替换 genpdf：改用不依赖 lopdf 0.26 的 PDF 生成库或自实现最小导出，彻底移除 0.26.0 链；
  - (b) 下线 PDF 导出功能（若无人使用），删除 `genpdf` 依赖与其调用点。
- **不要做**：把 `genpdfi 0.2.7` 当作「升级修复」——它仍 pins lopdf ^0.26（:39），换名不换漏洞。
- 该例外 `expires = 2026-12-30`（`rustsec-exceptions.toml:38`），是三条中最先到期，**优先级高于其他两条**；若阶段 4 来不及，须在到期前续期重 triage（沿用 :39 的「再续 30 天」范式），不得静默过期。

---

## 5. 风险登记表（路线图 :219 四项逐条）

| 风险 | 触发条件 | 证据 | 应对 |
| --- | --- | --- | --- |
| openapi crate ICE | 工具链上 1.99.0 / 1.100.x 编译 `openapi`（`Cargo.toml:267`）触发 SIGSEGV / stack overflow | `rust-toolchain.toml:4`、`oa4rust-ci.yml:42-45`；1.100 修复状态未确证（生态信号 :297 / :33） | 阶段 2.0 先本地探针；失败则工具链停在 1.98.1，仅交付 edition 提交①；记录到复查清单（生态信号 :297） |
| rustfmt ~1186 hunk | edition 2024 / 工具链切换触发全仓格式变化 | `rust-toolchain.toml:3-4`（1.99 vs 1.98.1 = 1186 hunk / 45 文件） | 迁移与升级拆提交（:219 / B1 :317）；大 diff 单提交可 `git revert`；CI 格式门禁 `oa4rust-ci.yml:60` 作判定 |
| SQLx 0.9 破坏性 | 0.9 的 `SqlSafeStr` 不接受运行时 `&str`；本仓无 `sqlx::query*` 直接调用（§0.3），但 SeaORM 2 迁移可能引入 | 生态信号 B2 :318；本仓 `sqlx::Error` 11 处（生产 10 + 测试 1，如 `shared/src/error.rs:50`、`shared/src/db/mod.rs:386`）、`.sqlx_logging(false)`（`shared/src/db/mod.rs:429/:1215`） | 阶段 3 先核对错误类型 / 日志 API，再按 §3 清单回归；若新增 `sqlx::query*`，用 `&'static str` 常量 + bind，不用 `format!` |
| SeaORM 实体重生成 | 2.0 dense entity / three-query loader 使生成实体结构变化 | 生态信号 B3 :319；36 个实体 / 15 crate（实测，典型 `crates/organization_core_entity/src/entities/org_person.rs:4/:6`） | 临时目录生成 → `diff` 人工审阅 → 分批合入，不整目录覆盖（§3.2 阶段 3） |
| 供应链门禁红 | 新 lockfile 仍有 rsa / libsqlite3-sys 受影响版本，或例外误删 | `rustsec-exceptions.toml:26-27` 需 libsqlite3-sys ≥ 0.39.0；`oa4rust-supply-chain.yml:56-61` | `cargo tree -i` 确认新链满足条件后再删例外；例外分两条提交（阶段 5），可单独 revert |

---

## 6. 验证命令总表（按阶段复用）

- `cd oa4rust/backend && rustc --version && cargo --version` —— 工具链确认
- `cargo fmt --all -- --check` —— 格式门禁（`oa4rust-ci.yml:60`）
- `cargo clippy --workspace --all-targets -- -D warnings` —— lint + 类型检查（`oa4rust-ci.yml:64`）
- `cargo test --workspace --lib --no-fail-fast` —— 单元测试（`oa4rust-ci.yml:139`，env 见 :140-148）
- `cargo test --test quoted_key_guard` —— 定向门禁（`oa4rust-ci.yml:70`）
- `cargo build --bin oa4rust` + /health 15s/30s 存活断言 —— 启动回归（`oa4rust-ci.yml:397-405`）
- `cargo tree --edges all -i rsa` / `cargo tree -i libsqlite3-sys` / `cargo tree -i lopdf` / `cargo tree -i sqlx` / `cargo tree -i sea-orm` —— 依赖链确认（`rustsec-exceptions.toml:13/:21/:39`）
- `python scripts/validate_rustsec_exceptions.py security/rustsec-exceptions.toml` 与 `--print-args` —— 例外校验（`oa4rust-supply-chain.yml:56-57`）
- `cargo +1.88.0 audit --file Cargo.lock --db <pinned> --no-fetch --no-yanked --deny unsound <IGNORE_ARGS>` —— 供应链门禁（`oa4rust-supply-chain.yml:59-61`；scanner 钉版 :33-36 保持不动）
- `cargo +1.100.1 check -p openapi` —— ICE 探针（阶段 2.0，版本以线上最新 1.100.1 / 生态信号 :29 为起点）

---

## 7. 范围与顺序建议

1. **关键路径**：阶段 1（edition）→ 阶段 2（工具链，含 ICE 探针）→ 阶段 3（SQLx + SeaORM）→ 阶段 5（清两条 rustsec 例外）。
2. **可并行 / 独立**：阶段 4（lopdf / genpdf）与 1-3 无依赖，且例外 2026-12-30 最早到期（`rustsec-exceptions.toml:38`），**可与阶段 1 并行先做**，不必等工具链。
3. **不可颠倒**：edition（提交①）必须在工具链（提交②）之前；实体 diff 审阅（阶段 3）必须在清理 rustsec 例外（阶段 5）之前。
4. **人日**：路线图 :200 判「至少季度级」，本 plan 不细拆人日（§8 :229 口径：时长均为推断未实测）；建议按「阶段 4 → 阶段 1 → 阶段 2 → 阶段 3 → 阶段 5」推进，每阶段单独 PR / 单独回滚。
