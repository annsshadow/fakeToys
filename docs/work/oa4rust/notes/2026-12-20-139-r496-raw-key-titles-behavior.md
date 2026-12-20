# R496.rawKeyTitles：契约断言转行为断言（t800）

- 日期：2026-12-20
- 范围：`oa4rust/frontend/apps/desktop/src/views/R496.rawKeyTitles.contract.test.ts`（note 088 分诊表 #9，原 93 行）
- 判据：note 083/084/085/086（源码文本断言 → 真挂载 DOM/请求断言）
- 本次不改 note 088 / note 134（captain 统一批量标注）

## 1. 原断言清单（行号）

| 行 | 断言 | 对象 | 能否行为化 | 处置 |
|---|---|---|---|---|
| 61-67 it① | `toContain("from '../utils/processTitle'")` + `toContain('displayTodoTitle(')`（两视图） | 源码接线 | 是（被 it② 覆盖） | **删除**：视图若不调用 displayTodoTitle，三类原始键必直出主标题，it② 必红 |
| 69-76 it② | SSR 渲染三类原始键，断言主标题不含 `RAW_KEY`、done 页转成可读标签 | 真挂载 DOM | 已是行为断言 | **保留**，拆为 done/cc 两个独立 it |
| 78-92 it③ | `vi.doMock` 把 displayTodoTitle 换成恒等函数，断言原始键复现 | 内置 mutate 元测试 | 否（元测试） | **删除**：覆盖者 = 外部注入证明（§3） |

原 4 个it（①+②×2+③）→ 2 个行为 it（②done + ②cc）。

## 2. 保留的进入为独立 it

harness 不变（SSR + `createSSRApp` + 预置 vue-query 缓存 `['r16'/'r29','approval',<kind>,1,20]` + memory router）；
`renderView`/`titles`/`rowsOf`/`RAW_INPUTS`/`RAW_KEY` 全部保留。仅把循环 `for (kind of ['done','cc'])` 展开为
两个命名 it，各自断言本页主标题文本不含原始键，done 页额外断言转成可读标签
（`退回工作` / `S3 运行闭环` / `流程任务`）。断言判据只有渲染后 DOM 文本。

删除 it① 的覆盖论证：两个视图的模板用 `readableTitle(...)` 渲染主标题，而 `readableTitle` 内部调用
`displayTodoTitle`（ApprovalDoneView.vue:157、ApprovalCcView.vue:168）。去掉该调用 → 原始键直出 → it② 的
`not.toMatch(RAW_KEY)` 必红（§3 注入反证实证）。故 it① 的源码接线断言冗余，由行为断言覆盖。

## 3. 注入反证（改坏行为，不是格式）

把 `utils/processTitle.ts:29` 的 `displayTodoTitle` 函数体开头插入 `return String(title ?? '')`（恒等，清洗失效）：

```
FAIL ②done 页：主标题仍含原始键：标题：work-reject-1795166721929-yttq3r
FAIL ②cc 页：AssertionError: 主标题仍含原始键：标题：work-reject-1795166721929-yttq3r:
       expected '标题：work-reject-...' not to match /work-|start:|s3-process-|[0-9a-f]{16,}/i
 Test Files  1 failed (1)   Tests  2 failed (2)
```

还原：`processTitle.ts` SHA256 `9D1D4F4D9626C9A189F41BB79887C46F3F925C33A9967090A405558ECB6B93FD` MATCH=True。
此注入即被删 it③ 的覆盖者（外部改产品代码 → 行为用例红，而非测试内 doMock）。

## 4. 格式无关证明（只改引号）

把 `ApprovalDoneView.vue:92` 的 `from '../utils/processTitle'` 改成 `from "../utils/processTitle"`（单引号→双引号，
JS 模块等价；旧源码 needle `toContain("from '../utils/processTitle'")` 不再出现）：

```
OLD_NEEDLE_PRESENT=False    ← 旧源码断言必红
 Test Files  1 passed (1)   ← 新行为族仍绿
      Tests  2 passed (2)
```

按备份字节还原：`ApprovalDoneView.vue` SHA256 `F8F1216CCE951C2786E79ED2E2CB78D6D0BE3972A1D8E6F8C4D6BEDAE999DFE0` MATCH=True。

## 5. 门禁（exit code）

| 命令 | 结果 |
|---|---|
| `pnpm exec vitest run apps/desktop/src/views/R496.rawKeyTitles.contract.test.ts` | 0（2 passed） |
| `pnpm typecheck`（整仓） | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |

## 6. 纪律与限制

- 只改该族测试 + 本 note；未改产品代码（注入/格式改动均按 SHA256 还原一致）；未碰 .local.keys；未做 git 操作。
- 未编辑 note 088 / note 134（按任务要求由 captain 统一标注）。
- 行为断言断言的是渲染后主标题文本；若视图改用其它等价清洗实现（非 displayTodoTitle）但结果同样不含原始键，
  行为断言仍绿——这正是行为断言优于源码接线的意义（保行为不保实现）。
