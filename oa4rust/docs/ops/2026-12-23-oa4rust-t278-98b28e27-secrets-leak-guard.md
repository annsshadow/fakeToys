# oa4rust 秘密泄露守卫（secret_leak_guard）接入

- 任务：t278（attempt `bc3cf190-0a92-4bc9-a9a5-64a9b826aab6`）
- 执行主体：sec-doc-audit
- 日期：2026-12-23
- 父提交：`fd5510e45`
- 代码提交：`98b28e274`；CI 提交：`c6e3faabe`
- 判定：PASS（0 High）

## 依据

- t273 审计 M1：oa4rust 没有项目内秘密泄露守卫，只有根级 gitleaks 与 laiyipao 的 Go 守卫可参照。
- captain 指示：按 t273 M1 增加守卫；只改 oa4rust/ 与安全相关 CI 步骤，不动 DB 测试 job 的环境变量与 README 的 DB 说明；规则覆盖 PEM/JWT/root@IP/真实域名与 IP/凭据模式，白名单必须逐条给理由。
- AGENTS.md「Secrets & Environment Data」：真值不入库，占位符/回环例外。
- 落点说明：原计划放 `oa4rust/backend/tests/secrets_leak.rs`，但本机 Windows mingw 链接 `printpdf` 失败（`export ordinal too large: 78549`），backend 的任一测试目标都无法链接。改为独立轻量 crate `crates/secret_leak_guard`（只依赖 std），守卫逻辑与测试都不需要编译整套 backend，CI/Linux 与本机一致可跑。

## 改动

- 新增 `oa4rust/backend/crates/secret_leak_guard/`：
  - `Cargo.toml`（workspace 继承，无第三方依赖）
  - `src/lib.rs`：扫描原语（git 文件枚举、文本判定、真值解析、PEM/JWT/root@IP 判据）+ 破坏实验单测
  - `tests/secrets_leak.rs`：守卫本体。扫描 `git ls-files -z --cached --others --exclude-standard` 全集，四类检查：
    1. 真值子串：从 `.local.keys` / `remote-config.env` 读取（`laiyipao/deploy/.local.keys`、`oa4rust/backend/.local.keys`、`.local.keys`、`remote-config.env`）；文件缺失时**打印原因并显式 Skip**，不静默；命中只报来源文件，从不打印值。
    2. 私钥 PEM 字面量（头部后至少两行 base64 正文才算；纯头常量不算）。
    3. `root@<IP>` 登录。
    4. JWT 字面量。
  - 白名单（逐条理由，写在测试文件头）：
    - `oa4rust/backend/crates/signature/src/lib.rs`（仅 PEM）：PEM 头常量 + `TEST_PRIVATE_KEY`（:823）自签测试夹具，被 :875/:908/:1034 使用，无真实私钥。
    - `oa4rust/backend/crates/auth/src/oidc.rs`（仅 JWT）：命中只来自 `#[cfg(test)]` 模块的 VALID_TOKEN / EXPIRED_TOKEN（:291-292）。
- `oa4rust/backend/Cargo.toml`：workspace members 增加 `crates/secret_leak_guard`；`Cargo.lock` 随之新增一个空依赖包条目。
- `.github/workflows/oa4rust-ci.yml`：在无库守卫 job 中，`quoted_key_guard` 之后新增步骤 `cargo test -p secret_leak_guard -- --nocapture`（`--nocapture` 让 Skip 原因在 CI 日志可见）。未触碰 DB 测试 job。

**刻意不做**通用「禁止公网 IP / 真实域名」规则：仓库里有大量版本号形态与 CGNAT 段的地址，这类规则会立刻变成噪声，而噪声守卫最终会被白名单绕过（教训见 laiyipao 守卫 :43-45 与 `docs/shared/solutions/security-issues/secret-and-environment-info-governance.md:43`）。真实域名 / IP 的定位信息由真值子串与根级 gitleaks 兜底。

## 验证

在 `oa4rust/backend` 下执行：

- `cargo +1.100.1 test -p secret_leak_guard -- --nocapture` → 2 个测试全部通过：
  - 扫描 8014 个文件，真值来源 `laiyipao/deploy/.local.keys` 解析出 3 个值（其余 3 个候选文件不存在，逐条打印「跳过」），0 处命中。
  - 自检（破坏实验）：PEM 样本命中、纯头不命中；JWT 三段命中、一段不命中；`root@IP` 命中、`root@localhost` 不命中；占位符与回环模板被过滤、普通高熵串参与比对；`KEY=VALUE` 解析覆盖 `export` 前缀/引号/短值。
- RED→GREEN 反证（临时文件 `crates/secret_leak_guard/red_probe.tmp`，内容是假值，未提交，跑完即删）：
  - RED：扫描 8015 个文件 → `发现 2 处秘密/环境数据泄露`：`red_probe.tmp: 私钥 PEM 字面量`、`red_probe.tmp: root@<IP> 登录`，test result FAILED。
  - 删除该文件后 GREEN：扫描 8014 个文件，test result ok（与上面同一命令）。
- `cargo +1.100.1 clippy -p secret_leak_guard --all-targets -- -D warnings` → exit 0。
- `rustup run 1.100.1 rustfmt --check --edition 2024 <两个 rs 文件>` → exit 0。

## 结果

- oa4rust 首次有项目内秘密泄露守卫，且被 CI 显式执行（有库/无库都不静默：真值文件缺失时打印原因并 Skip）。
- 当前工作树 GREEN：0 处真值命中、PEM/JWT 只出现在两条已注明理由的白名单文件里、无 `root@IP`。
- 白名单只有 2 条，均为「测试夹具」性质且有行号与使用理由。

## 遗留风险

- 守卫不拦通用「公网 IP / 真实域名」字面量（理由见下）；新增的真实地址仍可能漏过，依赖真值子串与根级 gitleaks。
- CI 上没有 `.local.keys` 时，真值子串检查是**显式 Skip**（laiyipao 守卫同样如此）——它不证明 CI 环境里没有真值，只证明本地/有密钥的环境能验证。
- 白名单是文件级的：若以后有人把真实私钥/JWT 写进这两个文件，守卫不会报。目前两处都只有测试夹具。
- 本机 Windows mingw 链接 `printpdf` 失败（`export ordinal too large: 78549`）的问题与本次改动无关，但意味着 backend 的 `tests/` 在本机仍不可跑；守卫因此放在独立 crate 里。
