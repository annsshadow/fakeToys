# 草稿回填被表单定义 watcher 覆盖：真修复 + R516 ④ 转行为断言（T693）

- 日期：2026-12-20
- 范围：`oa4rust/frontend/apps/desktop/src/views/StartProcessView.vue`、
  `R516.draftBox.contract.test.ts`、新回归 `StartProcessView.draftPrefill.test.ts`。
- 性质：真缺陷修复（先红后绿）+ 源码文本断言转行为断言。

## 1. 缺陷与复现

`StartProcessView.vue` 的 `watch(definition)` 在表单定义到达时用
`values = initialFormValues(def)` 重算。若草稿值已经先被应用（`applyDraftToForm` 应用后把
`draftForm` 置 null），这次重算就把标题之外的**表单字段**悄悄抹掉——标题因为在别处单独赋值而幸存，
症状因此是「标题还在、表单空了」。

新回归 `StartProcessView.draftPrefill.test.ts`（jsdom，真挂载）：草稿与表单定义由用例编排，草稿值应用后
watcher 才 flush。旧实现 RED 原文：

```
× 继续编辑后标题与表单值都保留
AssertionError: 草稿的表单值被 definition watcher 冲掉了: expected '' to be '草稿事由'
```

## 2. 修法（最小）

- 新增 `draftValues`：草稿的表单值单独留一份，不随 `applyDraftToForm` 的清空而丢；
- `watch(definition)` 重算时叠加它：
  `values.value = def ? { ...initialFormValues(def), ...(draftValues.value ?? {}) } : {}`；
- `pickProcess`（用户显式换流程）清空 `draftForm` / `draftValues`，草稿不会跟着换到别的流程；
- `loadDraft` 同时写入 `draftValues`。

GREEN：新回归 1 passed。

## 3. R516 ④：源码文本断言 → 行为断言

原 ④ 断言五行源码（`route.query.draft`、`draftService.get(id)`、`title.value = draftTitle`、
`values.value = data`、`values.value = { ...initialFormValues(def), ...draft.data }`）。

- 改为真挂载 `StartProcessView`（`@vitest-environment jsdom` + 既有 SDK 替身扩展成按路径回包 +
  vue-query / vue-router 替身），断言草稿箱「继续编辑」后**标题与表单字段都回填真值**：
  `title.value == '草稿标题'`、`.xform-runtime input.value == '草稿事由'`。
- 草稿箱那一半（`router.push({ path: '/approval/start', query: { draft: id } })`）仍是源码判据：
  那是另一支视图的跳转调用，挂载它成本高且与本页判据无关，保留并在此注明。
- **覆盖者**：本支自己 + `StartProcessView.draftPrefill.test.ts`（先红后绿的回归）。
- R516 整份 10 passed（其它用例在 jsdom 下不受影响）。

## 4. 注入证明（改坏行为 → 精确红 → 还原 SHA 一致）

把 watcher 里的 `...(draftValues.value ?? {})` 注入掉（退回旧行为）：

```
× 继续编辑后标题与表单值都保留
AssertionError: 草稿的表单值被 definition watcher 冲掉了: expected '' to be '草稿事由'
```

还原后 `StartProcessView.vue` SHA256 前后一致：

```
D5DBD255DAB75CB0F0F2CA62D0C6452A7592374E3EDCDF48C0BA2A9A388A6DFB
```

## 5. 格式无关证明（只改引号）

把视图里的 `v-model="values"` 改成 `v-model='values'`：

- 行为断言（新回归 + R516）**11 passed**；
- 旧式源码 needle 当场红：
  `AssertionError: 表单值未双向绑定: expected '<template>\n  <div class="start-proce…' to contain 'v-model="values"'`。

随后还原，SHA 回到 `D5DBD255…`。

## 6. 门禁（exit code）

| 命令 | 退出码 | 结果 |
|---|---|---|
| `npx vitest run <新回归 + R516 + R487 behavior>` | 0 | 18 passed |
| `npm run typecheck` | 0 | 全包通过 |
| `npx vitest run`（全量） | 0 | **2708 passed**。期间 AppShell 主题用例曾红（`AssertionError: expected '深色模式' not to be '深色模式'`），那是并行成员在途的 AppShell 改动；他们修好后复跑全绿，与本任务无关。 |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |

## 7. 边界

- 只改了上列三个文件；没有碰 AppShell 那一族的在途改动。
- 未碰 `.local.keys`，未 git add/commit/push。
