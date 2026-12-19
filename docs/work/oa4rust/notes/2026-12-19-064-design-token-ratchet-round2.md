# 设计 token 棘轮第二轮：间距/字号/圆角 + 消除白名单（t562）

- 日期：2026-12-19（工作树取证时间：2026-12-18）
- 范围：`oa4rust/frontend/apps/desktop/src`（契约测试扩展 + 5 处 fallback 收口）+ 本 note。

## 1. 棘轮扩展（`contracts/designTokens.ratchet.contract.test.ts`）

两条可证伪断言，全部「只降不升」：

1. **色值**（t557 已有）：键 `相对路径:#hex` 必须命中带理由的白名单。本轮白名单从 16 条降到 **10 条**。
2. **间距/字号/圆角/阴影**（本轮新增）：按文件统计硬编码 `px|rem` 的数量，逐文件只降不升（新文件默认 0）。当前基线：**40 个文件、818 处**。

## 2. 消除可消除项（token fallback）

扫描 `var(--x, #hex)` 发现：这些 fallback **是承重的** —— `--o2-*` / `--color-error` 在 `o2-design.css` 里根本不存在，实际渲染的是那个十六进制值。已把它们映射到真实存在的语义 token：

| 旧 | 新 | 文件 |
|---|---|---|
| `var(--o2-border, #d4d4d8)` / `#e4e4e7` | `var(--hairline)` | AnnouncementAdmin.vue |
| `var(--o2-danger, #b91c1c)` | `var(--danger)` | AnnouncementAdmin.vue |
| `var(--o2-text-secondary, #52525b)` | `var(--ink-secondary)` | AnnouncementAdmin.vue |
| `var(--o2-text-tertiary, #71717a)` | `var(--ink-muted)` | AnnouncementAdmin.vue |
| `var(--color-error, #c0392b)` | `var(--color-danger)` | ListLoadError.vue |

保留的白名单及理由：编辑器/图表内置调色板（SqlEditor `#7fdbca`、EChartsView `#64748b`）、品牌色底上的白字（`#fff` ×5）、日历业务默认色（`#1462be`）、RecycleApp 的 `#000`（待收口）。

## 3. 注入反证（px 维度）

往 `WorkbenchToday.vue` 追加 `.t562-inject { padding: 7px; }`：

```
before 3D82FDE54A2968BCE683C4593F5FA7319DDD1674EDCD5125EF92E38539CC03AE
"file": "views/WorkbenchToday.vue",      （violations 点名）
Tests  1 failed | 1 passed (2)            INJECTED=1
after  3D82FDE54A2968BCE683C4593F5FA7319DDD1674EDCD5125EF92E38539CC03AE
sha256_equal=True；还原后全绿             RESTORED=0
```

## 4. 门禁退出码

| 命令 | 退出码 | 结果 |
|---|---|---|
| 定向 `vitest run .../designTokens.ratchet.contract.test.ts` | 0 | 2 passed |
| `pnpm typecheck` | 0 | 全包通过 |
| `pnpm exec vitest run`（全量） | 0 | 2666 passed |
| `pnpm --filter @oa4rust/desktop build` | 0 | built in 1.26s |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |

## 5. 未做 / 限制

- 818 处 px/rem 是**基线**，本轮只钉住不再增长，没有逐条迁到 token（棘轮的意义是只降不升）。
- 没有做像素对比（无设计基线，不可证伪）。
- 剩余色值白名单 10 条与 px 基线 818 处的逐条收口是后续任务。
