# augmentor t376 版本管理页展示父版本继承关系

任务：t376（api-contract-audit）· 来源 t108 UI 待办 · 范围仅 `augmentor/web/src/pages/Versions.tsx` 与同名测试、本台账

## 1 改动内容

- `augmentor/web/src/pages/Versions.tsx:77`：新增 `ParentVersion({ parentVersion, testId })`，区分三态：非空字符串渲染紫色 `<Tag>`；`null` 渲染「初始版本（无父版本）」；`undefined`（旧后端未回填字段）渲染「父版本未知」，不谎称初始版本。
- `augmentor/web/src/pages/Versions.tsx:405-411`：版本列表在「版本 ID」后新增「父版本」列（`data-testid="parent-version"`）。
- `augmentor/web/src/pages/Versions.tsx:703-706`：详情弹窗在「创建时间」后新增「父版本」行（`data-testid="detail-parent-version"`）。
- `augmentor/web/src/pages/Versions.test.tsx:51-69`：默认 `getVersions` / `getVersion` 桩补 `parent_version`（`v-1` 为 `null`，`v-2` 为 `'v-1'`）。
- `augmentor/web/src/pages/Versions.test.tsx:192-260`：新增 `describe('Versions 父版本继承（t376）')` 三条用例：列表显示父版本/初始文案且既有列完好；详情弹窗展示 `v-2 → v-1`、`v-1 → null`；旧后端字段缺失显示「父版本未知」。

## 2 参考依据

- 契约：`augmentor/web/src/types/api.ts:283-284`、`augmentor/web/src/schemas/main-schemas.ts:191-192` 已声明 `parent_version?: string | null`；后端 `augmentor/api/routes/version.py:147,247` 已回填父子关系。
- 遗留待办：`augmentor/docs/ops/augmentor-t108-contract-medium-fixes.md:93` 将「前端展示父版本继承」列为未做 UI 项。
- 页面现状：`Versions.tsx` 原有 735 行，列表列与详情弹窗均未消费 `parent_version`。

## 3 验证方式

- RED：`cd augmentor/web && npx vitest run src/pages/Versions.test.tsx -t '父版本继承' --reporter=dot` ⇒ 3 failed（`parent-version` / `detail-parent-version` 节点缺失）。
- GREEN：
  ```
  cd augmentor/web && npx vitest run \
    src/pages/Versions.test.tsx \
    src/pages/Versions.rollback.test.tsx \
    src/pages/Versions.urlState.test.tsx --reporter=dot
  npx tsc --noEmit
  npx eslint src/pages/Versions.tsx src/pages/Versions.test.tsx --max-warnings 0
  ```

## 4 实际结果

- RED：3 failed；GREEN：**3 files / 27 passed**，无 skipped；`tsc --noEmit` 与 `eslint --max-warnings 0` 均 0。
- 中途修正一处测试夹具：`name: /关闭/` 不匹配 antd 渲染的「关 闭」按钮且污染 mock 队列，改为 `name: 'Close'` 后稳定通过（产品代码未因此改动）。
- `prettier --write` 曾顺带改基线原有 `:269-272` 一处无关换行，已还原以保持手术式改动；新增代码符合 Prettier 风格。

## 5 遗留风险

- 旧后端不返回 `parent_version` 时只显示「父版本未知」，避免把缺失字段误判为初始版本；如需展示完整血缘链仍需后端提供整链数据。
- 列表新增一列使表格更宽，窄屏下需横向滚动；未改动列宽或响应式配置。
- 仅跑定向 Vitest / tsc / eslint，未跑浏览器视觉验收或全量前端测试；仓库内其他成员并行改动未纳入本提交。
