# 2026-12-20 R537 文档域字段诚实性断言收口

- 任务：t827（attempt 2），note 088 分诊表 #36（P1，标"1 条断言"，226 行）
- 指定行文件：`apps/desktop/src/views/R537.documentDetailFields.contract.test.ts`（目标 ContentDetailView.vue）
- 纪律：只改该族测试 + 本 note；未编辑 note 088 / 134；未碰 `.local.keys`；未 git 操作。

## 背景与判定口径

分诊表 #36 标"1 条断言"指 ④ 的 `expect(SRC).not.toMatch(/detail\.category_id/)`（行187）——唯一的源码文本断言；其余大量 `expect(text).toContain(...)` 真挂载行为断言脚本未数到。原测试 9 it：①②③④⑤ 真挂载、⑥ evalRow 调用级行为、⑦⑧⑨ 内存变异元测试。参照同族 t523/t614 四板斧。

## 逐条判定

| 原断言 | 判定 | 覆盖 / 理由 |
|---|---|---|
| ①②③④⑤ 真挂载行为（栏目取 category_name/article 回落/说明行域限定/不直出 UUID/更新人恒占位） | **保留** | 已是真实视图 DOM 挂载行为断言 |
| ④-行187 `expect(SRC).not.toMatch(/detail\.category_id/)` | **删** | 源码接线负向断言，由 ④ DOM 的 `not.toContain(uuid)` + `ddFor('栏目')==='—'` 覆盖；注入 `cat_id_first`（把 category_id 加进栏目表达式首位）精确红④，证明 DOM 断言确实覆盖 |
| ⑥⑦ evalRow 从源码抽 mustache 表达式执行（栏目优先级 + 兼容 category/column） | **保留（调用级行为）** | 执行真实源码表达式，非源码文本比对 |
| ⑧ guardNoCreatorAsUpdater（更新人不取 creator） | **保留，改 evalRow 断言** | 原为 guard 函数 + 内存变异；改为直接 `evalRow('更新人', {creator:'p-1'})==='—'` 调用级行为断言 |
| ⑨ guardNoteDomainOnly（说明行限定 document 域） | **删，由 DOM 覆盖** | 说明行域限定由 ③ 真挂载直接断言（document 有/ article 无），无需内存变异 guard |
| ⑦⑨的 guardCategoryNameFirst / guardNoteDomainOnly + dropCategoryName/creatorAsUpdater/noteAlways 变异常量 | **删** | 覆盖者 = ①③⑤ 真挂载 DOM + 外部注入反证 |

改写后 8 独立 it：①-⑤ 真挂载、⑥⑦⑧ 调用级行为（源码表达式执行）。rowExpr 正则改容忍空白/引号（`<dt>\s*label\s*</dt>\s*<dd>\s*\{\{\s*(.*?)\s*\}\}\s*</dd>`）。删除 noteLine + 三个变异常量 + 三个内存变异 guard 测试。

## 外部注入反证（改真实源文件 → 实跑判红 → SHA256 还原）

源文件 `ContentDetailView.vue` SHA256 基准 `479BD5385C52A18C8392DA5F045CE7C570570D368BE6F7B71780376DBA3D9B4C`。

| 注入 | 变异 | 精确红 | SHA |
|---|---|---|---|
| cat_no_name | 栏目表达式去 category_name 优先级 | ① ⑥ | 还原一致 |
| cat_id_first | 栏目表达式加 category_id 首位 | ④ | 还原一致 |
| creator_updater | 更新人行改 `String(detail.creator ?? '—')` | ② ⑤ ⑧ | 还原一致 |
| note_always | 说明行 `v-if="isDocumentSource"` → `v-if="true"` | ② ③ | 还原一致 |

各 `EXIT=1`、精确红对应 it、其余绿；`finally` 还原后 SHA 均等于基准。`cat_id_first` 红④ 是关键证据：证明 ④ 的 DOM 断言确实覆盖了被删除的源码接线断言（行187）。

## 格式无关证明（只改空白/引号）

栏目行做等价格式变异（`<dt>栏目</dt><dd>{{` → `<dt> 栏目 </dt> <dd> {{`），行为不变：
- 旧 rowExpr 精确正则命中 **False**（旧断言会红）
- 新容忍正则 + 真挂载：`Tests 8 passed (8)`，`FORMAT_PROOF_EXIT=0`（全绿）
- 还原 SHA256 一致。

## 门禁

| 命令 | 结果 |
|---|---|
| `npx vitest run src/views/R537.documentDetailFields.contract.test.ts`（原 9 it / 改写后 8 it） | 9 passed（基线）/ 8 passed（改写），exit 0 |
| 4 组外部注入 + 格式无关 | 各 exit 1 / 格式证明 exit 0，SHA 还原一致 |
| `npm run typecheck`（= `tsc --noEmit`） | exit 0 |
| `node scripts/check-docs-integrity.mjs`（写入本 note 后） | 58 份 solutions、失效 0，DOCS_EXIT=0 |

工作树核对：`git status --short` 仅目标测试文件 M + 新 note ??；`ContentDetailView.vue` 源文件无残留（各注入 + 格式变异均已还原，SHA 一致）。

## 结论

指定行 #36 的契约断言已收口：①②③④⑤ 真挂载行为 + ⑥⑦ 调用级行为保留，⑧ 内存变异 guard 改 evalRow 调用级断言；唯一的源码文本断言（行187 category_id 负向）删除由 DOM 覆盖并注入证明；⑨ 内存变异 guard 删除由 ③ DOM 覆盖。4 组外部注入精确红 + SHA 还原、格式无关证明通过。
