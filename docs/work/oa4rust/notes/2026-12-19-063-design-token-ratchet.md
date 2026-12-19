# 桌面端视觉一致性第二轮：设计 token 审计 + 棘轮契约（t557）

- 日期：2026-12-19（工作树取证时间：2026-12-18）
- 范围：`oa4rust/frontend/apps/desktop/src`（`views/MyTeamView.vue` 一处修复 + 新增契约测试）+ 本 note。

## 1. 取证

- 权威 token：`src/styles/o2-design.css:9-24`（`@theme`：字体、色板、`--spacing-page`、`--radius-card`、`--shadow-elev-1..3`、`--ease-out`）与 `:27-40`（`:root` 语义别名：`--canvas/--surface/--ink/--brand/--success/--danger/...`）。
- 扫描：`src/**/*.vue` + `src/**/*.css`（排除 `o2-design.css` 与 node_modules）共 **42 个文件**，硬编码十六进制色值 **29 处**。
- 分类：
  - **token 兜底**（`var(--x, #...)` 形态，防御性）：AnnouncementAdmin、ListLoadError、EChartsView 等；
  - **编辑器/图表内置调色板**：`SqlEditor.vue:153-156`（`#7fdbca`）、`EChartsView.vue:47`；
  - **品牌色底上的白字**：`ScriptWorkbench.vue:212`、`AttendanceApp.vue:2330`、`CalendarApp.vue:782`；
  - **确定性不一致（本轮修）**：`MyTeamView.vue:273` `.mt-write-error { color: #b42318 }` —— 同文件其它错误样式用 token，这里硬编码。
  - 其余（`CalendarApp.vue` 的日历色值 `#1462be` ×4）属于业务数据默认值（用户可改颜色），不是纯样式魔法值，未动。

## 2. 最小修复

```diff
- .mt-write-error { margin: 0 0 var(--space-3); color: #b42318; font-size: var(--font-size-xs); }
+ .mt-write-error { margin: 0 0 var(--space-3); color: var(--color-danger); font-size: var(--font-size-xs); }
```

行为不变（只是色值来源换成 token）。

## 3. 可证伪契约测试（新增）

`src/contracts/designTokens.ratchet.contract.test.ts`：扫描桌面端全部 `.vue/.css`（排除权威 token 文件），把每个 `相对路径:#hex` 与白名单对账，**只降不升**。白名单每条带理由（token 兜底 / 编辑器调色板 / 品牌白字 / 待收口）。

为什么不做像素对比：仓库没有设计稿或截图基线，像素差无法证伪；「不得新增魔法色值」是能机械判定的事实，所以钉它。

## 4. 注入反证

往 `WorkbenchToday.vue` 追加 `.t557-inject { color: #123456; }`：

```
before 3D82FDE54A2968BCE683C4593F5FA7319DDD1674EDCD5125EF92E38539CC03AE
expected [ 'views/WorkbenchToday.vue:#123456' ] to deeply equal []
Tests  1 failed (1)          INJECTED=1
after  3D82FDE54A2968BCE683C4593F5FA7319DDD1674EDCD5125EF92E38539CC03AE
sha256_equal=True；还原后 1 passed   RESTORED=0
```

## 5. 门禁退出码

| 命令 | 退出码 | 结果 |
|---|---|---|
| `pnpm exec vitest run frontend/apps/desktop/src/contracts/designTokens.ratchet.contract.test.ts` | 0 | 1 passed |
| `pnpm typecheck` | 0 | 全包通过 |
| `pnpm exec vitest run`（全量） | 0 | 2665 passed |
| `pnpm --filter @oa4rust/desktop build` | 0 | built in 1.14s |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |

## 6. 未做 / 限制

- 没有做浏览器截图巡检：没有设计基线可比，截图只能作为人工参考（且本环境无视觉评审能力）。
- 白名单里仍有 28 条「待收口/合理兜底」的色值，棘轮保证它们不增加；逐个收口是后续任务。
- 登录页/列表页/表单页的代表性巡检用的是全量静态扫描（42 文件），比抽样更全，但没有覆盖间距/字号类的魔法值（只钉了色值）。
