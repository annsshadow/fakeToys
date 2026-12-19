# augmentor 反向接口审计：后端路由 → 前端调用点（t478）

- 日期：2026-12-19
- 方向：与 t476（前端调用 → 后端路由）相反：枚举 `augmentor/api` 的全部 FastAPI 路由，再看 `augmentor/web` 是否调用。
- 方法（可复现）：Python 扫描 `api/**/*.py` 的 `@router.<method>("path")` 并拼上 `APIRouter(prefix=...)`；扫描 `web/src` 全部非测试 `.ts/.tsx/.js/.jsx` 里的路径字面量（`'/...'`、`"/..."`、模板串），将 `{param}`/`${...}` 归一为通配后逐段匹配（前端可多出查询/后缀段，自动对 `/api` 前缀做有/无两种变体）。

## 汇总

- 后端路由：**83** 条
- 前端生产代码有调用点：**82** 条
- 未调用：**1** 条 → `GET /metrics`（运维出口，合理）
- 结论：**未发现死接口，也未发现「本应有 UI 入口却没接」的功能缺失**。本单零代码改动，故无注入反证（任务要求「若做了修复」）。

## 唯一未调用项

| 路由 | handler | 判定 | 依据 |
|---|---|---|---|
| `GET /metrics` | `api/routes/metrics.py:134` | **合理（运维用途）** | Prometheus 文本出口，`METRICS_ENABLED` 默认关；消费方是抓取器不是 web UI |

## 完整对照表（83 条）

| 路由 | 前端调用点（首个命中） | 判定 |
|---|---|---|
| `GET /api/analyze/{filename}` | `web/src/services/api.ts:595` | 已接（前端生产代码有调用点） |
| `POST /api/audit` | `web/src/services/api.ts:938` | 已接（前端生产代码有调用点） |
| `GET /api/augment/checkpoints` | `web/src/services/api.ts:559` | 已接（前端生产代码有调用点） |
| `DELETE /api/augment/checkpoints/{task_id}` | `web/src/services/api.ts:571` | 已接（前端生产代码有调用点） |
| `GET /api/augment/progress` | `web/src/services/api.ts:547` | 已接（前端生产代码有调用点） |
| `GET /api/augment/report/{task_id}` | `web/src/services/api.ts:588` | 已接（前端生产代码有调用点） |
| `POST /api/augment/start` | `web/src/services/api.ts:534` | 已接（前端生产代码有调用点） |
| `POST /api/cache/response/clear` | `web/src/services/api.ts:862` | 已接（前端生产代码有调用点） |
| `GET /api/config` | `web/src/services/api.ts:812` | 已接（前端生产代码有调用点） |
| `POST /api/config` | `web/src/services/api.ts:812` | 已接（前端生产代码有调用点） |
| `DELETE /api/data/delete/{filename}` | `web/src/services/api.ts:468` | 已接（前端生产代码有调用点） |
| `POST /api/data/export` | `web/src/services/api.ts:500` | 已接（前端生产代码有调用点） |
| `GET /api/data/list` | `web/src/services/api.ts:404` | 已接（前端生产代码有调用点） |
| `GET /api/data/load/{filename}` | `web/src/services/api.ts:439` | 已接（前端生产代码有调用点） |
| `PUT /api/data/update/{filename}` | `web/src/services/api.ts:458` | 已接（前端生产代码有调用点） |
| `POST /api/data/upload` | `web/src/services/api.ts:488` | 已接（前端生产代码有调用点） |
| `POST /api/dataset/aggregate` | `web/src/services/api.ts:1343` | 已接（前端生产代码有调用点） |
| `POST /api/dataset/auto-config` | `web/src/services/api.ts:1080` | 已接（前端生产代码有调用点） |
| `POST /api/dataset/compare` | `web/src/services/api.ts:1185` | 已接（前端生产代码有调用点） |
| `POST /api/dataset/convert` | `web/src/services/api.ts:1211` | 已接（前端生产代码有调用点） |
| `POST /api/dataset/evaluate` | `web/src/services/api.ts:1002` | 已接（前端生产代码有调用点） |
| `POST /api/dataset/features` | `web/src/services/api.ts:1168` | 已接（前端生产代码有调用点） |
| `POST /api/dataset/impact` | `web/src/services/api.ts:1104` | 已接（前端生产代码有调用点） |
| `POST /api/dataset/language-profile` | `web/src/services/api.ts:978` | 已接（前端生产代码有调用点） |
| `POST /api/dataset/merge` | `web/src/services/api.ts:1237` | 已接（前端生产代码有调用点） |
| `POST /api/dataset/rag` | `web/src/services/api.ts:1369` | 已接（前端生产代码有调用点） |
| `POST /api/dataset/sample` | `web/src/services/api.ts:1310` | 已接（前端生产代码有调用点） |
| `POST /api/dataset/search` | `web/src/services/api.ts:1042` | 已接（前端生产代码有调用点） |
| `POST /api/dataset/semantic-search` | `web/src/services/api.ts:1125` | 已接（前端生产代码有调用点） |
| `POST /api/dataset/split` | `web/src/services/api.ts:1270` | 已接（前端生产代码有调用点） |
| `POST /api/dataset/stats` | `web/src/services/api.ts:1153` | 已接（前端生产代码有调用点） |
| `POST /api/dataset/translate` | `web/src/services/api.ts:1811` | 已接（前端生产代码有调用点） |
| `POST /api/dataset/validate` | `web/src/services/api.ts:1062` | 已接（前端生产代码有调用点） |
| `GET /api/dataset/vector-status` | `web/src/services/api.ts:1018` | 已接（前端生产代码有调用点） |
| `GET /api/demo/data` | `web/src/pages/DataManagement.tsx:282` | 已接（前端生产代码有调用点） |
| `POST /api/export/batch` | `web/src/services/api.ts:761` | 已接（前端生产代码有调用点） |
| `GET /api/export/formats` | `web/src/services/api.ts:734` | 已接（前端生产代码有调用点） |
| `POST /api/export/preview` | `web/src/services/api.ts:747` | 已接（前端生产代码有调用点） |
| `GET /api/health` | `web/src/services/api.ts:838` | 已接（前端生产代码有调用点） |
| `POST /api/leakage/check` | `web/src/services/api.ts:919` | 已接（前端生产代码有调用点） |
| `GET /api/models` | `web/src/services/api.ts:832` | 已接（前端生产代码有调用点） |
| `GET /api/multimodal/formats` | `web/src/services/api.ts:774` | 已接（前端生产代码有调用点） |
| `POST /api/multimodal/process` | `web/src/services/api.ts:793` | 已接（前端生产代码有调用点） |
| `POST /api/multimodal/scan` | `web/src/services/api.ts:802` | 已接（前端生产代码有调用点） |
| `GET /api/privacy/patterns` | `web/src/services/api.ts:885` | 已接（前端生产代码有调用点） |
| `POST /api/privacy/sanitize` | `web/src/services/api.ts:904` | 已接（前端生产代码有调用点） |
| `POST /api/quality/annotate` | `web/src/services/api.ts:717` | 已接（前端生产代码有调用点） |
| `POST /api/quality/benchmark` | `web/src/services/api.ts:725` | 已接（前端生产代码有调用点） |
| `POST /api/quality/clean` | `web/src/services/api.ts:712` | 已接（前端生产代码有调用点） |
| `POST /api/quality/dedup` | `web/src/services/api.ts:689` | 已接（前端生产代码有调用点） |
| `POST /api/quality/evaluate` | `web/src/services/api.ts:677` | 已接（前端生产代码有调用点） |
| `POST /api/quality/health-gate` | `web/src/services/api.ts:1744` | 已接（前端生产代码有调用点） |
| `POST /api/quality/outliers` | `web/src/services/api.ts:953` | 已接（前端生产代码有调用点） |
| `POST /api/quality/profiling` | `web/src/services/api.ts:963` | 已接（前端生产代码有调用点） |
| `POST /api/quality/report` | `web/src/services/api.ts:700` | 已接（前端生产代码有调用点） |
| `GET /api/status` | `web/src/services/api.ts:851` | 已接（前端生产代码有调用点） |
| `POST /api/system/auto-test` | `web/src/services/api.ts:1621` | 已接（前端生产代码有调用点） |
| `GET /api/system/backups` | `web/src/services/api.ts:1390` | 已接（前端生产代码有调用点） |
| `POST /api/system/backups` | `web/src/services/api.ts:1390` | 已接（前端生产代码有调用点） |
| `POST /api/system/backups/cleanup` | `web/src/services/api.ts:1433` | 已接（前端生产代码有调用点） |
| `GET /api/system/backups/verify` | `web/src/services/api.ts:1433` | 已接（前端生产代码有调用点） |
| `DELETE /api/system/backups/{backup_id}` | `web/src/services/api.ts:1433` | 已接（前端生产代码有调用点） |
| `POST /api/system/backups/{backup_id}/restore` | `web/src/services/api.ts:1433` | 已接（前端生产代码有调用点） |
| `GET /api/system/dependencies` | `web/src/services/api.ts:1771` | 已接（前端生产代码有调用点） |
| `GET /api/system/dependency/datasets` | `web/src/services/api.ts:1520` | 已接（前端生产代码有调用点） |
| `POST /api/system/dependency/datasets` | `web/src/services/api.ts:1520` | 已接（前端生产代码有调用点） |
| `DELETE /api/system/dependency/datasets/{dataset_id}` | `web/src/services/api.ts:1833` | 已接（前端生产代码有调用点） |
| `POST /api/system/dependency/edges` | `web/src/services/api.ts:1853` | 已接（前端生产代码有调用点） |
| `GET /api/system/dependency/graph` | `web/src/services/api.ts:1580` | 已接（前端生产代码有调用点） |
| `POST /api/system/migrate` | `web/src/services/api.ts:1648` | 已接（前端生产代码有调用点） |
| `POST /api/system/monitor` | `web/src/services/api.ts:1600` | 已接（前端生产代码有调用点） |
| `POST /api/system/stream` | `web/src/pages/System.tsx:58` | 已接（前端生产代码有调用点） |
| `POST /api/system/validate-config` | `web/src/services/api.ts:1697` | 已接（前端生产代码有调用点） |
| `GET /api/versions` | `web/src/App.tsx:76` | 已接（前端生产代码有调用点） |
| `POST /api/versions/create` | `web/src/services/api.ts:623` | 已接（前端生产代码有调用点） |
| `POST /api/versions/diff` | `web/src/services/api.ts:628` | 已接（前端生产代码有调用点） |
| `GET /api/versions/history` | `web/src/services/api.ts:628` | 已接（前端生产代码有调用点） |
| `DELETE /api/versions/{version_id}` | `web/src/services/api.ts:623` | 已接（前端生产代码有调用点） |
| `GET /api/versions/{version_id}` | `web/src/services/api.ts:623` | 已接（前端生产代码有调用点） |
| `GET /api/versions/{version_id}/data` | `web/src/services/api.ts:634` | 已接（前端生产代码有调用点） |
| `POST /api/versions/{version_id}/rollback` | `web/src/services/api.ts:650` | 已接（前端生产代码有调用点） |
| `GET /api/visualize/{filename}` | `web/src/services/api.ts:601` | 已接（前端生产代码有调用点） |
| `GET /metrics` | 无 | **合理**：运维/Metrics 出口（`api/routes/metrics.py:134`，`METRICS_ENABLED` 默认关，无 UI 入口） |

## 门禁退出码

| 命令 | 退出码 | 结果 |
|---|---|---|
| `cd augmentor/web && npx vitest run` | 0 | 43 files / 530 tests passed |
| `cd augmentor && python -m pytest -q` | 未跑 | 本单未改 Python（零改动），按任务「若改 Python」不适用 |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |

## 限制

- 匹配是路径级的：前端字面量命中后端路径不代表业务参数正确（t476 已核过正向参数面）。
- 未启动服务实跑；结论来自静态枚举 + 全量 web 单测。
