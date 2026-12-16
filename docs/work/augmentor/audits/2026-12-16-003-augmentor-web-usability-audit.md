# augmentor/web 可用性审计（2026-12-16）

范围：`augmentor/web` 全部页面、组件与 `services/api.ts`。方法：静态通读 + 脚本对账（动作按钮的
loading/disabled、Modal 的 confirmLoading、catch 分支的用户反馈、后端 `@router` 与 api.ts 调用的
双向端点对账）。只读审计，未改任何代码，未跑全量 pytest。

## 一、总体对账（无缺陷面）

- **端点覆盖**：后端 81 条 method+path 对前端 85 次调用，两个方向都 0 条缺失（前端补 `/api`
  前缀后全部匹配）。api 底座 `axios.create({ baseURL: VITE_API_BASE || '/api', timeout: 30000 })`
  见 `src/services/api.ts:172-175`；错误漏斗 `apiErrorDetail`（`api.ts:263`，401 时附
  「去配置管理→写操作鉴权填 key」）。
- **无死 API**：api.ts 87 个导出里页面从未调用的只有 `API_KEY_STORAGE_KEY` 与
  `BULK_REQUEST_TIMEOUT_MS` 两个常量。
- **路由完整**：`src/App.tsx:148-158` 十一条 Route（全部 lazy），11 个页面全部挂载。
- **无空 catch**：所有 `catch` 块至少有一条 `console.error` 或 `message.*`；浮动 promise 粗筛无命中。

## 二、缺陷清单（按严重度）

### 1. [medium] 版本回滚一键执行：无确认、无 loading、无防重

- 证据：`src/components/VersionTimeline.tsx:41-49` 的 `handleRollback` 直接 `await rollbackVersion`，
  按钮 `:64-73` 只有 `onClick`，既没有 `Popconfirm` 也没有 loading/disabled。
- 影响：回滚是覆盖式破坏操作（当前数据被旧版本替换），单击即生效，误点或双击会连续回滚两次，
  且失败前无任何「正在执行」反馈。
- 建议：按钮包一层 `Popconfirm`（title「回滚会覆盖当前数据，确认？」），并加
  `rollbackLoading === version.version_id` 的 loading/disabled。

### 2. [medium-low] Versions 页整页无加载态，创建/对比 Modal 可双击重复提交

- 证据：`src/pages/Versions.tsx:260` 的 Table 无 `loading`；操作按钮 `:206-235`、`:244-256` 无
  loading/disabled；创建与对比 Modal 的 `onOk` 无 `confirmLoading`（`:262`、`:305`）。
- 影响：慢请求期间页面看起来没反应；连点 `onOk` 会重复 `createVersion` / 重复对比请求。
- 建议：加一个页面级 `loading` 传给 Table；两个 Modal 加 `confirmLoading`（执行中置 true）。

### 3. [medium-low] Analysis 自动加载失败完全静默

- 证据：`src/pages/Analysis.tsx:271-277` `loadFiles` 与 `:279-287` `loadAnalysis` 的 catch 只
  `console.error`；两者由 `:290-298` 的 useEffect 在进入页面/切文件时自动触发。
- 影响：后端不可达或文件损坏时，页面停在旧数据/空表格，用户看不到任何失败提示。
- 建议：catch 里补 `message.error(apiErrorDetail(err, '加载数据失败'))`（或页面内 Alert）。
  对照：`Augmentation.tsx:142`、`Augmentation.tsx:153`、`Settings.tsx:125` 的静默 catch 均有注释
  说明可恢复性，属有意为之。

### 4. [low-medium] Export 页「批量导出」实为单文件，且 stem 命名会静默互相覆盖

- 证据：`src/pages/Export.tsx:166` 多选 Select 的 `options` 恒为单个选中文件
  `options={file ? [{ label: file, value: file }] : []}`；`Export.tsx:78-81` 以
  `name.replace(/\.[^.]+$/, '')` 作数据集名。
- 影响：用户以为能一次选多份；一旦 options 放开，同名不同扩展的文件会在后端映射到同一数据集名
  而静默覆盖。
- 建议：要么真做多选（options 用文件全名、提交按全名），要么把文案改为「导出当前文件」；
  stem 撞名时给出提示。

### 5. [low] 数据删除按钮无二次确认

- 证据：`src/pages/DataManagement.tsx:568-577` 的 danger 删除按钮直接
  `onClick={() => handleDelete(absoluteIndex(index))}`，周边无 `Popconfirm`。
- 影响：删除单条数据不可逆，误点即丢。
- 建议：套 `Popconfirm`（title 带条目摘要），执行中禁用。

### 6. [low] Settings：空模型列表会把默认模型清成空串

- 证据：`src/pages/Settings.tsx:198`/`:651` 保存时无条件送 `default_model`（模型列表加载失败时
  该值为 `''`）；后端 `augmentor/api/routes/config.py:246-248` 以 `"default_model" in updates`
  判断（`model_dump(exclude_none=True)` 不过滤空串），于是 `''` 被赋给 `p.config.default_model`
  并落盘。
- 影响：模型接口偶发失败后随手点保存，会把默认模型清空（下次启动回退到内置默认，行为静默变化）。
- 建议：前端在 `defaultModel === ''` 时不送该键，或后端改为 `if updates.get("default_model"):`。

### 7. [low] Settings：API key 存未 trim 原值，却用 trim 后值判断「已存」

- 证据：`src/pages/Settings.tsx:234-242`：`setApiKey(apiKeyInput)` 存原值，
  `setApiKeyStored(!!apiKeyInput.trim())` 存判定值。
- 影响：带首尾空格的 key 会被标记为已配置，但请求头里带的是含空格的原值，后端鉴权会失败。
- 建议：保存前 `apiKeyInput.trim()`。

### 8. [low] DataList 预览请求竞态

- 证据：`src/components/DataList.tsx:49-56` 预览请求无取消、无请求序号；快速切换文件时先发后到的
  旧响应会覆盖新预览。
- 建议：用递增序号或 AbortController，只采纳最后一次请求的结果。

### 9. [low] 共用 loading：多个操作同时转圈，无法区分谁在跑

- `src/pages/Analysis.tsx:657/660/692/711/765/806/887` 全部按钮共用同一只 `loading`；
  `src/components/ExportDialog.tsx:48` 预览与导出共用；`src/pages/Multimodal.tsx:52` 两只表单共用；
  `src/pages/Security.tsx:57` 三只按钮共用；`src/pages/DataManagement.tsx:632-644` 四个导出按钮
  完全无 loading。
- 建议：按操作拆成独立 loading（或至少给导出按钮加 `exportingFormat`）。

### 10. [minor] 其他小项

- `src/pages/DataManagement.tsx:673-677` 编辑 Modal 的 `onOk` 无 `confirmLoading`（可双击保存）。
- `src/pages/Multimodal.tsx:132-145` 单条处理表单无必填校验（三个字段可全空提交，靠后端 400）。
- `src/pages/Dashboard.tsx:50-54` health 未返回时显示「未知」并染红，加载期看起来像故障。
- `src/pages/Settings.tsx:486`/`:534` 正文里的 `**…**` markdown 星号原样显示。
- `src/pages/Augmentation.tsx:301` 刷新断点按钮无 loading（重复点击只会多发一次请求）。
- `src/pages/System.tsx:993-1010`「依赖边」按钮用 `window.prompt` 且无 loading（风格问题）。

## 三、逐页结论

| 页面 | 结论 |
| --- | --- |
| Dashboard | 基本良好；健康卡加载期显示「未知/红」（minor） |
| DataManagement | 上传/表格有 loading；导出四键无 loading、删除无确认、编辑 Modal 无 confirmLoading |
| Analysis | 操作按钮有 loading；两个自动加载 catch 静默（主要缺口） |
| Augmentation | 良好；刷新断点无 loading |
| Export | 批量导出名不副实 + stem 覆盖风险 |
| Multimodal | 共用 loading、无必填校验 |
| Quality | 良好：统一 `run` 助手包 loading + 错误提示 |
| Security | 良好；共用 loading、未选数据集直发 |
| Settings | 两处数据一致性问题（default_model 空串、key 未 trim）+ 共享 loading |
| System | 良好：busy 令牌细分到操作/行；备份/迁移/流式都有 loading 与错误提示 |
| Versions | 整页无 loading、Modal 无 confirmLoading |

## 四、建议修复顺序

1. VersionTimeline 回滚确认 + loading（破坏性操作）。
2. Versions 页 loading 与 Modal confirmLoading。
3. Analysis 自动加载失败提示。
4. Export 批量语义与命名冲突。
5. 其余 low/minor 随下次改动静默带上即可。
