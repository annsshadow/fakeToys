# 全 workspace clippy `-D warnings` 基线：已经是 0，无需修复（t533）

- 日期：2026-12-19
- 性质：只读基线验证 + 记录。**零代码改动**（本 note 之外未写仓库）。

## 1. 基线命令与原文

```
cd oa4rust/backend
cargo +1.100.1 clippy --workspace --all-targets -- -D warnings
```

结果：**EXIT=0**，日志里 `^error` 行 **0** 条，末行 `Finished dev profile [unoptimized + debuginfo] target(s) in 1m 13s`。
（完整日志在本轮临时目录，未入库。）

## 2. 分诊表

没有任何 clippy lint warning，因此没有可修复项：

| crate | 规则 | 位置 | 处置 |
|---|---|---|---|
| （无） | （无） | （无） | — |

`allow` 计数：**0**（没有加任何 `#[allow]`）。

## 3. 非 lint 的 manifest 警告（不影响门禁，仅记录）

clippy 输出里另有 cargo 的「未使用依赖」提示，例如：

```
warning: unused dependency `md5`
  --> crates/processplatform_service_processing/Cargo.toml:22:1
help: consider removing the dependency on `md5`
warning: `query_service_processing` (manifest) generated 2 warnings
```

它们不是 clippy lint（不加 `-D warnings` 的判据），本轮不改（删依赖属另一类清理，且可能与在途改动冲突）。

## 4. 其余门禁

| 命令 | 退出码 |
|---|---|
| `cargo +1.100.1 check --workspace --all-targets` | 0 |
| `cargo +1.100.1 fmt --check` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |

## 5. 结论

全 workspace 在 `-D warnings` 下本来就是干净的（此前只对 surface 单 crate 跑过，本单补上了全量证据）。没有需要修复的 warning，也没有需要 filed allow 的误报。

未碰 `.local.keys`，未 git add/commit/push。
