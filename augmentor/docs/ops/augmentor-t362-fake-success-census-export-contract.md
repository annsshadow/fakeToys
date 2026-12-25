# augmentor t362 变更接口假成功普查与导出契约 F3/F4 收口

任务：t362（api-contract-audit）· 范围仅 augmentor/ · 不跑 Docker

## 1 改动内容

- `api/routes/export.py`
  - 新增 `_validate_export_formats`：`POST /api/data/export` 与 `POST /api/export/batch`
    在入口按 `ExportFormat` 校验请求点名的格式名；非法名字返回
    `400 不支持的导出格式: ...。支持: [...]`（与预览面同口径，不再落 500）。
  - 两处 formats 回落从 `request.formats or config.export.formats or None` 改为
    `request.formats if request.formats is not None else (config.export.formats or None)`：
    显式空清单是「一个格式都不导」（A343 族），只有不表态才回退配置。
- `tests/integration/test_api.py`：新增 4 条集成用例（单/批 × 空清单/非法格式）。
- 前端不改：普查未发现第二例「活的」同类假成功。

## 2 参考依据

- A343 族判据：`augmentor/pipeline.py:981`（t396 重钉，原 977-980 为注释跨度）、`augmentor/export.py:435-437`
  （`is not None`，空清单 = 零产物，不是「没表态」）。
- L214 配置语义：`tests/integration/test_api_config_consumption_l214.py:106-114`
  钉死 `config.export.formats=[]` + 省略请求 → 全格式；因此只改请求侧判定。
- A280 / L314 预览面先例：`api/routes/export.py:203-205` 已把不支持的格式落 400，
  `tests/integration/test_api.py:360-370` 为对应守卫。
- t357 回滚假成功：`api/routes/version.py:302-303` 返回动态 `success`，
  `web/src/services/api.ts:675-688` 已把 `success:false` 转成 `MutationRejectedError`，
  两个消费者 `Versions.tsx:219-228`、`VersionTimeline.tsx:42-57` 均已正确处理。

## 3 验证方式

- RED：保留新测试、把 `api/routes/export.py` 临时还原到父提交后运行 4 条新用例
  ⇒ 4 failed（空清单仍按 config 导出 5 种格式；非法格式为 500），随后恢复改动
  （`git diff --stat` 确认无丢失）。
- GREEN：

  ```
  cd augmentor
  python -m pytest "tests/integration/test_api.py::TestExportRoutes" \
      "tests/integration/test_api_config_consumption_l214.py" \
      "tests/unit/test_export.py" --no-cov -q
  ```

## 4 实际结果

- RED 4 failed / 1 passed（同 -k 选择器）；GREEN `74 passed`（--no-cov，避开子集覆盖率门）。
- 假成功普查：后端唯一可能返回 HTTP 200 + `{success:false}` 的变更端点是
  `POST /api/versions/{version_id}/rollback`（`api/routes/version.py:302-303`；
  `augmentor/versioning.py:553-555` 版本不存在返回 False），前端已在 t357 处理。
  其余带 `success` 的变更响应在 200 时恒 true，失败走非 200
  （`augment.py:328/367`、`config.py:353`、`data.py:280/307/634/655`、
  `export.py:123/169`、`system_ops.py:782`（false 先 404）、`version.py:180/320`、
  `status.py:161/165`、`api/schemas.py:15-29`）。未发现第二例活的假成功。

## 5 遗留风险

- 潜在未检查 `success` 的前端消费者（后端目前 200 恒 true，非活 bug）：
  `deleteVersion`、`updateDataItem`、`deleteDataItem`、`exportData`、`batchExport`、
  `updateConfig`、`deleteCheckpoint`。
- 空清单返回 200 + 空产物（而非 400）是刻意按 SDK 语义定的；前端
  `Export.tsx:242` 的 required 规则使批量导出送不出空数组。
- `formats` 仍允许重复项（只受数量上限约束），同名格式会重复转换并覆盖同一文件。
- 批导出空清单仍会创建空输出目录（`export_batch` 先 mkdir）。
- 本轮只跑定向用例，未跑全量后端；未跑 Docker。
