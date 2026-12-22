# Biome 债务取证（T900）

- 日期：2026-12-21
- 性质：只读取证 + **一个最小试点动作**（§7，`frontend/packages/sdk` 的机械格式）。未碰 `.local.keys`，未 git 操作，未做全仓 `--write`。
- 范围：`oa4rust/`（Biome 2.6.9，配置 `oa4rust/biome.json`）。

## 1. 取证口径

```powershell
cd oa4rust
npx --no-install biome lint   --max-diagnostics=none --reporter=json .
npx --no-install biome format --max-diagnostics=none --reporter=json .
npx --no-install biome check  --max-diagnostics=none --reporter=json .   # 复现 npm run lint 的门禁面
```

`package.json` 的门禁脚本是 `lint`/`lint:check` = `biome check --error-on-warnings .`，`format:check` = `biome format .`。注意 `check` 同时跑 formatter、linter 和 organizeImports，所以它的红不只是 lint。

另：`biome.json:2` 的 `$schema` 是 2.5.11，CLI 是 2.6.9（一条 `deserialize` info，提示 `biome migrate`）。t887 记的「664 infos」= 663 条 lint infos + 这条 schema info，口径可对齐。

## 2. 实跑读数（只读）

| 命令 | exit | 汇总 |
|---|---|---|
| `biome lint` | **1** | 859 条 = 83 error + 113 warning + 663 info，232 个文件、22 类规则 |
| `biome format` | **1** | 612 个文件会被重写（612 条 error） |
| `biome check`（门禁面） | **1** | 1632 条 = 856 error + 113 warning + 663 info；其中 lint/style 647、format 608、organizeImports 165、suspicious 98、correctness 71、complexity 40、performance 2 |

格式债的文件类型：`.ts` 279、`.md` 273、`.vue` 45、`.json` 7、`.css` 5、`.js` 1、`.scss` 1、`.yaml` 1。
目录分布（前三）：`docs/ops` 248、`frontend/apps` 203、`mobile/src` 65；其后 `frontend/packages` 48、`docs/plans` 15。
612 个里只有 30 个是 CRLF 行尾（其余 582 是 LF 下的真实格式差异），所以这不是单纯的换行归一化；仓库没有 `.gitattributes`。

## 3. lint 聚类（前 10 类）

| # | 规则 | 数量 | 严重度 | 文件数 | 判定 |
|---|---|---|---|---|---|
| 1 | `lint/style/useTemplate` | 640 | info | 178 | **风格噪音**（字符串拼接 vs 模板串），占 lint 债 74.5% |
| 2 | `lint/suspicious/noExplicitAny` | 84 | warning | 36 | 类型质量债（全是 .ts；前端 61 / mobile 10 / tests 7 / a11y 4 / packages 2） |
| 3 | `lint/correctness/noUnusedImports` | 66 | **error** | 39 | **真问题/死代码**（55 个 .vue、11 个 .ts；集中在 frontend/apps 58） |
| 4 | `lint/complexity/useLiteralKeys` | 16 | info | 4 | 机械可简化 |
| 5 | `lint/suspicious/noAssignInExpressions` | 9 | **error** | 7 | **真问题**（可读性/优先级陷阱） |
| 6 | `lint/complexity/noImportantStyles` | 8 | warning | 1 | `frontend/apps/desktop/src/styles/o2-design.css`，样式技术债 |
| 7 | `lint/suspicious/noPrototypeBuiltins` | 4 | warning | 3 | 真问题（`obj.hasOwnProperty`） |
| 8 | `lint/complexity/noAdjacentSpacesInRegex` | 4 | warning | 3 | 低风险可读性 |
| 9 | `lint/complexity/useArrowFunction` | 4 | warning | 3 | 风格 |
| 10 | `lint/correctness/noUnusedFunctionParameters` | 4 | **error** | 4 | 真问题/死参数 |

其余：`noUselessEscapeInRegex` 3、`useVueNextTickPromise` 2、`useDomNodeTextContent` 2、`noDescendingSpecificity` 2、`useRegexLiterals` 2、`useImportType` 2、`useOptionalChain` 2、`noEmptyCharacterClassInRegex` 1、`useConst` 1、`noUselessConstructor` 1、`noUselessEscapeInString` 1。

**a11y 规则当前 0 条命中**。这是好消息：a11y 组现在开启不需要清债，只会在以后拦回归。

## 4. 真问题 vs 风格噪音

- 真问题（建议进门禁）：`correctness` 71（未用 import/参数、空字符类）、`noAssignInExpressions` 9、`noPrototypeBuiltins` 4、`noExplicitAny` 84（类型债，但可先只告警）。
- 风格噪音（不建议为它改 178 个文件）：`useTemplate` 640、`useLiteralKeys` 16、`useArrowFunction` 4 等。
- 格式 + import 排序：机械，但体量大（612 + 165 文件）。
- 一个关键冲突：`oa4rust-web.yml:99-102` 写明的退休理由是契约测试按 sha256 钉住 script/style 原文（「逐字零改」）。取证属实，例如 `frontend/apps/desktop/src/contracts/R143.personDetailEmail.contract.test.ts:39` 的 `BASE_PERSON_DETAIL_SHA`、`frontend/apps/desktop/src/views/R97.deletedField.contract.test.ts:33` 的 `BASE_STYLE_SHA`。对这类 `.vue` 跑格式化会直接改 hash、需要同步改基线。另有一些「sha256 断言」只校验长度 64（如 `mobile/src/pages/R28.searchSections.contract.test.ts:101-103`），并不真钉原文，属弱断言。
- 结论：format/import 排序与「逐字零改」契约在设计上冲突；lint 规则（尤其 correctness）不冲突。

## 5. 若要清零：最小分批方案

| 批 | 内容 | 预计改动 | 风险 |
|---|---|---|---|
| B0 | 配置卫生：`biome migrate` 把 schema 升到 2.6.9；明确 `useTemplate` 去留 | 1 文件 | 无 |
| B1 | `useTemplate`：关掉（推荐）或 `--write` 修 | 0 或 178 文件 | 关：零风险；修：大 diff、无行为收益 |
| B2 | `noUnusedImports` + `useLiteralKeys` 自动修 | 约 41 文件 | 低-中：55 个 .vue 的未用 import 可能被模板使用而 Biome 看不见，必须跑 build + 测试 |
| B3 | `noAssignInExpressions`、`noUnusedFunctionParameters`、`useOptionalChain`、`useConst`、`noEmptyCharacterClassInRegex` 手改 | 约 15 文件 / 17 条 | 低，但需人读 |
| B4 | `noExplicitAny` 收敛类型（先 warning-only 棘轮） | 36 文件 | 中-高，纯手工 |
| B5 | 开 a11y 组（当前 0 条） | 0 | 无，纯防回归 |
| B6 | 格式债：按目录分批（`docs/**` 273 → `frontend/packages` 48 → `mobile/src` 65 → `frontend/apps` 203） | 612 文件 | docs 无风险；apps/mobile 会撞 sha 钉原文契约 |

## 6. 给 captain 的建议：**部分重启**

理由：lint 侧的真问题（correctness 71 + suspicious 关键规则）约 90 条、集中在 ~50 个文件，清理成本可控；而 format/import 排序侧（777 文件次）与现行「逐字零改」契约测试设计冲突，全面重启的代价是改一大批基线或改变契约机制。a11y 当前为 0，先开几乎免费。

建议顺序与代价：

1. B0 + B5 + B3 + B2：清完 correctness 后，CI 跑 `biome lint`（不跑 format），并把 a11y 组设为 error。代价：~55 文件、一次人工复核 + 全量测试。
2. `useTemplate` 关闭并写明理由（风格偏好，无正确性收益），否则它会让门禁永远红或制造 178 文件的噪音。
3. `noExplicitAny` 只作 warning 展示，不进 `--error-on-warnings`，或按目录棘轮。
4. format 维持退休，或者只对 `docs/**` 启用；若要全量格式门禁，先改契约测试的 hash 归一化（先 `replace(/\s+/g,' ')` 再 hash）或改用语义断言，这是另一个单。
5. 不建议「维持完全退休」：correctness 里已经有 55 个 .vue 的死 import 和 9 处赋值表达式，说明债务在累积；也不建议「全面重启」：format 与契约测试的冲突未解，会立刻造出一批被迫改基线的假工作。

## 7. 试点动作（唯一改动）

选 `frontend/packages/sdk`（4 个格式债文件：`src/session.ts`、`src/session.test.ts`、`tsconfig.json`、`tsconfig.typecheck.json`；无 sha 钉原文契约，测试齐全）。

```powershell
npx --no-install biome format --write frontend/packages/sdk   # Formatted 28 files. Fixed 4 files. exit=0
npx --no-install biome format frontend/packages/sdk           # Checked 28 files. No fixes applied. exit=0
npx --no-install vitest run frontend/packages/sdk/src         # Test Files 16 passed, Tests 79 passed
npx --no-install tsc -p frontend/packages/sdk/tsconfig.typecheck.json   # exit=0
```

注意 `session.ts` 原本是 CRLF，试点后整文件变成 LF（diff 会显示全文），这也是 B6 里 30 个 CRLF 文件会出现的现象。

## 8. 门禁

- `node scripts/check-docs-integrity.mjs`：EXIT=0（见交付说明）。

## 9. 待办（未做，留给后续单）

- captain 拍板：B1 是关 `useTemplate` 还是修 178 文件。
- 若重启 lint：先在 CI 加 `biome lint`（不含 format），再分批清 B2/B3。
- 若要 format 门禁：先处理契约测试的 sha 基线机制。
- `frontend/apps/desktop/src/styles/o2-design.css` 的 8 处 `!important` 需要样式 owner 决策。
