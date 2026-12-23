# t413 台账：DataList 切换数据集预览失败仍显示旧行旧条数

## 1. 改动

- `augmentor/web/src/components/DataList.tsx`（任务描述里给的路径在 pages 下，实际组件位于 components 下，未新建文件）：
  - 预览 effect 一开始（序号仍为当前）就 `setItems([])` / `setTotal(0)` / `setPreviewError(null)`：
    切数据集后的加载过场里不再拿上一个文件的行充数，失败时也不会把旧预览挂在新文件名下。
  - `catch` 从 `message.error` 转瞬 toast 改为 `previewError` 持久错误面；移除未再使用的 `message` 导入。
  - 卡片内新增 `ResultError`（复用 `augmentor/web/src/components/ResultError.tsx`）：标题
    「加载数据预览失败」、后端 detail 与「重试」按钮；重试只推进 `reloadKey`，
    取数仍由同一只 effect 拥有，不会出现第二套请求路径。
  - `!value || !showPreview` 分支同时清错误，避免残留到下一次选择。
- 新增 `augmentor/web/src/components/DataList.preview.test.tsx`：两支用例
  （① 失败清旧行旧条数 + 持久错误 + 重试恢复；② 加载过场里旧行立即消失）。

## 2. 依据

- t411 只读盘点候选 1：`augmentor/web/src/components/DataList.tsx:59-72` 的 catch 只 toast。
- 同文件已有口径：`augmentor/web/src/components/DataList.fileOptions.test.tsx` 钉住
  「失败持久错误 + 重试、保留上次成功列表」；本任务把同一口径补到预览取数。
- 旧行为反证：新用例在旧代码上 2 failed（见 §3），不是先改代码再补断言。

## 3. 验证

- RED（旧代码 + 新用例）：`npx vitest run src/components/DataList.preview.test.tsx` → 2 failed：
  - ② 切到 b.json 后 `A 的问题` 仍挂在表格里（waitFor 超时）；
  - ① 预览失败后旧行与「共 2 条」原样保留，且找不到「加载数据预览失败」错误面。
- GREEN（修复后）：同命令 → 2 passed。
- 定向回归：`npx vitest run src/components/DataList.preview.test.tsx src/components/DataList.test.tsx src/components/DataList.fileOptions.test.tsx src/components/DataList.a11y.test.tsx`
  → 4 文件 9 passed（含既有竞态、三态、可及名用例）。
- `npx tsc --noEmit` EXIT 0；`npx eslint src/components/DataList.tsx src/components/DataList.preview.test.tsx --max-warnings 0` EXIT 0。
- 文档引用棘轮 `tests/unit/test_comment_refs_a184.py`、`tests/unit/test_doc_line_refs_l79.py`、`tests/unit/test_line_ref_content_audit_l342.py` 定向跑：65 passed / 1 failed；
  唯一失败是 a184 的 scratch pair（现量 1476 = 2 + 1474，常数 1474），把本台账临时移走后同样失败
  ⇒ 是 HEAD 上既有的语料增长漂移（t292 台账已注明），不是本台账引入；未在本任务内擅自重钉常数。

## 4. 结果

- 提交 A：`330e50052`（代码 + 用例，2 文件 +135/−3）；提交 B：本台账。
- 仅 augmentor/ 内改动；共享工作树中的其它项目改动未触碰、未暂存。

## 5. 遗留风险

- 加载开始即清空 ⇒ 切大数据集时会短暂看到空表（Table 自带 loading 盖住）。
  这是有意的取舍：宁可空表，也不要旧行冒充新数据集。
- 搜索框 onSearch 也会走同一 effect 清空重取，行为与切换数据集一致，未另做区分。
- 错误面只覆盖预览取数；文件列表三态仍由 FileOptionsStatus / 外部 fileOptions 负责（t325 口径不变）。
