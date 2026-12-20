# t905 · laiyipao/miniapp 最小 ESLint 接入评估 + 单子项目试点

- 日期：2026-12-21
- 任务：三个子项目（laiyipao/miniapp、laiyipao/admin、auto-checkin）最小 lint 接入可行性评估，单子项目试点落地。
- 范围：只改 laiyipao/miniapp（试点）+ 本 note；不碰 admin/auto-checkin 产品代码；不 git add/commit/push；不碰 .local.keys。

## 1. 现状取证（只读）

三个子项目均无 ESLint 依赖 / 脚本 / 配置：

| 子项目 | 源文件构成 | 现有检查脚本 | ESLint |
|---|---|---|---|
| laiyipao/miniapp | .vue 27 / .ts 364 | type-check(vue-tsc)、type-check:test、a11y:check、size:check、sfx:check、test(vitest) | 无 |
| laiyipao/admin | .vue 19 / .ts 30 | 同类 | 无 |
| auto-checkin | .vue 0 / .ts 22 | tsx + tsc + node:test | 无 |

根 package.json 仅 @playwright/test；仓库无 eslint-plugin-vue；augmentor/web 已有 eslint 10.17.0 + @eslint/js 10.0.1 + typescript-eslint 8.75.0 + globals 17.15.0（pnpm store 可离线复用）。三子项目彼此独立、无 workspace 共享 node_modules。

## 2. 规则集设计与违约数量（先试跑只读）

flat config 两层：js.configs.recommended 打底；对 `**/*.ts` 关闭 no-undef / no-unused-vars（理由：TS 的 noUnusedLocals/noUnusedParameters 已覆盖，且 vue-tsc/tsc 判定更准），再显式打开若干确定性强、不涉风格的规则。不启用 tseslint recommended（其 no-explicit-any 在本仓历史代码近千处，非本单范围）。

| 规则集 | miniapp | admin | auto-checkin |
|---|---|---|---|
| 完整 js.recommended + tseslint.recommended | 1017 errors（其中 no-explicit-any 963） | 2 | 39 |
| 最小集（本 note 采用） | 29 | 0 | 23 |

- auto-checkin 的 23 条全部来自 `src/public/app.js`（浏览器端 JS，非 TS 源码）：探针配置只对 `**/*.ts` 关了 no-undef，对 .js 仍启用推荐规则 —— 属探针配置缺陷，非真实缺陷。正式 config 若接入需给 `**/*.js` 配 globals.browser。
- 结论：完整 recommended 集因 963 处 any 噪声不可直接做门禁；最小集违约可控（admin 零违约、miniapp 29 条以可自动修复项为主），适合先试点。

## 3. miniapp 试点落地

### 3.1 依赖（离线安装、零下载）

`pnpm --offline add -D eslint@10.17.0 @eslint/js@10.0.1 typescript-eslint@8.75.0 globals@17.15.0` → +68 包，reused 900+，downloaded 0。新增 / 更新：

- `laiyipao/miniapp/eslint.config.mjs`（新）
- `laiyipao/miniapp/package.json`（+ lint / lint:fix 脚本 + 4 个 devDependency）
- `laiyipao/miniapp/pnpm-lock.yaml`（离线解析更新）

### 3.2 29 条违约逐项处理

| 规则 | 条数 | 判定 | 处理 |
|---|---|---|---|
| no-irregular-whitespace | 23 | 21 处是文件第 3 行行首 U+FEFF（BOM），2 处是中文注释里的 U+3000 全角空格 | 确定性安全：BOM 移除零语义影响、U+3000 → 普通空格；用受控 node 脚本按字节精确替换，git diff 每文件仅 1 行 |
| no-loss-of-precision | 1 | `gen-engine-pure-vectors.ts:279` 的 `2^53+2`（9_007_199_254_740_993）是故意取的超安全整数边界值，验证种子 ID 转字符串键不依赖数值精度 | 不可盲改数值；加 eslint-disable 单行注释 + 原因说明 |
| no-dupe-keys | 1 | `gen-engine-pure-vectors.ts:1814` 的 `terrain_used` 重复两行完全相同 | 删第二行，语义不变 |
| no-useless-assignment | 1 | `src/game/feedback.ts:199` `let leakText = ''` 初始化值在两分支必被覆盖 | 改 `let leakText: string` |
| no-useless-escape | 1 | `src/pages/_shared/r7GameplayCausal.ts:35` 字符类 `[+"\-]` 末尾 `\-` 多余 | 改 `[+"-]` |
| @typescript-eslint/no-var-requires | 1 | `src/testkit/stripComments.ts:69` 的 eslint-disable 注释引用了未启用的规则 → "Definition for rule not found" | 删该失效注释行 |

`eslint --fix` 自动修掉 no-regex-spaces 1 条（battle_r27_wave_progress.contract.test.ts:109，`  ` → `{2}`）；其余按上表确定性处理。**修复后 `pnpm lint` EXIT=0，零违约。**

### 3.3 注入反证（可证伪）

在 `src/api/client.ts` 第 3 行行首注入 U+FEFF BOM → `pnpm exec eslint src/api/client.ts` 精确报 `no-irregular-whitespace L3 C1`（TOTAL=1）；还原后 SHA256 前后一致：`CD7C3B894601C652AE276BAA8434AAF61CE8955680771DD50CC5D264201BDB5D`（RESTORED=True）。两处无效注入尝试（BOM 放文件第 1 行被当编码标记跳过、config 关规则因已无违规而 0 命中）如实记录，最终以第 3 行注入为准。

## 4. 门禁

| 命令 | 结果 | EXIT |
|---|---|---|
| `cd laiyipao/miniapp && pnpm lint` | 0 errors | 0 |
| `pnpm type-check`（vue-tsc） | 无输出错误 | 0 |
| `pnpm type-check:test`（tsc） | 无输出错误 | 0 |
| `pnpm test`（vitest 全量） | 308 passed / 1 skipped 文件，2733 passed / 2 skipped 测试 | 0 |

## 5. 是否值得推广（结论与建议）

- 最小集可做门禁：admin 直接零违约即可接入；miniapp 试点修完 29 条后全绿；auto-checkin 需先给 `**/*.js` 配 globals.browser（消除 app.js 的 21 条假红）再评估剩余 2 条。
- 完整 recommended 集不适合直接做门禁：no-explicit-any 类风格噪声近千条，应单独立项。
- 未引入 eslint-plugin-vue：.vue 文件的模板层 lint 是另一议题，本单最小集只覆盖 .ts/.js/.mjs。
- 离线安装可行（pnpm store 复用 augmentor/web 已有的 eslint 全套），无网络依赖、无新锁文件冲突。

## 6. 改动文件清单

- `laiyipao/miniapp/eslint.config.mjs`（新）
- `laiyipao/miniapp/package.json`、`laiyipao/miniapp/pnpm-lock.yaml`
- `laiyipao/miniapp/scripts/gen-engine-pure-vectors.ts`
- `laiyipao/miniapp/src/game/feedback.ts`
- `laiyipao/miniapp/src/pages/_shared/r7GameplayCausal.ts`
- `laiyipao/miniapp/src/testkit/stripComments.ts`
- 21 个含行首 BOM 的 .ts 文件（含 src/api/client.ts、client.test.ts、各 game/pages 测试、uni-mock.ts 等）+ `src/styles/r88TrendLegend.contract.test.ts`（U+3000 ×2）：每文件仅 1 行字节替换
- 本 note
