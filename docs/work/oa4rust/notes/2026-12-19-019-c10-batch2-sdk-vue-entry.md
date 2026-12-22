# C10 批次2：sdk 主入口隔离框架模块到 ./vue 子入口 + 零框架守卫（t399）

- 日期：2026-12-19（工作树取证时间：2026-12-18）
- 接 t381（批次1 抽出 @oa4rust/core）。mobile 的 Vue 仍是 3.4.21（本任务未动 mobile）。

## 1. 取证：主入口的框架依赖

改前 `frontend/packages/sdk/src/index.ts`：

```ts
export * from './core'
export * from './vue'
```

- `./core`（core.ts）→ `@oa4rust/core`：零框架（t381 已证）。
- `./vue`（vue.ts）导出 `app` / `i18n` / `router` / `session` / `theme` / `widget`，这些模块 import vue / pinia / vue-router / vue-i18n。
- 结论：**主入口带框架依赖**，正是批次2 要隔离的部分。

## 2. 改动

- `sdk/src/index.ts` 只保留 `export * from './core'`（更新了文件头说明）。
- **没有新建 `vue-entry.ts`**：`package.json` 的 `./vue` 子路径本来就指向 `vue.ts`，而 `vue.ts` 已经导出全部 7 个框架模块。再建一个入口只是重复，故复用 `vue.ts`（最小改动）。
- `package.json` 的 exports 不变。

## 3. 消费方迁移（import 路径变、符号名不变）

| 文件 | 改动 |
|---|---|
| `frontend/apps/desktop/src/main.ts:4` | `api/setWebSocketBase` 留 sdk；`createThemeProvider/useSession` 改 `@oa4rust/sdk/vue` |
| `frontend/apps/desktop/src/main.test.ts:221` | 同步断言（拆成两条 toContain） |
| `frontend/apps/desktop/src/views/AttendanceApp.vue:466` | `api` 留；`useSession` 改 `/vue` |
| `frontend/apps/desktop/src/views/Personal.vue:128` | 同上 |
| `frontend/apps/desktop/src/views/WorkbenchToday.vue:42` | 整条改 `/vue` |
| `frontend/packages/ui/src/components/AppShell.vue:223` | `useSession/useTheme` 改 `/vue` |
| `frontend/packages/ui/src/components/LoginScreen.vue:155` | `resolveLandingPath/resolveSafeRedirect` 留；`useSession` 改 `/vue` |
| `frontend/packages/ui/src/views/OAuthCallback.vue:16` | `DEFAULT_LANDING` 留；`useSession` 改 `/vue` |
| `frontend/apps/desktop/tsconfig.json`、`frontend/packages/apis/tsconfig.json` | 增加 `@oa4rust/sdk/vue` / `@oa4rust/sdk/core` 的 paths（否则解析到旧 dist） |
| R506 / R91 / R540 / R613 四个契约测试 | `vi.mock('@oa4rust/sdk/vue')` 补同款 `useSession` 桩（原 mock 只盖根入口） |

## 4. 零框架守卫（新）

`frontend/packages/sdk/src/frameworkAgnostic.contract.test.ts`：
- 主入口：沿 `index.ts` 的传递 import 断言无 `vue/pinia/vue-router/vue-i18n`；
- 正对照：`./vue` 子入口**必须**带框架（防守卫恒绿）。

RED（往主入口注入 `import 'vue'`）：

```
AssertionError: expected [ 'sdk/src\\index.ts → vue' ] to deeply equal []
 Tests  1 failed | 1 passed (2)
 INJECTED_EXIT=1
```

GREEN（还原后）：

```
 before sha256 868680492E26E5D2087025F40C9AE9CB1C3F6893ED616AC831F99296BEAF1742
 after  sha256 868680492E26E5D2087025F40C9AE9CB1C3F6893ED616AC831F99296BEAF1742
 sha256_equal=True
 RESTORED_EXIT=0
```

## 5. 门禁退出码

| 命令 | 退出码 | 结果 |
|---|---|---|
| `pnpm exec vitest run frontend/packages/sdk frontend/packages/core frontend/packages/apis/src` | 0 | 47 files / 586 tests passed |
| `pnpm exec vitest run`（全量） | 0 | **346 files / 2626 tests passed** |
| `pnpm typecheck` | 0 | 全包通过 |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |

## 6. 剩余 / 未做

- 框架模块仍在 `@oa4rust/sdk` 包内（只是不再从主入口导出），没有搬到独立包；批次3 可再拆。
- `sdk/src/vue.ts` 的子路径名沿用既有 `./vue`，未改名。
- mobile 的 vue/pinia 版本未动（3.4.21 / ^2.3.1）。
