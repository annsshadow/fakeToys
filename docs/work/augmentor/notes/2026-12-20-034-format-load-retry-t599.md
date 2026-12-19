# t599 — augmentor/web 失败后可恢复性审计（重试入口/状态复位）

- 日期：2026-12-20
- 任务：t599（attempt 2，`0ef2faa0-6517-4bef-8bb0-562a08934679`）
- 范围：仅 `augmentor/web`，错误提示出现后用户能否重试 / loading 是否复位 / 重试是否重复触发旧请求
- 未 git add / commit / push，未碰 `.local.keys`

## 1. 只读审计结论（先枚举，不盲改）

枚举全仓 `message.error` / `catch` 提示点（约 213 处）与全部 loading/disabled 状态机，逐页定性：

| 位点 | 判定 | 严重度 |
|---|---|---|
| `Analysis.tsx` loadFiles/loadAnalysis（:291-314, Alert :635-653） | 有 `loadError` + Alert「重试」，busyRef 计数防重入 | 健康 |
| `Dashboard.tsx` 四个 query | 只读展示页，无 mutation 卡死；toast 即可 | 非缺陷 |
| `Versions.tsx` runRowAction（:100-127）、创建/回滚/删除/对比/历史 | `busyRef` Set 只删自己的 key，各有 finally 复位 | 健康 |
| `Export.tsx` preview/batch（:51） | busy 状态机 + seq 作废旧响应，catch 清 batchResult | 健康 |
| `Settings.tsx` loadConfig/loadModels/loadFiles + 各 mutation | 只读 toast；mutation 有 finally 复位 | 健康 |
| `System.tsx` dsBusy（:418-445）、edgeLoading（:1119-1152） | try/catch/finally 齐全 | 健康 |
| `Multimodal.tsx` handleProcess / handleScan | 各有 finally 复位 | 健康 |
| 组件层 `DataList.tsx` / `ExportDialog.tsx` / `AugmentForm.tsx` | 各自有 seq / loading 拆分 / finally | 健康 |
| **`Multimodal.tsx` `getMultimodalFormats()`（原 :56-59）** | **失败只 `message.error`，`formats` 保持 null，顶部 Alert 永久停在「正在加载支持的格式…」，无任何页面内重试入口 → 只能整页刷新** | **真缺陷（可恢复性）** |

判据：「用户触发后失败，无任何可恢复路径（不能重试 / 状态卡死）」。唯一命中项是格式清单加载失败；其余各页成功/失败闭环均已在 t33/t39/t43/t501 等前序单加固完成，不重复改。

## 2. 修复（最小，沿用 Analysis 页 loadError + Alert 重试按钮模式）

`augmentor/web/src/pages/Multimodal.tsx`：
- import 增 `useCallback`；
- 新增 `const [formatsLoadError, setFormatsLoadError] = useState('')`；
- useEffect 内调用改为 `loadFormats = useCallback(() => { setFormatsLoadError(''); getMultimodalFormats().then(r => setFormats(r)).catch(err => setFormatsLoadError(apiErrorDetail(err, '加载多模态格式失败'))) }, [])`，`useEffect(() => { loadFormats() }, [loadFormats])`；
- 顶部 Alert：`type={formatsLoadError ? 'error' : 'info'}`，`action={formatsLoadError ? <Button size="small" onClick={loadFormats}>重试</Button> : undefined}`，description 三档（错误文案 / 扩展名 / 正在加载）。

效果：失败后错误文案写入 Alert（不再只靠 3s 消失的 toast），按钮出现；点击重试会先清错误态、再重新拉取；成功后错误态消失、扩展名回填。

## 3. RED → GREEN（原文）

新增 `augmentor/web/src/pages/T599.formatRetry.test.tsx`（vitest + RTL，`vi.mock('../services/api', importOriginal)` 保留 `apiErrorDetail` 真身，只替换三个 service 函数；matchMedia / ResizeObserver 桩）：

- 用例①「失败后给出可见错误与重试按钮，不再停在「正在加载」」：mock rejection `{response:{status:500,data:{detail:'格式清单服务暂时不可用'}}}`，断言 `findByRole('button', {name:/重\s*试/})` + 文案含「格式清单服务暂时不可用」且不含「正在加载支持的格式」。
- 用例②「点重试后成功加载出扩展名，错误态消失」：第一次 rejection、第二次 resolve，点重试后断言出现「支持图像格式：.png、.jpg」且重试按钮消失。

**RED（旧代码）原文**：
```
× ... > 失败后给出可见错误与重试按钮 → Unable to find role="button" and name /重试/
× ... > 点重试后成功加载出扩展名 → Unable to find role="button" and name /重试/
Test Files 1 failed (1)   Tests 2 failed (2)
```
（旧代码无重试按钮，精确可证伪。）

**GREEN 原文**：
```
✓ ... > 失败后给出可见错误与重试按钮，不再停在「正在加载」 307ms
✓ ... > 点重试后成功加载出扩展名，错误态消失 113ms
Test Files 1 passed (1)   Tests 2 passed (2)
```

### 关键坑：antd 6 按钮两字中文自动插空格
GREEN 首轮仍红，dump DOM 定位到根因：antd 6 `<Button>重试</Button>` 渲染成 `<span>重 试</span>`（两字中文间插半角空格），`name:/重试/` 匹配不到。修复代码本身正确（Alert.error + action 按钮 + 错误文案都在）。测试选择器改容错正则 `/重\s*试/` 后 GREEN。清 `node_modules/.vite` 缓存、`prettier --write` 修正嵌套三元缩进后重验。此坑记录在此，避免后续 a11y/交互测试重踩。

## 4. 注入反证（在最终交付字节上做，SHA 还原一致）

最终版本基线 SHA256：
- `Multimodal.tsx` = `898FD2B2CE45CBD075AC12B54264803F2B988407FE0183AE87CE43F9E02A5828`
- `T599.formatRetry.test.tsx` = `A61D233B9B04B54FF21F087E8AAC01F05073FE29F7764F55C32F28E14DB32CC5`

注入：把 Alert 的 `action={...重试按钮...}` 改为 `action={undefined}` → **2 failed**，`Unable to find role="button" and name /重\s*试/`（精确变红）。
字节级还原后重算 SHA256：两文件均与基线完全一致（`MATCH=True`）。临时诊断文件 `T599.debug.test.tsx` 已删除，不进交付。

## 5. 门禁（全绿）

| 命令 | 结果 |
|---|---|
| `pnpm typecheck` | EXIT=0 |
| `pnpm lint`（eslint . --max-warnings 0） | EXIT=0 |
| `pnpm format:check`（prettier --check src） | EXIT=0 |
| `pnpm test`（全量 vitest） | **54 files / 573 tests passed**，EXIT=0 |
| `pnpm build:check`（build + check-dist） | EXIT=0，11 页 chunk 齐全、体积基线内 |

## 6. 改动文件

- 修改：`augmentor/web/src/pages/Multimodal.tsx`
- 新增：`augmentor/web/src/pages/T599.formatRetry.test.tsx`
- 新增：本 note

## 7. 一句话结论

失败后可恢复性审计覆盖全部错误提示与状态机；唯一确定性缺陷是「多模态格式清单加载失败只 toast、无重试入口、Alert 永久停在加载中」，已用最小改动补上错误态 + 重试按钮并配可证伪 RTL 测试与注入反证；其余页面的失败闭环均已健康，不重复改。
