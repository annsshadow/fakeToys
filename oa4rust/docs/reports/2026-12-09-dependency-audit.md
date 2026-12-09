# 依赖漏洞清零与安全审计（t4）

- 日期：2026-12-09
- 任务：t4 依赖漏洞清零与安全审计（第二轮企业级交付）
- 基线：main 05afb53ec（含 t1–t13 交付与 t7 七维终审报告）
- 结论：**npm 侧 7 项告警修复 6 项、1 项书面豁免；Rust 侧 3 项漏洞全部有豁免记录（其中 2 项仅存在于 lockfile、不参与编译），另修复 3 个 yanked 依赖；串行全量门禁全绿。**

## 1. 方法与数据来源

| 工具 | 版本/数据源 | 覆盖 |
| --- | --- | --- |
| pnpm audit | pnpm 11.25.0 / node v24.20.0，npm advisory DB | 整个 pnpm workspace（desktop、ui、sdk、apis、locales、mobile） |
| cargo audit | cargo-audit 0.22.2，RustSec advisory-db（当前最新 master） | backend/Cargo.lock |
| OSV querybatch | api.osv.dev，crates.io 生态 | Cargo.lock 全部 644 个包，交叉核对 RustSec 未收录的 GHSA |
| OSV query | api.osv.dev，npm 生态 | 逐项核对 npm 告警的 GHSA/CVE 与修复版本 |

说明：终验报告提到的「GitHub 30 个漏洞」来自 Dependabot 告警列表，该列表需要 GitHub 认证；本环境既无 `gh` 也无 GitHub token，无法读取。因此本报告以本地可复现的 RustSec + OSV + npm advisory 数据全量重建，按「包 × 公告」计项；Dependabot 按 manifest × 依赖路径计条，数字口径不同，不逐条对应。凡本地扫描器能命中的项均已处置。

## 2. npm（pnpm audit）

审计前：7 项（4 high、3 moderate、0 critical）。审计后：**1 项 high（书面豁免，见 §5）**。

| 包 | 版本 | 严重度 | 公告 | 处置 | 处置后 |
| --- | --- | --- | --- | --- | --- |
| ws | 8.21.0 | high | GHSA-37g9-w4hg-h9qr / CVE-2026-140009（无界自动 pong 响应导致内存耗尽） | pnpm override 抬升 | 8.23.0 |
| @intlify/shared | 11.4.16 | high | GHSA-9qc3-h48f-7h96 / CVE-2026-144408（sanitizeTranslatedHtml 未闭合属性值绕过） | pnpm override 抬升 | 11.4.24 |
| @intlify/core-base | 11.4.16 | high | 同上 | pnpm override 抬升 | 11.4.24 |
| @intlify/shared | 11.4.16 | moderate | GHSA-786j-gfwp-vhm5 / CVE-2026-144406（escapeParameter 净化器遗留开放元素） | pnpm override 抬升 | 11.4.24 |
| @intlify/core-base | 11.4.16 | moderate | 同上 | pnpm override 抬升 | 11.4.24 |
| terser | 5.51.2 | moderate | GHSA-6jpm-p5cq-9q44 / CVE-2026-140012（输入 sourcemap 的 sourcesContent 泄漏源码） | pnpm override 抬升 | 5.51.3 |
| @vue/server-renderer | 3.4.21 | high | GHSA-g2v6-rqmx-r4w6（属性名黑名单缺 CR，SSR 序列化 XSS） | **豁免**（§5.1） | 3.4.21（保持 pin） |

另：@intlify 的 XSS 公告（GHSA-7356-3q55-jvxm / CVE-2026-144407）也由同一批 11.4.24 覆盖。

清单变更：`oa4rust/pnpm-workspace.yaml` 的 overrides 由按精确版本改为按受影响区间（`@intlify/*@<11.4.22`、`vue-i18n@<11.4.22`、`ws@<8.23.0`、`terser@<5.51.3` → 11.4.24 / 8.23.0 / 5.51.3），`oa4rust/pnpm-lock.yaml` 同步更新。

## 3. Rust（cargo audit + OSV）

审计前（RustSec 最新库）：3 项漏洞、3 个 yanked 包（serde/serde_core/serde_derive 1.0.229）、9 条 unmaintained 提示。
处置后：**3 项漏洞均有不超过 30 天的豁免记录，0 项未豁免；0 个 yanked；9 条 unmaintained 仍为提示（策略允许的可见告警，非漏洞）。**

| 包 | 版本 | 公告 | CVSS（OSV） | 可达性 | 处置 |
| --- | --- | --- | --- | --- | --- |
| libsqlite3-sys | 0.30.1 | RUSTSEC-2026-0459 / CVE-2026-119375 / GHSA-72w2-rjgg-q729 | CVSS:4.0 AV:L…VC:H | **仅 lockfile**：无 workspace crate 启用 sqlx sqlite feature（生产库为 PostgreSQL），`cargo tree -i libsqlite3-sys` 无输出 | 新增豁免（§5.3） |
| lopdf | 0.26.0 | RUSTSEC-2026-0187 / GHSA-6fj4-rcr3-r7rr（深层嵌套 PDF 对象栈溢出） | 7.5（AV:N/AC:L/A:H） | genpdf 只写 PDF、从不解析不可信 PDF；不可信 PDF 解析在 crates/signature 的 lopdf 0.47 | 保留既有豁免（§5.2，2026-12-30 到期） |
| rsa | 0.9.10 | RUSTSEC-2023-0071 / CVE-2023-49092 / GHSA-c38w-74pg-36hr（Marvin 时序侧信道） | 5.9（AV:N/AC:H/C:H） | **仅 lockfile**：经 sqlx-mysql 进入，mysql feature 未启用；生产密钥操作用 ring | 续期豁免（§5.3） |

yanked 修复：`cargo update -p serde -p serde_core -p serde_derive`，1.0.229 → 1.0.230。

unmaintained 提示（cargo audit `informational_warnings = ["unmaintained"]`，不阻断）：adler、chrono、encoding、lzw、rusttype、stb_truetype、stdweb、ttf-parser、unsafe-libyaml。均为第三方历史链，非本轮引入；修复需要替换上游依赖，记录为后续工作。

## 4. 门禁（升级后本机串行全量执行，全部通过）

| 命令 | 结果 |
| --- | --- |
| `cargo test --workspace --lib` | 72 个测试二进制，**6360 passed / 0 failed** |
| `pnpm test` | 234 文件，**2011 passed** |
| `pnpm typecheck` | 通过（6 个工程） |
| `pnpm build` | 通过 |
| `pnpm test:mobile` | 104 文件，**678 passed** |
| `cargo audit --deny unsound --deny yanked --ignore …` | 退出码 0（无 denied 告警） |
| `validate_rustsec_exceptions.py` | 退出码 0 |

日志：`oa4rust/t4-gate-{cargo,test,typecheck,build,mobile}.log`（本地，按 .gitignore 不入库）。

## 5. 豁免清单

### 5.1 @vue/server-renderer 3.4.21（npm，high，GHSA-g2v6-rqmx-r4w6）

- 理由：本 workspace 的 mobile H5 为 nginx 静态托管的纯客户端渲染，不执行 `renderToString`；desktop 使用已修复的 vue 3.5.42。该包只由 uni-app 构建工具链与 vue 3.4.21 运行时依赖带入。
- 为何不升级：Vue 3.4 家族被固定是既有事故约束——Vue 3.5 的 slots `_` 只读标记会让 uni-app H5 白屏（`oa4rust/pnpm-workspace.yaml` 注释，2026-11-20 实测）。单抬 @vue/server-renderer 会与 vue 3.4.21 版本不配对，风险大于收益。
- 补偿控制：无 SSR 运行面；桌面端已是修复版本。
- 复核：下一次 uni-app/Vue 升级时重 triage。

### 5.2 lopdf 0.26.0（Rust，high，RUSTSEC-2026-0187）

- 机器可读记录：`oa4rust/backend/security/rustsec-exceptions.toml`，到期 2026-12-30。
- 理由：唯一路径 `processplatform_assemble_surface -> genpdf 0.2.0 -> lopdf 0.26.0`；genpdf 0.2.0 仍是最新发布，维护分支 genpdfi 0.2.7 也 pin lopdf ^0.26，无修复升级链。
- 补偿控制：genpdf 仅用于生成 PDF（字体/段落/图片），不暴露 PDF 加载 API；不可信 PDF 的解析/签名在 crates/signature 的 lopdf 0.47。
- 后续：替换 genpdf 或去掉导出功能。

### 5.3 rsa 0.9.10 / libsqlite3-sys 0.30.1（Rust，仅 lockfile）

- 机器可读记录：`oa4rust/backend/security/rustsec-exceptions.toml`，均到期 2027-01-08（30 天后强制重 triage）。
- 共同原因：二者由 `sqlx 0.8.6` 的可选后端 `sqlx-mysql` / `sqlx-sqlite` 解析进 Cargo.lock，但工作区只启用 postgres feature，二者不参与编译（`cargo tree -i` 无输出）。rsa 0.10.0 已稳定、libsqlite3-sys 0.39 已修复，但 sqlx 0.8.6 分别 pin `rsa ^0.9` / `libsqlite3-sys ^0.30.1`；sea-orm 1.1.20 又 pin sqlx ^0.8.4，本 major 线内无升级路径。
- 补偿控制：不编译、不链接进任何二进制；生产数据库为 PostgreSQL；生产私钥操作用 ring。
- 后续：升级 sea-orm 2.x / sqlx 0.9。

## 6. 残余风险与未闭环

- @vue/server-renderer 的 high 告警仍在 `pnpm audit` 输出中（豁免，非运行面）。
- lopdf / rsa / libsqlite3-sys 三项 Rust 漏洞仍在 Cargo.lock 中（豁免，带到期日与补偿控制）。
- 9 条 unmaintained 提示未处理（非漏洞，需上游替换）。
- 未做渗透测试与运行时安全审计（超出本轮依赖范围）。
- 依赖清单（pnpm-workspace.yaml、Cargo.lock、rustsec-exceptions.toml）本轮由 t4 独占修改，其他成员未改。

## 7. 复现命令

```bash
cd oa4rust && pnpm audit
cd oa4rust/backend && cargo audit --file Cargo.lock --deny unsound --deny yanked \
  --ignore RUSTSEC-2023-0071 --ignore RUSTSEC-2026-0187 --ignore RUSTSEC-2026-0459
python oa4rust/backend/scripts/validate_rustsec_exceptions.py \
  oa4rust/backend/security/rustsec-exceptions.toml
```
