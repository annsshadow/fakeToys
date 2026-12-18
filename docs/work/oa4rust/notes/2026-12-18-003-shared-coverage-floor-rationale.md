# shared 覆盖率地板维持 92.5 的决策依据（t308 结论）

- 日期：2026-12-18（文档补记：2026-12-18）
- 来源：t308（P0-4）的复核结论、t320 的文档化补记
- 范围：`.github/workflows/oa4rust-ci.yml` 的 `shared-coverage` job（只读核实，本次未改一行）
- 相关记录：[`2026-12-18-001-rust-coverage-traceability.md`](./2026-12-18-001-rust-coverage-traceability.md)

## 结论

**shared 家族行覆盖地板维持 92.5%。** 不降到 91（会放松 1.5pt），也不升到 93（余量小于插桩噪声）。
等家族口径实测稳定抬升后，再按 0.5pt 一档逐步上调。

## 两个口径

| 口径 | 命令 | 行数 | 行覆盖 | 含义 |
|---|---|--:|--:|---|
| 单 crate（**已废弃**） | `cargo llvm-cov -p shared --lib --summary-only` | 651 | 91.86% | C7 拆分后 `shared` 只剩 facade（`mock_client` / `testing` 等） |
| 家族四 crate（**门禁口径**） | `cargo llvm-cov -p shared -p shared_http -p shared_db -p shared_testkit --lib --summary-only` | 10622 | 93.07% | shared 系统全体：facade + HTTP 层 + DB 层 + testkit |

两个数字均为 2026-12-18 在 `rust:1.100-bookworm` 容器 + 本机 PostgreSQL 上实测（原始记录见
[`2026-12-18-001-rust-coverage-traceability.md`](./2026-12-18-001-rust-coverage-traceability.md) 的「实测」表）。

## 为什么 ratchet 必须用家族口径

- C7 把 shared 拆成 `shared_db` / `shared_http` / `shared_testkit`（外加 facade `shared`）。
  单 crate 命令只统计 `crates/shared/src`，拆分出去的三 crate 根本不在分母里。
- 分母对比：单 crate 651 行 vs 家族 10622 行，约 **94%** 的行不在单 crate 口径内。
  用 91.86% 去代表「shared 系统」的覆盖率，等于把绝大部分代码排除在门禁之外，
  门禁会对 3 个 crate 的覆盖回退完全失明。
- 因此「实测 91.86% 所以地板该是 91」是一条**口径错配**的推论：91.86% 与 92.5 比的是两套不同的分母。

## 为什么 91 和 93 都被拒

| 候选地板 | 对 93.07 的余量 | 判定 | 理由 |
|--:|--:|---|---|
| 91 | 2.07pt | **拒绝** | 等于把现有 92.5 放松 1.5pt，棘轮变松而不是变准 |
| 92.5（维持） | 0.57pt ≈ 60 行 | **保留** | 同 commit 上容器/CI 的工具链插桩差实测约 0.1pt，0.57pt 足以吸收噪声，又能在真回退时变红 |
| 93 | 0.07pt | **拒绝** | 余量小于插桩噪声，会让门禁随机变红（假红） |

## 本机无法复测（未伪造数字）

2026-12-19 在开发机（Windows，`x86_64-pc-windows-gnu`）尝试按 CI 口径复测，失败：

```
error[E0463]: can't find crate for `profiler_builtins`
  = note: the compiler may have been built without the profiler runtime
```

- 四个已装工具链（stable / nightly / 1.98.1 / 1.100.1）的 windows-gnu std 都没有
  `libprofiler_builtins*.rlib`，`-C instrument-coverage` 无法链接；
- 只有 stable / nightly 装了 `llvm-tools`，而工作区钉住的 1.100.1 没有；
- `rustup component add llvm-tools` 需要访问 `static.rust-lang.org`，本机网络不可达；
- 另试 nightly + `-Zno-profiler-runtime`，构建脚本产物无法执行（`不是有效的 Win32 应用程序 (os error 193)`）。

**所以本文的数字全部来自 2026-12-18 的既有实测记录，本次没有新实测值，也没有伪造任何数字。**
可复跑的路径是 CI 的 `shared-coverage` job（Linux + llvm-tools）。

## 已落地实现的核实（`oa4rust-ci.yml`，行号为 2026-12-18 复核时）

1. **地板是单一常量**（`:604-606`）：

   ```yaml
       env:
         # 家族口径行覆盖地板（百分比字符串，ratchet 与 summary 共用，避免两处漂移）。
         SHARED_COV_FLOOR: "92.5"
   ```

2. **覆盖率命令只有一处，且是家族四 crate**（`:636-643`）：

   ```yaml
         - name: Shared family line coverage (cargo llvm-cov -p shared + 3 拆分 crate)
           run: |
             set -euo pipefail
             # C7 拆分后 `-p shared` 只剩 facade（mock_client/testing 等 651 行），
             # 已不代表 shared 系统；家族四 crate 才是真实口径。
             DATABASE_URL=postgres://oa4rust:password@localhost:5432/oa4rust \
               cargo llvm-cov -p shared -p shared_http -p shared_db -p shared_testkit \
                 --lib --summary-only | tee /tmp/cov.txt
   ```

3. **ratchet 用该常量判定**（`:653-658`）：

   ```yaml
         - name: Shared family line coverage ratchet
           run: |
             set -euo pipefail
             LINE_PCT=$(awk '/^TOTAL/ {gsub(/%/,"",$10); print $10}' /tmp/cov.txt)
             echo "shared 家族行覆盖：${LINE_PCT}%  地板：${SHARED_COV_FLOOR}%"
             awk -v pct="${LINE_PCT}" -v floor="${SHARED_COV_FLOOR}" 'BEGIN { if (pct+0 < floor+0) { printf "::error::shared 家族行覆盖 %s%% 低于地板 %s%%\n", pct, floor; exit 1 } }'
   ```

4. **summary 每次运行都打印实测 / 地板 / 余量**（`:660-685`，`if: always()`）：
   `:676` 的 awk 输出 `- 实测：…%`、`- 地板：…%`、`- 余量：%.2fpt（负值即已回退到地板以下）`；
   缺 `/tmp/cov.txt` 时（`:681-684`）也打印 N/A 与地板，不再静默。

5. **口径是否混用：没有。** 全仓 workflow 里 `llvm-cov` 的实际调用只有 `:642` 一处（家族四 crate）；
   `-p shared` 仅作为家族命令的一部分出现（`:642`），其余出现都在注释/echo 文案里（`:15`、`:639`、`:667`）。
   单 crate 命令没有被任何 workflow 使用。

6. **判定触发条件**：ratchet 步骤没有 `if:`，因此在该 job 运行的所有触发上判定
   （PR 触及 `oa4rust/backend`、push 到 main/master、workflow_dispatch），与
   [`2026-12-18-001-rust-coverage-traceability.md`](./2026-12-18-001-rust-coverage-traceability.md)
   的决策记录 3 一致。

## 判据：下一次回退即红

- `TOTAL` 行的 Lines Cover（第 10 列）**< 92.5** ⇒ ratchet 步骤 `exit 1` ⇒ `shared-coverage` job 失败
  ⇒ 聚合 gate `oa4rust CI gate` 失败。
- 余量 = 实测 − 地板，job summary 每次都打印。
- 同一段 awk 的算术演示（构造的 TOTAL 行，容器内执行）：
  - 实测 93.07、地板 92.5 → `floor=92.5 exit=0`
  - 实测 91.86、地板 92.5 → `::error::shared 家族行覆盖 91.86% 低于地板 92.5%`，`exit=1`

## 后续

地板维持 92.5；等家族口径实测稳定抬升后，按 0.5pt 一档逐步上调（每档都要留下带日期的实测记录）。
