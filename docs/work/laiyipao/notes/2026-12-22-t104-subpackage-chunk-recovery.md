# H5 分包 chunk 加载失败：页内兜底与定向重试（t104）

日期：2026-12-22
任务：t104，attempt `4e31f889-cb47-4c5a-aff4-e7269ccdfa62`
范围：仅 `laiyipao/`（本轮：`laiyipao/miniapp`）

## 取证：失败路径真的存在，且落在哪个接口

1. H5 构建确实把每个页面（含分包）拆成独立 chunk：`dist/build/h5/assets/subPackages-extra-pages-shop-shop.*.js`、
   `...rank...` 等；路由记录形如 `{path:"/subPackages/extra/pages/shop/shop", loader:Wv}`。
2. 页面 loader 由 `defineAsyncComponent` 包装（构建产物里 `sr({loader: fv})`）；chunk 用
   `__vitePreload(() => import("./subPackages-extra-pages-shop-shop.*.js"), __vite__mapDeps([...]), import.meta.url)` 懒加载。
3. 预加载助手失败时派发**可取消**事件：
   `function i(e){const t=new Event("vite:preloadError",{cancelable:!0}); if(t.payload=e, window.dispatchEvent(t), !t.defaultPrevented) throw e}`。
4. 应用侧没有任何监听：全量构建产物里 `vite:preloadError` 只出现 1 次（就是派发处），也没有 `router.onError`。
5. Vue 3.4.21 的 `defineAsyncComponent` 会把 loader 的 rejected promise 缓存在闭包变量 `c` 里，
   失败分支只 `throw e`，**不会把 `c` 置空**。因此同一次会话里再次跳转同一页面不会重新 import。

**修复前用户看到的真实结果**：事件未被取消 → 错误继续抛出；异步组件没有 `errorComponent`，
页面主体区空白（只剩导航栏），没有提示、没有重试、没有出口。
复现用例（`subpackageRecovery.test.ts` 第一条）直接断言：未安装兜底时 `event.defaultPrevented === false`。

诚实说明：本轮没有真实浏览器点击流（miniapp 无 Playwright 依赖，不新装），复现是在
`vite:preloadError` 这一真实接口上用 mock 事件完成（任务允许「mock 或本地拦截 chunk 请求」），
不伪造成功：重试分支要求 fetch 真的返回 ok 才 reload。

## 实现（最小）

新文件 `src/utils/subpackageRecovery.ts`，在 `App.vue` 的 `onLaunch` 安装（非 H5 无 window 时为 no-op）：

- 只监听 `vite:preloadError`；payload 不匹配 chunk 错误特征（`Failed to fetch dynamically imported module` /
  `Unable to preload CSS for` / `Loading chunk ... failed` 等）时**不取消、不弹窗**，保持原错误语义。
- 匹配时 `preventDefault()`，从错误信息提取失败资源 URL（js/css），去重收集。
- 弹窗「页面加载失败」：重试 / 返回首页。
  - 重试：只对失败 URL 做 `fetch(url, {cache:'reload'})`；全部 ok → `location.reload()`
    （hash 路由保留，用户回到原页面，此时 chunk 已可取）。
  - 重试仍失败：终态弹窗（只有「返回首页」）→ `uni.reLaunch('/pages/index/index')`。
  - 返回首页：直接 reLaunch 首页。
- 重复安装返回同一卸载器；测试用卸载器清理监听。

为什么重试不是「原地重新 import」：第 5 条取证，Vue 已缓存 rejected loader，页面对应的
async 组件不会再次调用 import；在应用层没有 API 能清掉它。定向重拉 + 文档重载是能保证语义正确的最小方案。

## 测试（常驻）

新增 `src/utils/subpackageRecovery.test.ts` 9 条：

1. 基线：未安装时事件不被取消（复现失败路径）。
2. 失败 → 提示 → 重试成功（fetch 只拉失败 URL，成功后 reload）。
3. 重试仍失败 → 终态提示，只回首页，不 reload。
4. 点「返回首页」→ 不重拉资源。
5. 非 chunk 错误（`boom`）不误捕获：不取消、不弹窗。
6. 两个资源同时失败 → 只弹一次，重试两个都拉（js + css）。
7. chunk 错误但无 URL（`Loading chunk 42 failed`）→ 确认后直接 reload。
8. 重复安装只有一个监听；卸载后不再拦截。
9. `extractFailedResource` / `isChunkLoadError` 解析边界。

## 命令与实际结果

- `npx vitest run src/utils/subpackageRecovery.test.ts` → 9 passed
- `npx vitest run src/App.test.ts src/main.test.ts` → 5 passed（wiring 未破坏既有行为）
- `npx vitest run` → **314 files passed | 1 skipped；2763 tests passed | 2 skipped**
- `npx vue-tsc --noEmit -p tsconfig.json` → 0
- `npx tsc --noEmit -p tsconfig.vitest.json` → 0
- `npx uni build`（H5）→ DONE Build complete

## 遗留

- 未做真实浏览器网络拦截（无 Playwright 依赖）；事件接口已由构建产物原文取证。
- 部署换 hash 后旧 chunk 永久 404：重试会失败，只能回首页（符合预期）。
- 重试成功依赖浏览器 HTTP 缓存/服务可达；`cache:'reload'` 已强制绕过旧缓存。
