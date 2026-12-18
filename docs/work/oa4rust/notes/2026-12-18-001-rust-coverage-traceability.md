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
