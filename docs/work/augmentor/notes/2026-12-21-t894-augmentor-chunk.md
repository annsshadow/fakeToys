# t894 augmentor-web chunk 告警处置（2026-12-21）

- 任务：t894（round4 候选，augmentor-web 构建告警处置）
- 执行：aug-oc2，attempt 2（attempt 1 刚派发即被重分配，无实质改动）
- 边界：不碰 `.local.keys`、不 git add/commit/push、不引入新依赖

## 1. 取证（只读取证，先跑门禁拿原文）

```
node scripts/check-warnings.mjs --only augmentor-web --verbose
→ FAIL（exit=0，告警 1 条）
  (!) Some chunks are larger than 1200 kB after minification:
    - dist/assets/antd-vendor-*.js
```

直接构建拿精确体积（`cd augmentor/web && npm run build`）：

| chunk | 体积 | gzip | 判定 |
|---|---|---|---|
| `antd-vendor` | 1214.27 kB | 384.51 kB | 越线 14.27 kB（阈值 1200） |
| `echarts-vendor` | 561.55 kB | — | 正常 |
| `api` | 168.02 kB | — | 正常 |
| 应用自身最大（`index`） | 46.13 kB | — | 正常 |

`check-warnings.mjs` 的 `CHECKS` 中 augmentor-web 项：`cmd='npm run build && npm run lint'`，`pattern=PATTERNS.vite`（匹配 `(!)` 告警头），故任何 Vite 体积告警都会让该组判红。

## 2. 分析（最大依赖与根因）

根因：`antd@6.7.4` 把 `@ant-design/icons`（源码 `es` ≈2.90 MB、`lib` ≈3.94 MB）一并吞进 `antd-vendor`，使其从注释声称的 ≈1055 kB 涨到 1214 kB。`vite.config.ts` 的 `manualChunks` 只按 `/node_modules/antd/` 与 `/node_modules/@ant-design/` 通配分块，未把 icons 单独拆出。

## 3. 处置（方案①：真拆包）

`augmentor/web/vite.config.ts` 的 `manualChunks` 在 `@ant-design/` 通配**之前**插入 icons 判断：

```ts
if (id.includes('/node_modules/@ant-design/icons/')) {
  return 'antd-icons-vendor'
}
```

顺序必须如此：icons 路径同时命中 `@ant-design/` 通配，若放在通配之后永远走不到。同步更新了两处过时注释（chunkSizeWarningLimit 与 manualChunks 的说明）。

- `vite.config.ts` SHA256：改前 `7555A3CFDD3FEB24310D87A8989796D16A5829D19665456B9DECA0407A5FF8BC` → 改后 `DD420F349EA0CB32D369A6BEDB01D9F1A34FA03E2EA7C945B5841AC9C09A14AB`

未选方案②（抬阈值）：会掩盖真实增长，违反「判据只降不升、先问为什么涨」的仓库纪律。

## 4. 验证（改后门禁）

| 检查 | 命令 | 结果 |
|---|---|---|
| 拆包体积 | `npm run build` | `antd-vendor` 1214.27 → **1153.51 kB**；`antd-icons-vendor` 独立 **61.40 kB**；告警消失 |
| warning 组 | `node scripts/check-warnings.mjs --only augmentor-web --verbose` | **PASS**（1 项 1 通过 / 0 失败），EXIT=0 |
| 全量测试 | `npm test` | **60 文件 / 584 用例全绿**，EXIT=0 |
| 构建产物体检 | `node scripts/check-dist.mjs` | **体检通过**（入口 45.2 kB ≤50、11 页 chunk 齐全、首屏无 echarts、大 vendor 未超基线），EXIT=0 |

RED→GREEN 证据链：改前 `check-warnings --only augmentor-web` FAIL（1214 kB 告警）→ 改后同一命令 PASS（1153 kB）。任务未强制注入反证，此天然前后对照即为可证伪证明。

### 附带强化：check-dist 补 icons 基线守卫

`augmentor/web/scripts/check-dist.mjs` 检查项 5 原基线表不含 icons chunk。补入后拆包结果本身可证伪：

```js
const VENDOR_BASELINES = [
  ['antd-vendor-', 1200],
  ['antd-icons-vendor-', 200],
  ['echarts-vendor-', 1500],
  ['react-vendor-', 300],
]
// t894：icons 必须是独立 chunk；若被撤并回 antd-vendor，后者会涨到 1214 kB 越线告警。
if (!byPrefix('antd-icons-vendor-').length) fail('缺少 antd-icons-vendor-*.js（t894 拆包被撤回？）')
```

若有人撤回拆包配置：icons 并回 `antd-vendor` → 后者 1214 kB 撞 antd 基线 + 存在性断言双红。补守卫后 `check-dist.mjs` 重跑仍 EXIT=0。

## 5. 改动文件

- `augmentor/web/vite.config.ts`（manualChunks 拆包 + 注释）
- `augmentor/web/scripts/check-dist.mjs`（icons 基线 + 存在性守卫）
- `docs/work/augmentor/notes/2026-12-21-t894-augmentor-chunk.md`（本 note）

产品源码零改动；未引入新依赖；未 git 操作；未碰 `.local.keys`。
