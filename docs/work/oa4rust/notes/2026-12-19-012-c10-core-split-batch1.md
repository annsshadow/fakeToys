# C10 批次1：抽出框架无关 core 包，mobile 解除对 SDK vue/pinia 运行时的依赖（t381）

- 日期：2026-12-19（工作树取证时间：2026-12-18）
- 硬底线：**未升 mobile 的 Vue**。`mobile/package.json` 仍是 `vue: 3.4.21` / `pinia: ^2.3.1`，`pnpm-workspace.yaml` 的 vue 3.4.21 覆盖注释与 overrides 一个字未动。

## 1. 边界实测：core 的传递链确实零框架依赖

方法：从 `frontend/packages/sdk/src/core.ts` 出发，用正则跟 `from './x'` / `import './x'` 的相对 import，递归收集文件，再逐文件搜 `vue|pinia|vue-router|vue-i18n`。

结果（传递链恰好 5 个文件）：

```
core.ts
api.ts
safeRedirect.ts
types.ts
websocket.ts
framework imports: (none)
```

结论：整层干净，可以整体抽出；**没有**需要 fail loud 的泄漏点。

## 2. 抽包决定

新建 `frontend/packages/core`（`@oa4rust/core`），沿用 sdk 的包约定（`type: module`、`tsc` build/typecheck、`@vue/tsconfig` 基础 tsconfig，仅作 TS 配置，不引入 Vue 运行时）。

- 迁入：`api.ts`、`safeRedirect.ts`、`types.ts`、`websocket.ts` + 它们的 15 个测试文件；`core.ts` 的内容成为 `core/src/index.ts`。
- **exports 指向源码**（`"exports": {".": {"types": "./src/index.ts", "import": "./src/index.ts"}}`）：
  workspace 内所有消费方（mobile、apis、ui、desktop）不需要先构建就能解析。这与仓库既有习惯一致（desktop/mobile 都把 `@oa4rust/sdk` 直接 alias 到源码）。`build`（tsc → dist）保留给发布场景。
- `sdk/src/core.ts` 改成薄兼容层 `export * from '@oa4rust/core'`，`@oa4rust/sdk/core` 子路径对既有调用方不变；`sdk/package.json` 增加 `"@oa4rust/core": "workspace:*"`。
- sdk 的 typecheck 用 `tsconfig.typecheck.json`（`rootDir: ../..`、paths 指 core 源码、`noEmit`），因为 sdk 的 tsconfig 原本有 `rootDir: ./src`，会把 core 源码判成越界（TS6059）。sdk 的 `build` 仍用原 tsconfig（paths 指 `core/dist`，构建前需先 `pnpm --filter @oa4rust/core build`）。

## 3. mobile 的 import 迁移

| 文件:行 | 改前 | 改后 |
|---|---|---|
| `mobile/src/store/session.ts:10` | `@oa4rust/sdk/core` | `@oa4rust/core` |
| `mobile/src/services/http.ts:13` | `@oa4rust/sdk/core` | `@oa4rust/core` |
| `mobile/src/services/index.ts:14` | `@oa4rust/sdk/core` | `@oa4rust/core` |
| `mobile/src/pages/team/team.vue:14` | `@oa4rust/sdk/core` | `@oa4rust/core`（这是第 4 处，captain 的清单只列了 3 处；同样是 type-only） |

`mobile/package.json`：移除 devDependency `@oa4rust/sdk`，dependencies 增加 `@oa4rust/core: workspace:*`（`http.ts` 运行时要 `extractErrorMessage`）。
`mobile/tsconfig.json`：两条 sdk paths 换成 `@oa4rust/core → ../frontend/packages/core/src/index.ts`。
`mobile/vite.config.ts`：新增 `@oa4rust/core` 源码 alias（与既有 sdk alias 同一模式，避免依赖未构建的 dist）。

## 4. 依赖图证据

```
$ pnpm --filter @oa4rust/mobile list vue pinia
@oa4rust/mobile@0.1.0 ... (PRIVATE)
│   dependencies:
├── pinia@2.3.1
└── vue@3.4.21
2 packages

$ pnpm why --filter @oa4rust/mobile vue
vue@3.4.21
├── @oa4rust/mobile@0.1.0 (dependencies)
├─┬ @vitejs/plugin-vue@5.2.4
...
```

不再出现 `@oa4rust/sdk`，也不再出现 vue 3.5.42 / pinia 4.1.0。

## 5. 契约测试与 RED→GREEN 原文

新增 `frontend/packages/core/src/frameworkAgnostic.contract.test.ts`：从 `index.ts` 出发沿相对 import 收集传递链，断言链上每个文件的 import 都不是 vue/pinia/vue-router/vue-i18n。

GREEN（初始）：

```
 ✓ frontend/packages/core/src/frameworkAgnostic.contract.test.ts (1 test) 6ms
 Test Files  1 passed (1)
      Tests  1 passed (1)
```

RED（往 `core/src/api.ts` 首行注入 `import { ref } from "vue"`）：

```
 ❯ frontend/packages/core/src/frameworkAgnostic.contract.test.ts (1 test | 1 failed) 14ms
     × 传递 import 链不含 vue / pinia / vue-router / vue-i18n 13ms
 FAIL  frontend/packages/core/src/frameworkAgnostic.contract.test.ts > @oa4rust/core 框架无关 > 传递 import 链不含 vue / pinia / vue-router / vue-i18n
     55|     expect(leaks).toEqual([])
 Test Files  1 failed (1)
      Tests  1 failed (1)
 RED_EXIT=1
```

还原后：

```
 Test Files  1 passed (1)
      Tests  1 passed (1)
 GREEN_EXIT=0
```

## 6. 验证命令与退出码

| 命令 | 退出码 | 结果 |
|---|---|---|
| `pnpm typecheck` | 0 | 8 个 workspace 包全部 Done（含 mobile 与 desktop） |
| `pnpm --filter @oa4rust/mobile build:h5` | 0 | `DONE  Build complete.` |
| `pnpm --filter @oa4rust/mobile list vue pinia` | 0 | 只有 pinia@2.3.1 / vue@3.4.21 |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |

## 7. 剩余未拆项与理由

- `@oa4rust/sdk` 里仍留着真正依赖框架的模块：`app.ts`、`session.ts`、`router.ts`、`theme.ts`、`i18n.ts`、`vue.ts`、`widget.ts`（它们 import vue/pinia/vue-router/vue-i18n）。这些是 C10 后续批次的对象，本批不动。
- `desktop` 仍消费 sdk 的 Vue 侧入口（vue 3.5.42），不在本批范围。
- 已知限制：sdk 的 `tsc` 构建依赖 `@oa4rust/core` 先构建出 `dist`（paths 指向 `core/dist/index.d.ts`）；`pnpm typecheck` 不受影响（用 `tsconfig.typecheck.json` 指源码）。
- `vitest.config.ts` 的 alias/coverage include 随源码迁移同步到 core（否则覆盖率门禁会静默停止度量这批代码）——这是 In scope 之外的唯一改动，理由如此。

## 8. 改动文件

- 新增：`oa4rust/frontend/packages/core/**`（package.json、tsconfig.json、src/ 19 个迁入文件 + index.ts + frameworkAgnostic.contract.test.ts）
- 修改：`oa4rust/frontend/packages/sdk/{package.json,tsconfig.json,tsconfig.typecheck.json(新),src/core.ts,src/router.ts,src/router.test.ts,src/session.ts,src/session.test.ts,src/session.force-init.test.ts,src/widget.ts,src/widget.render.test.ts}`
- 修改：`oa4rust/mobile/{package.json,tsconfig.json,vite.config.ts,src/store/session.ts,src/services/http.ts,src/services/index.ts,src/pages/team/team.vue}`
- 修改：`oa4rust/pnpm-lock.yaml`、`oa4rust/vitest.config.ts`
