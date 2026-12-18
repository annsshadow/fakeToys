# Rust 覆盖率数字的可追溯性与棘轮口径（t286）

- 日期：2026-12-18
- 任务：t286（P1-1，来自 docs/work/cross/audits/2026-12-18-002-evolution-roadmap.md）
- 范围：`.github/workflows/oa4rust-ci.yml` 的 shared-coverage job、README 的覆盖率行、本文。

## 结论

- shared-coverage 现在在 **PR（仅触及 oa4rust/backend 时）、push 到 main/master、workflow_dispatch** 都跑，
  数字发布为 artifact `shared-coverage` 与 job summary；README 只引用它，不再人工转述。
- **棘轮地板（92.5%）只在 dispatch 判定**：2026-12-18 实测当前值 **91.86%**，已低于地板，
  挂到 PR/push 会立刻红。地板是 C7 拆分（shared -> shared_db/shared_http/shared_testkit）
  之前的旧口径，需要 captain 重新钉基线后才能扩到常态。
- 没有为了让门禁绿而改地板或改判据。

## 实测（rust:1.100-bookworm 容器，本机 postgres）

| 命令 | 行覆盖 | 耗时 |
|---|---|---|
| `cargo llvm-cov -p shared --lib --summary-only` | **91.86%**（651 行） | 57 s |
| `cargo llvm-cov -p shared -p shared_http -p shared_db -p shared_testkit --lib --summary-only` | **93.07%**（10622 行） | 70 s |

- 耗时可接受（含插桩构建；CI 有 cargo registry 缓存）。
- 单 crate 口径现在只覆盖 facade 自己剩下的代码（`mock_client.rs` / `testing.rs` 等 651 行），
  已不代表整个 shared 系统；家族口径（四 crate）才是 93.07%。

## 为什么暂不设 PR 门禁

- 任务要求：门槛设为硬门禁前必须确认实测值有足够余量。当前 91.86% < 92.5%（单 crate），
  家族口径 93.07% 也只剩 0.57pt 余量，都不足以直接当 PR 硬门禁。
- 因此 PR 只产出并记录数字，不设门禁；dispatch 保留既有棘轮。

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

## 待 captain 决定

1. 棘轮口径选哪个：只 facade（91.86%，现状）还是 shared 家族四 crate（93.07%）？
2. 选后者的话地板怎么重钉（93.07 只剩 0.57pt，建议先看台账约定再定）。
3. 在此之前 dispatch 的棘轮会一直红，这是已知状态，不是本任务引入的回归。
