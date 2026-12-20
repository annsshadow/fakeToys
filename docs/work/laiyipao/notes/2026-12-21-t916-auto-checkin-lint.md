# t916 auto-checkin 最小 eslint 接入

- 任务：R 系列 lint 收口最后一环——auto-checkin 接入最小 eslint（flat config + globals），修复真实违约，注入反证，跑门禁。
- 日期：2026-12-21
- 范围：仅 `auto-checkin/` + 本 note；未改 CI workflow；未碰 `.local.keys`；未 git add/commit/push。

## 背景与取证

- 前序 t905（miniapp）、t911（admin）已分别接入最小 eslint，本任务是最后一个 lint 缺口。
- t905 note 记录：auto-checkin 在「最小集」下 23 条违约，全部来自 `src/public/app.js` 的 `no-undef` 假红（浏览器全局未声明），`.ts` 文件在最小集下 0 违约。
- auto-checkin 是 npm 项目（`package-lock.json`），`type: module`，`tsconfig` target ES2022 / lib ES2022+DOM / strict，无前端框架。`src/public/app.js`（368 行）是纯浏览器脚本；`scripts/coverage-ratchet.mjs` 是 node 脚本。

## 依赖安装踩坑（重要，供后续复用）

- npm 离线缓存只有 eslint 本体 tgz，缺 `@eslint/js` / `globals` / `typescript-eslint` 及部分 eslint 传递依赖的元数据；`npm install --offline` 装全套会因缺元数据失败。
- 尝试 `pnpm --offline add` 全套失败 `ERR_PNPM_NO_OFFLINE_META`，且把 npm 已装的包移到 `node_modules/.ignored`，差点破坏 node_modules。已从 `.ignored` 逐个移回（dotenv/express/node-cron/playwright/proper-lockfile/tsx/typescript 及 @types/*），`npm install --offline` 复核 EXIT=0、`typecheck` EXIT=0、git 干净、`.ignored` 已清空——**确认恢复无残留**。
- 最终方案：`npm install --offline --save-dev eslint@10.17.0`（+48 包，downloaded 0）成功，`globals` 包不在缓存。

## 实现决策

- **零额外依赖**：不引入 `@eslint/js` / `globals` / `typescript-eslint`。
  - eslint 10 已移除 `eslint.configs.recommended` 全局，所需规则全部显式列出（不依赖 recommended 打底）。
  - 浏览器 / node / webextensions 全局手工列全（`app.js` 与 `coverage-ratchet.mjs` 实际用到的集合），避免 `globals` 包依赖。
  - 只 lint JS 文件即可覆盖全部真实违约（`.ts` 在最小集下 0 违约），不需 tseslint parser。
- 新建 `auto-checkin/eslint.config.mjs`：
  - `ignores` 排掉 node_modules / coverage / data / logs / screenshots / sessions。
  - `src/public/**/*.js`：`sourceType: script` + browser/webextensions globals + 6 条强规则（`no-undef` / `no-irregular-whitespace` / `no-useless-escape` / `no-regex-spaces` / `no-empty`(allowEmptyCatch) / `eqeqeq`(null ignore) / `no-var`）。
  - `scripts/**/*.mjs`：`sourceType: module` + node globals + 同规则。
- `package.json` 加 `lint` / `lint:fix` 脚本（devDependency `eslint@^10.17.0` 由 `npm install` 写入，`package-lock.json` 同步）。

## 结果

- **假红取证**：用临时 config（与主 config 相同但 `globals: {}`，仅开 `no-undef`）跑 `app.js`，精确报 21 条 `no-undef`（如 `365:1 'window' is not defined` / `368:1 'setInterval' is not defined`），与任务描述「21 条假红」一致。临时 config 用 `.tmp-` 前缀、跑完即删，docs-integrity 复核 `.tmp-* 临时产物 0`。
- lint 归零（EXIT=0）：21 条 `no-undef` 假红全部消除，无真实违约（本机离线缓存限制下未装 tseslint，`.ts` 未纳入 lint，但 t905 note 已证其在最小集下 0 违约）。

## 注入反证（可证伪）

- 在 `src/public/app.js` 第 4 行插 `const __t916_injected_undefined = windowMissingGlobalVariable`。
- `eslint src/public/app.js` 精确报 `4:35 error 'windowMissingGlobalVariable' is not defined  no-undef`（1 problem，EXIT=1）。
- 还原后 SHA256 前后一致：`2F8AB4B42D1510F316A71466C2D6601808A182163BC0E70B6E301D4ECB577736`（MATCH=True），lint 归零（EXIT=0）。
- 注：BOM 注入（`no-irregular-whitespace`）在 t911 已证有效；本次改用 `no-undef` 注入以直接证明假红消除后的规则在盯防。

## 门禁

- `npm run lint` EXIT=0
- `npm run typecheck`（tsc --noEmit）EXIT=0
- `npm run test:ratchet`（定向测试）EXIT=0（9 个站点覆盖率持平地板，无回退）
- `node scripts/check-docs-integrity.mjs` EXIT=0（失效 0，tracked 7633，.tmp 0，规模指标 5 项通过）

## 遗留 / 建议（未越界执行）

- CI 侧未改 workflow：建议在 auto-checkin 的 CI job 里加一步 `npm run lint`（与 miniapp/admin 的 lint 步骤对齐）。
- 若后续离线缓存补齐 `@eslint/js` / `globals` / `typescript-eslint`，可把 lint 扩到 `.ts` 文件并启用类型感知规则；当前环境下保持最小集。
