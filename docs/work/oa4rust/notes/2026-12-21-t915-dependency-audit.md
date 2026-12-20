# oa4rust 依赖安全巡检（t915）

- 日期：2026-12-21（工作树取证时间：2026-12-20）
- 工具：`cargo-audit 0.22.2`（本机已装，离线数据库可用）；`deny.toml` 只配许可证/来源（RustSec 由 cargo-audit 负责）。
- 命令：`cargo +1.100.1 audit --json --file Cargo.lock`（lockfile 611 个依赖，advisory DB 1663 条，2026-12-19 更新）。

## 1. 扫描结果

`vulnerabilities.found = true, count = 1`；另有 3 条 `unmaintained`（informational）。

## 2. 分类

### 2.1 有修复版（漏洞类）

| crate | 当前 | 公告 | 修复版 | 是否真被调用 | 影响面 |
|---|---|---|---|---|---|
| `libsqlite3-sys` | 0.30.1 | RUSTSEC-2026-0459 / CVE-2026-119375（bundled SQLite < 3.54 可返回未初始化页缓存内存） | `>=0.39.0`（rusqlite 0.41） | **否**：`cargo tree -i libsqlite3-sys --workspace` 在当前目标上「nothing to print」，它只在 Cargo.lock 里，不在实际构建图 | 无（本构建不链接该 crate） |

### 2.2 无修复版（unmaintained，informational）

| crate | 版本 | 公告 | 依赖链（cargo tree -i 实测） | 是否真被调用 | 处置 |
|---|---|---|---|---|---|
| `chrono` | 0.4.45 | RUSTSEC-2026-0543（unmaintained，替代 jiff/time） | attendance、auth、calendar 等多处直接依赖 | **是** | 文档约束 + 待办（引擎大面积依赖，不在本单大改） |
| `ttf-parser` | 0.25.1 | RUSTSEC-2026-0192（unmaintained，替代 skrifa） | `ttf-parser ← owned_ttf_parser ← ab_glyph ← processplatform_assemble_surface`（字体渲染/PDF） | **是**（间接） | 文档约束 + 待办（需上游 ab_glyph/printpdf 换实现） |
| `unsafe-libyaml` | 0.2.11 | RUSTSEC-2024-0449（unmaintained） | `unsafe-libyaml ← serde_yaml ← oa4rust`（**dev-dependencies**） | 只在测试里 | 待办（测试依赖，可择机换 serde_yaml_ng/saphyr） |

## 3. 最小缓解

本轮**未改代码**。理由：
- 唯一的真实漏洞（libsqlite3-sys）**在当前构建图里不可达**，不需要缓解，也不该为了消一条 lockfile 记录去动依赖（可能需网络/连锁升级）。
- 其余三条是 `unmaintained`（informational，非漏洞），且没有可禁用的特性或可加的输入校验能“修掉”；真正能做的是运行时约束与监控。
- 已写下的运行时约束：`ttf-parser` 只解析仓库内嵌入的字体资源（不经用户上传的字体）；`serde_yaml` 仅测试期使用。

## 4. 待办

1. 下次有网络/有库轮次：`cargo update -p libsqlite3-sys`（或升级 `rusqlite`）让它离开 Cargo.lock，并在 `cargo audit` 后复核。
2. `ttf-parser`：跟踪 `ab_glyph` / `printpdf` 是否换到 `skrifa`/`fontations`。
3. `chrono`：评估 `jiff`/`time` 替代的成本（大面积）。
4. `serde_yaml`（dev）：换 `serde_yaml_ng` 或 `saphyr`。
5. 把 `cargo audit` 接入 CI（若尚未有）。

## 5. 门禁

| 命令 | 退出码 |
|---|---|
| `cargo check --workspace --all-targets` | SKIP（零代码改动，如实标注；上一次该命令为 0） |
| `node scripts/check-docs-integrity.mjs` | 0 |
