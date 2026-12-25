# t121 路由兜底、错误重试与 URL 深链状态（augmentor）

> 五段式台账：改动 / 依据 / 验证 / 结果 / 遗留风险。

## §1 元数据

| 字段 | 值 |
|---|---|
| 任务 | t121（timeline tree-3cdad65818f4113b） |
| attempt | 581b139e-04d7-4677-996d-9355148009df |
| 执行主体 | aug-owner（DeepSeek Harness AgentTeams 成员） |
| 日期 | 2026-12-23（Asia/Shanghai） |
| 父提交 | 提交前复核 `git rev-parse HEAD` |
| 判定 | P1 404 兜底 + 重试整页重载；P2 数据集/版本详情 URL 深链与后退闭环；P4 Suspense/空态 aria。Vitest 定向 44 passed、tsc/eslint EXIT 0、真浏览器手测通过 |

## §2 依据与范围

依据：t114 只读审计（App 路由/前端状态持久化）结论：

- 中：`App.tsx:149-161` 无 catch-all，未知地址内容区空白，侧栏仍高亮别的菜单。
- 中低：① 全站零 URL 参数解析（选中文件、页码、版本详情都只在内存 state，刷新即丢、详情不可分享、后退不关弹窗）；② API key 只存内存（`api.ts:192-214`）；③ lazy chunk 加载失败后「重试」无效（`RouteErrorBoundary:59-68` 只重挂载，`React.lazy` 的 rejection 在模块级被缓存）。
- 低：StrictMode 双请求、`Suspense fallback` 无 `role=status`、错误边界不包布局。

范围与取舍：

- 本任务闭环 中（P1）、①（P2）、③（P1）与 fallback aria（P4）。
- ② 评估后**不改**：API key 内存保存是刻意取舍（`api.ts` 注释写明，Settings 页已有「刷新即丢」的说明），改 sessionStorage 只是把凭证留在浏览器里更久、扩大 XSS 面，不值得在不改变威胁模型的前提下动。
- StrictMode 双请求在 dev 下是 React 的刻意行为，生产只跑一次，不改。

写域：`augmentor/**`。未触碰 `oa4rust/`、`laiyipao/`。

## §3 改动

- `web/src/hooks/useUrlState.ts`（新）：`UrlStateApi{active,get,set,back,state}` 与 `useUrlState`、`parsePageParam`；`UrlStateContext` 默认空实现（`active:false`，路由外读写皆 no-op）。
- `web/src/components/UrlStateProvider.tsx`（新）：在 Router 内用 `useSearchParams/useNavigate/useLocation` 实现接口；`set` 函数式合并、`null/''` 删键、可带 `replace/state`；`state` 暴露当前历史条目 state（标记「这条是页面自己 push 的」）。
- `web/src/App.tsx`：`Route path="*"` 兜底；`Suspense` fallback 包 `div role="status" aria-live="polite" aria-label="页面加载中"`；`UrlStateProvider` 包住布局。
- `web/src/pages/NotFound.tsx`（新）：antd `Result` 404「页面不存在」+「返回首页」「打开仪表盘」，并显示 `data-testid=not-found-path` 的原地址。
- `web/src/lib/reloadPage.ts`（新）+ `web/src/RouteErrorBoundary.tsx`：重试改整页重载（去掉 `retryKey` 重挂载），提示改为「重试会整页刷新；仍失败请检查网络或稍后再试」。
- `web/src/pages/DataManagement.tsx`：`dataset/page` 双向同步（用户操作 push、自动选首份/文件消失/越界 clamp 用 replace）；URL 当外部权威（后退/前进/手改地址栏回灌 state）；clamp 的「是否已取回过列表」由 `ref` 改 `state`（见 §4 浏览器回归）。
- `web/src/pages/Versions.tsx`：详情弹窗镜像 `?version=<id>`；关闭时若历史条目是自己 push 的就 `back()` 消费掉，直达深链则 `replace` 抹参；URL→state effect 支持深链直达、后退关弹窗、取不到时清参；关闭同时清空旧详情内容。
- 新增/更新测试：`web/src/App.routing404.test.tsx`、`web/src/RouteErrorBoundary.reload.test.tsx`、`web/src/pages/DataManagement.urlState.test.tsx`、`web/src/pages/Versions.urlState.test.tsx`。

## §4 验证

- `npx tsc --noEmit` → EXIT 0；`npx eslint src` → EXIT 0（`--max-warnings 0` 口径）。
- Vitest 定向（新 4 文件 + `Versions.test.tsx`、`DataManagement.pageClamp.test.tsx`、`App.test.tsx`）：**7 files / 44 passed**。
- 真浏览器（bcdp，ego 通道；隔离实例：`AUGMENTOR_CONFIG_PATH` 指向临时配置（仅 cors 放行 `http://127.0.0.1:3000`）、`AUGMENTOR_DATA_ROOTS` 临时目录（含 demo_data.json/second.json）、API 8011、Vite 3000 `VITE_API_BASE`；不碰共享 8000 进程）：
  1. `/does-not-exist` → 404 页（导航完整，显示「你访问的是：/does-not-exist」）→ 点「返回首页」回到 `/`；
  2. `/index.html` → 同样 404，路径回显 `/index.html`；
  3. `/versions?version=v_20261217_163818_324515` 深链直接开详情弹窗 → **刷新后仍在** → 点「关闭」后地址栏回到 `/versions`；
  4. 表格行「详情」→ 地址栏出现 `?version=v_20261222_033201_801044` → 浏览器后退 → 弹窗关闭、URL 回 `/versions`；
  5. `/?dataset=second.json&page=2`（文件只有 5 条）→ 修复前实测卡在空的第 2 页（API 日志只有 `page=2` 一次请求、URL 残留 `page=2`）；修复后 URL 归位 `?dataset=second.json`、5 行显示、分页回到 1；
  6. 数据管理切数据集 → 地址栏 `?dataset=demo_data.json`；后退 → 选中项回到 `second.json`。
- 收尾：临时 API/Vite 停止、临时目录删除、浏览器回 `about:blank`、令牌释放。

## §5 结果与遗留风险

结果：t114 审计的中危（无 404 兜底）与中低 ①③ 已修复并有浏览器/单测证据；② 经评估不改并记录理由。

遗留风险：

1. 复制带 state 的深链（`?version=`）后在新标签页打开：没有 `detailFromList` 标记，关闭时走 `replace` 抹参而不是 `back()`，行为正确但少一条历史语义。
2. 版本详情弹窗在 jsdom 里的关闭动画不结束（antd motion），测试用 leave class 断言关闭；真实关闭由浏览器手测覆盖。
3. `?version=` 指向已删除版本时会清参并 toast 错误，但不会自动回列表页。
4. 错误边界仍只包页面内容、不包布局（t114 低危，未在本次范围）。
5. 深链 page 越界 clamp 依赖首个响应；若后端对越界页返回 500 而不是空列表，仍会停在错误态（有错误 Alert 与重试）。
6. 本次只改 web，未重跑 Python 全量；相关的跨语言守卫（docs 行号/TS 契约）按 t1 的定向清单重跑。
