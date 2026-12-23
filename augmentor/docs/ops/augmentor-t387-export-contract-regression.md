# augmentor t387 导出契约回归修复（L259 文案断言 + schema 行号映射）

任务：t387（api-contract-audit）· 来源 t371 独立验收 t362 FAIL · 范围仅 `augmentor/tests/unit/test_name_path_containment_l259.py`、`augmentor/web/src/schemas/full-schemas.ts`、本台账

## 1 改动内容

- `augmentor/tests/unit/test_name_path_containment_l259.py:573`：旧断言 `"导出格式名" in detail` 改为新入口校验文案：
  - `assert "不支持的导出格式" in detail`
  - `assert "../../evilfmt" in detail`
  同一用例的 `:574`「正文不含部署路径」与 `:575`「输出目录之外零产物」断言原样保留；docstring 同步说明 t362/F3 的 `_validate_export_formats` 现在先于 `raise_boundary_error` 拦截。
- `augmentor/web/src/schemas/full-schemas.ts`：注释锚点按后端现量同步（均只改注释行号，不改 schema 形状）：
  - `:96` `export.py:58` → `:76`（BatchExportResponse）
  - `:227` `export.py:73` → `:91`（ExportFormatsResponse）
  - `:232` `export.py:52` → `:70`（ExportResponse）
  - `:402` `export.py:64` → `:82`（PreviewResponse）
  - `:698` `system_ops.py:988` → `:979`（DependencyEdgeDeleteResponse，t370 删锁外预检后下移）

## 2 参考依据

- t371 FAIL：`test_name_path_containment_l259.py:573` 仍断言旧文案，而 t362 在 `augmentor/api/routes/export.py:52-67` 新增 `_validate_export_formats`（`:66` 文案「不支持的导出格式: …」）并在 `:130`/`:165` 先执行；父提交 6ac6ca7f4 该用例 passed，HEAD 1 failed。
- 响应模型现量：`export.py:70` ExportResponse、`:76` BatchExportResponse、`:82` PreviewResponse、`:91` ExportFormatsResponse。
- 契约守卫：`augmentor/web/src/schemas/main-schemas.conformance.test.ts:470-475` 直接读 `full-schemas.ts` 注释里的「文件:行号」并与 `classLine(...)` 比对；t362/t370 移动后端类后旧锚点必然失败。

## 3 验证方式

- RED（修复前）：
  - `cd augmentor && python -m pytest tests/unit/test_name_path_containment_l259.py -q -k boundary_verdict` ⇒ 1 failed（旧文案断言）。
  - `cd augmentor/web && npx vitest run src/schemas/main-schemas.conformance.test.ts` ⇒ 1 failed（BatchExportResponse `expected 76 to be 58`）。
- GREEN（修复后）：
  - `cd augmentor && python -m pytest tests/unit/test_name_path_containment_l259.py -q --no-cov` ⇒ 42 passed。
  - `cd augmentor/web && npx vitest run src/schemas/main-schemas.conformance.test.ts` ⇒ 109 passed。
- 说明：合同里的字面命令（不带 `--no-cov`）会因项目级 `fail-under=99` 覆盖率门返回 1（单文件运行仅 26% 覆盖，无用例失败）；`--no-cov` 是仓内定向运行既有惯例（见 t370 台账 §5）。

## 4 实际结果

- L259 单用例：修复前 failed → 修复后 passed；整文件 42 passed（`--no-cov`）。
- conformance：修复前 1 failed / 108 passed → 修复后 **109 passed**。
- 只改了 2 个 in-scope 源文件 + 本台账；`export.py` 与 `main-schemas.conformance.test.ts` 未改（无需改）。

## 5 遗留风险

- 选择改测试断言而非 `export.py:66` 文案，避免改动对外 400 错误语义；旧「导出格式名」措辞不再存在于该路径。
- `full-schemas.ts` 的行号锚点本质上对后端行号敏感：后端每次搬类都可能失效，后续应由 conformance 测试持续兜底。
- 覆盖率门是项目级配置，定向跑 pytest 仍需 `--no-cov`；本次未跑全量后端测试。
