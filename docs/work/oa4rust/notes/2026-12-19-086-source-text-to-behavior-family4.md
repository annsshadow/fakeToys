# 源码文本断言第四批：R55 logViewer 转行为断言

- 日期：2026-12-20（工作树取证时间 2026-12-19）
- 任务：t669（同 t663/t666/t668 判据，见 note 083/084/085）
- 范围：`oa4rust/frontend/apps/desktop/src/views/R55.logViewer.contract.test.ts`

## 1. 逐条判断（6 个 it，共 7 条源码/行为断言）

| 条目 | 断言对象 | 能否行为化 | 处置 |
|---|---|---|---|
| 1 三点实证 | View / API / sdk core / 后端 routes、lib、migration、response 源码 | **否**：断言的是后端源码与文件本身 | 保留 |
| 2 解包修复锚点 | `LogViewerApp.vue` 源码正则（双层 data 回退 / Array.isArray） | **是**：第 4 条用严格双信封真挂载断言六列进 DOM，恢复旧解包即红 | **删除**（冗余） |
| 3 mock 自证 | fixture 自身（十真列、禁塞假列） | 不是源码读取，也无法由渲染替代 | 保留 |
| 4 运行时真渲染 | jsdom 挂载 | 本来就是行为断言 | 保留（并新增三个分区 aria-label 的 DOM 断言） |
| 5 空数组空态 | jsdom 挂载 | 本来就是行为断言 | 保留 |
| 6 R23 守卫 | 模板源码：三分区 / 四态链 / 六列 / 禁 split、parts | **大部分可**：三分区与六列由第 4 条 DOM 覆盖；四态链由真实状态覆盖（新 7、8 + 既有 5、4） | **收敛**：只留「禁 split / parts[n]」两条风格守卫 |

## 2. 转换

- 新增 `mode: 'data' | 'empty' | 'error' | 'loading'` 驱动 mock：
  - `loading`：日志端点的 promise 永不结算 ⇒ 视图的 `loading` 保持 true（骨架可见）；
  - `error`：端点 reject。
- 新增两条状态用例：
  - `7 加载态`：`.loading-state` 骨架存在、无表格、无「暂无日志」；
  - `8 错误态`：`[role="alert"]` 存在、无表格。
- 第 4 条新增三个分区 `aria-label` 的 DOM 断言（替下第 6 条的源码文本断言）。
- 第 2 条删除并注明理由；第 6 条收缩并注明。
- 结果：6 个 it → 7 个 it，全部通过。

## 3. 注入反证（改坏行为，不是格式）

把视图的双层解包改回旧单层（`const list = r?.data ?? []`）：

```
 ❯ R55.logViewer.contract.test.ts (7 tests | 1 failed)
     × 4 运行时真渲染：六真列进 DOM + 零 POST（决定性活断言，软化后旧解包恢复全绿）
AssertionError: 数据表未渲染（日志页仍恒空）: expected null not to be null
```

还原后 `restored_sha256=63651A551129541696467CCEC568399AA652CA094F0F8738BD2C556DCAB6AE31 matches_original=True`。

## 4. 格式无关证明（只改空白）

把视图里的 `Array.isArray(list)` 写成 `Array.isArray( list )`：

```
changed=True
old_needle_after=False        ← 被删掉的旧断言（contains 该 needle）必红
 Test Files  1 passed (1)     ← 行为断言仍绿
      Tests  7 passed (7)
```

文件按备份字节还原（SHA 同上）。

## 5. 门禁（exit code）

| 命令 | 结果 |
|---|---|
| `cd oa4rust && pnpm exec vitest run apps/desktop/src/views/R55.logViewer` | 0（7 tests） |
| `cd oa4rust && pnpm typecheck` | 0 |
| `cd oa4rust && pnpm test`（全量） | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |

## 6. 限制

- 第 1 条与第 3 条仍是源码/夹具级断言：它们验证的是后端实现与 mock 自证，前端行为断言替代不了。
- 本轮只做一个族（R55）；note 083 §7 其余族仍未动。
