# Rust 覆盖率数字的可追溯性与棘轮口径（t286）

- 日期：2026-12-18
- 任务：t286（P1-1，来自 docs/work/cross/audits/2026-12-18-002-evolution-roadmap.md）
- 范围：`.github/workflows/oa4rust-ci.yml` 的 shared-coverage job、README 的覆盖率行、本文。

## 结论

- shared-coverage 现在在 **PR（仅触及 oa4rust/backend 时）、push 到 main/master、workflow_dispatch** 都跑，
  数字发布为 artifact `shared-coverage` 与 job summary；README 只引用它，不再人工转述。
- **棘轮口径已从「单 crate」改成「家族四 crate」，地板沿用 92.5%，并已扩到常态**
  （PR 触及 `oa4rust/backend` 时、push 到 main/master、workflow_dispatch 都判定）。
  旧口径在 C7 拆分（shared -> shared_db/shared_http/shared_testkit）后只剩 651 行 facade，
  实测 91.86% 已低于地板——那是口径失效，不是覆盖回退。
- 没有为了让门禁绿而改地板或改判据。

## 实测（rust:1.100-bookworm 容器，本机 postgres）

| 命令 | 行覆盖 | 耗时 |
|---|---|---|
| `cargo llvm-cov -p shared --lib --summary-only` | **91.86%**（651 行） | 57 s |
| `cargo llvm-cov -p shared -p shared_http -p shared_db -p shared_testkit --lib --summary-only` | **93.07%**（10622 行） | 70 s |

- 耗时可接受（含插桩构建；CI 有 cargo registry 缓存）。
- 单 crate 口径现在只覆盖 facade 自己剩下的代码（`mock_client.rs` / `testing.rs` 等 651 行），
  已不代表整个 shared 系统；家族口径（四 crate）才是 93.07%。

## 为什么家族口径可以当常态门禁（captain 决定，2026-12-18）

- 家族口径实测 93.07%，地板 92.5% ⇒ 余量 0.57pt ≈ 60 行。同 commit 上容器与 CI 的
  工具链插桩差实测约 0.1pt（原 1.98.1 时期双实测 92.02 / 91.93 也印证同量级），
  0.57pt 足以吸收噪声，又能在真回退（掉 60 行以上）时变红。
- 关键前提是**口径必须一致**：CI 与容器都跑同一条
  `cargo llvm-cov -p shared -p shared_http -p shared_db -p shared_testkit --lib`，
  不再拿单 crate 的 91.86% 与家族地板比。
- 因此棘轮不再是 dispatch 专属，已挂到 PR/push；数字仍发布为 artifact + job summary。

## 复跑方式

```bash
# 需要 Linux 容器（Windows GNU 工具链无 profiler_builtins）与可用的 PG
docker run --rm -v "$PWD:/work" -w /work/oa4rust/backend rust:1.100-bookworm bash -c '
  export PATH=/usr/local/cargo/bin:$PATH
  rustup component add llvm-tools-preview
  cargo install --locked cargo-llvm-cov --version 0.9.1
  export DATABASE_URL=postgres://oa4rust:password@<pg-host>:5432/oa4rust DATABASE_DIALECT=postgres
  cargo llvm-cov -p shared --lib --summary-only'
```

## 决策记录

1. 棘轮口径选 **shared 家族四 crate**（93.07%）。单 crate 只剩 651 行 facade，
   91.86% 已不代表 shared 系统。
2. 地板**不重钉**，沿用 92.5%：它本来就是按容器口径 93.28% 留 0.78pt 定的；
   换成家族口径后实测 93.07%，余量 0.57pt，仍是同一量级的保护强度，
   重钉地板只会变成「把地板降到刚好不红」。
3. 已扩到 PR/push 常态判定（此前 dispatch 一直红，是口径失效而非覆盖回退）。

## 2026-12-19 复核（t308）：为什么地板仍是 92.5、91 被拒绝

来源任务是 P0-4「shared 覆盖率地板与实测对齐（91.86 → 地板 91）」。复核结论是**不改地板**，
理由与证据如下。

### 1. 本机无法复测（如实记录，不引用旧数字当新实测）

在本机（Windows，x86_64-pc-windows-gnu）尝试按 CI 的口径测量：

```
cargo llvm-cov -p shared -p shared_http -p shared_db -p shared_testkit --lib --summary-only
```

失败原文：

```
error[E0463]: can't find crate for `profiler_builtins`
  = note: the compiler may have been built without the profiler runtime
```

- 四个已装工具链（stable / nightly / 1.98.1 / 1.100.1）的 windows-gnu std 都**没有**
  `libprofiler_builtins*.rlib`，`-C instrument-coverage` 无法链接；
- 只有 stable / nightly 装了 llvm-tools，而工作区钉的 1.100.1 **没有**；
- `rustup component add llvm-tools` 需要访问 static.rust-lang.org，本机网络不可达。

因此本次没有新的实测值。下文只用 2026-12-18 t286 记录的 CI 实测（93.07% / 10622 行），
并明确标注它是既有记录、不是本次复测。

### 2. 为什么不是 91

91 来自**单 crate** 口径的 91.86%（651 行 facade）。CI 的 ratchet 比的是**家族四 crate**
的 TOTAL（10622 行）。把家族地板设成 91 等于把现有 92.5 放松 1.5pt，与「让棘轮咬住」的目标相反。

### 3. 为什么不是 93

家族实测 93.07%，向下取整 93 只剩 **0.07pt** 余量，小于同一 commit 上容器/CI 的工具链插桩差
（本文上面记录约 0.1pt），会变成假红。0.57pt（地板 92.5）才是可用的余量。

### 4. 判据（下一次回退即红）

- 判定式（workflow 的 ratchet 步，`SHARED_COV_FLOOR=92.5`）：
  `TOTAL 行第 10 列（Lines Cover） < 92.5` ⇒ 该步 exit 1，`shared-coverage` job 失败，
  聚合 gate `oa4rust CI gate` 随之失败。
- 余量 = 实测 − 地板。summary 现在**每次运行都**打印「实测 / 地板 / 余量」，
  PR 与 push 上也可见，不再只在 dispatch 时才知道。
- 用构造的 TOTAL 行演示（同一段 awk，容器内执行）：
  - 实测 93.07、地板 92.5 → `floor=92.5 exit=0`
  - 实测 91.86、地板 92.5 → `::error::shared 家族行覆盖 91.86% 低于地板 92.5%`，`exit=1`

### 5. 本次实际改动

- `.github/workflows/oa4rust-ci.yml`：地板集中为 job 级 `SHARED_COV_FLOOR: "92.5"`（ratchet 与
  summary 共用，避免两处漂移）；summary 步改为始终打印实测/地板/余量（缺 cov.txt 时打印 N/A）；
  注释改成当前事实（口径=家族四 crate、实测 93.07、余量 0.57pt、为什么不是 91/93）。
  判定行为未变（仍是 < 92.5 即红）。
- `README.md`：覆盖率行的「棘轮地板待重钉」改为已复核不重钉，并指向本文。
- 未改测试、未加用例、未 git add/commit/push。

### 6. 需要 captain 决定的点

如果 P0-4 的本意是给**单 crate facade** 也钉一条地板（91），那应该是**新增第二条独立判定**
（两个口径分别钉），而不是把家族地板降到 91。本次没有擅自加第二条判定。
