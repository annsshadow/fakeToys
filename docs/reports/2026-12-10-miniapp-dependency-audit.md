# 2026-12-10 laiyipao/miniapp 依赖治理（t77）

结论：`pnpm audit` 由 **1 critical / 6 high / 6 moderate** 清零到 **0**（含 low 也为 0）。
手段是 `laiyipao/miniapp/pnpm-workspace.yaml` 的 overrides 收敛；未 `--force`、未删 lockfile、未加 audit ignore。

## 1. 范围

laiyipao/miniapp（来一炮 H5 端，uni-app + Vue 3.4.21）。依赖清单与 lockfile 由依赖与安全工程师独占维护。

## 2. 改前取证（HEAD 基线）

在 HEAD 的 pristine 副本（`git archive HEAD laiyipao/miniapp`）上 `pnpm install` 后跑 `pnpm audit --json`：
counts = 1 critical / 6 high / 6 moderate。

| 模块 | 严重度 | 受影响区间 | 修复线 | advisory |
|---|---|---|---|---|
| cross-spawn | critical | >=7.0.0 <7.1.0 | >=7.1.0 | GHSA-ghv9-86vm-4v8m |
| cross-spawn | high | >=7.0.4 <7.1.0 | >=7.1.0 | GHSA-m6qr-m48x-3xhh |
| cross-spawn | high | >=7.0.0 <7.1.1 | >=7.1.1 | GHSA-w3gc-668g-rf8f |
| ws | high | >=8.0.0 <8.23.0 | >=8.23.0 | GHSA-37g9-w4hg-h9qr |
| minimatch | high | >=11.0.0 <=11.0.6 | >=11.0.7 | GHSA-cf2h-pxjq-68xw |
| minimatch | moderate | >=7.4.0 <=11.0.7 | >=11.0.8 | GHSA-c859-jr93-m5j4 |
| glob | moderate | >=13.0.5 <=14.0.5 | >=14.0.6 | GHSA-qxr8-q827-836c |
| glob | moderate | <=14.0.5 | >=14.0.6 | GHSA-c6wh-w8c3-cv3g |
| terser | moderate | >=5.0.0 <5.51.3 | >=5.51.3 | GHSA-6jpm-p5cq-9q44 |
| @intlify/shared | high | >=11.1.10 <11.4.19 | >=11.4.19 | GHSA-9qc3-h48f-7h96 |
| @intlify/core-base | high | >=11.1.10 <11.4.19 | >=11.4.19 | GHSA-9qc3-h48f-7h96 |
| @intlify/shared | moderate | >=11.1.10 <11.4.22 | >=11.4.22 | GHSA-786j-gfwp-vhm5 |
| @intlify/core-base | moderate | >=11.1.10 <11.4.22 | >=11.4.22 | GHSA-786j-gfwp-vhm5 |

## 3. 改动

| 包 | 改前 | 改后 | 说明 |
|---|---|---|---|
| cross-spawn | 7.0.6 | 7.1.1（新增覆盖） | 三条公告的最低并集（7.1.0 / 7.1.0 / 7.1.1）；不升 8.0.0 以避免跨大版本 |
| ws | 8.21.0 | 8.23.0 | GHSA-37g9-w4hg-h9qr |
| minimatch | 11.0.1 | 11.0.12 | 两条公告最低并集是 11.0.8；11.0.8 自身落在后出的 GHSA-3924-r96c-gp9w（low，>=11.0.6 <=11.0.9，11.0.10 修复），故取同 minor 线最新 11.0.12 |
| glob | 14.0.2 | 14.0.6 | 两条 moderate |
| terser | 5.51.2 | 5.51.3（新增覆盖） | GHSA-6jpm-p5cq-9q44 |
| @intlify/core-base | 11.4.16 | 11.4.22 | 两条公告最低并集 11.4.22 |
| @intlify/message-compiler | 11.4.16 | 11.4.22 | 与 core-base 同 minor 配套发布，一起升 |
| @intlify/shared | 11.4.16 | 11.4.22 | 同上 |

例外：`@intlify/message-resolver` 保持 9.1.11（无命中公告）。

lockfile：仅由本次 `pnpm install` 更新（228 行），变化全部落在上述覆盖包及其传递依赖 / peer 解析串（terser 的 peer 后缀扩散占大头），没有其他包版本漂移。

## 4. 改后验证

`pnpm why` 实际解析版本：cross-spawn@7.1.1、ws@8.23.0、minimatch@11.0.12、glob@14.0.6、terser@5.51.3、@intlify/shared@11.4.22、@intlify/core-base@11.4.22、@intlify/message-compiler@11.4.22。

`pnpm audit`：`{"info":0,"low":0,"moderate":0,"high":0,"critical":0}`。

## 5. 门禁

| 门禁 | 结果 | 证据 |
|---|---|---|
| pnpm test | 通过 | 268 files / 2491 passed（2 skipped） |
| pnpm build:h5 | 通过 | DONE Build complete |
| pnpm type-check | 失败（既有 baseline） | TS2550 Property 'at' does not exist ... 需 lib es2022（约 21 处，均在 *.test.ts） |
| pnpm type-check:test | 失败（既有 baseline） | vitest.config.ts(5,17) TS2307 Cannot find module '@vitejs/plugin-vue'（moduleResolution 无法解析 dist/index.d.mts）；vitest.config.ts(47,29) TS7006 |
| pnpm size:check | 无法运行（既有 baseline） | 找不到 dist/build/mp-weixin；本项目 H5-only，无 build:mp-weixin 脚本，`pnpm exec uni build -p mp-weixin` 在 src/pages/announcements/announcements.vue 的 v-aria-native 指令处失败 |

baseline 复现：`git archive HEAD laiyipao/miniapp` 到临时目录 → `pnpm install` → type-check / type-check:test 各 exit 2、size:check exit 2（同一条“找不到 dist/build/mp-weixin”）。3 项失败与本次依赖改动无关。

## 6. 建议（未在本任务实施）

- type-check：tsconfig.json 的 lib 补 ES2022（或 target 升到 ES2022）。
- type-check:test：tsconfig.vitest.json 的 moduleResolution 改 bundler，并给 vitest.config.ts 的回调参数补类型。
- size 守卫：脚本按 dist/build/mp-weixin 校验，但本项目是 H5-only；要么改为校验 H5 产物，要么补 mp-weixin 构建能力。

## 7. 复现

```bash
cd laiyipao/miniapp
pnpm install
pnpm audit --json
pnpm why cross-spawn
pnpm test && pnpm build:h5
pnpm type-check; pnpm type-check:test; pnpm size:check
```
