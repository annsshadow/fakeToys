# augmentor t583：DataManagement 写动作按动作键记账，消除单只 loading 串扰与翻译重复提交

## 1. 问题与依据

t580 巡检 C1（P1）：数据管理页 8 个写动作（演示数据、格式转换、合并、分割、采样、聚合、RAG 转换、翻译）共用组件内单只 `loading` state。两个并发在飞时，先回的那一笔（无论是快成功还是快失败）在 `finally` 里执行 `setLoading(false)`，会把仍在飞的另一笔的按钮 loading 一并清掉；用户再点仍在飞的「翻译并落盘」（按 token 计费）就会发出第二笔计费请求。

补充观察：同一拍内连续点击两只不同的写按钮（React 批处理尚未重渲染，`loading` 闭包仍为 `false`）时，两笔都能发出；随后先回的采样快失败把共享 `loading` 清掉，翻译按钮在翻译仍在飞时已解除 loading。此外旧实现下任一只写卡忙时，演示数据以外的写按钮自身未加 `loading` 守卫的仅靠共享 loading 置灰，行为随共享态耦合，无法独立表达「哪一笔在飞」。

## 2. 改动内容（范围仅 augmentor/）

- `augmentor/web/src/pages/DataManagement.tsx`：
  - 移除写动作共用的 `loading` / `setLoading`（列表读取继续使用已有的 `listLoading`，文件列表继续使用 `filesLoading`，导出继续使用已有的 `exportingRef` / `exportingActions`）。
  - 新增 `busyRef = useRef<Set<string>>(new Set())` 与 `busyActions` state + `syncBusy()`（复用同页导出 `exportingRef` 的 ref + 派生快照模式）：`busyRef` 在 handler 内同步读写（同拍连点立即生效，不等重渲染），state 只负责驱动渲染。
  - 8 个写 handler 各自绑定自己的动作键 `'demo' | 'convert' | 'merge' | 'split' | 'sample' | 'aggregate' | 'rag' | 'translate'`：入口按 `busyRef.current.has(key)` 做防重入守卫，通过校验后 `add(key)`，在 `finally` 中只 `delete(key)`；按钮 `loading` 改为 `busyActions.has(key)`。
  - 「加载演示数据」（`getDemoData` + `uploadData` 两次写、固定写 `demo_data.json`）入口保留全局守卫 `if (busyRef.current.size > 0) return`，避免与其它落盘动作并发时互相覆盖，自身忙态仍只由 `'demo'` 键驱动。
  - 翻译入口的 `busyRef.current.has('translate')` 守卫放在参数/计费确认校验之前，确保翻译在飞时再点直接返回、不弹重复校验提示也不发请求。
- `augmentor/web/src/pages/DataManagement.busy.test.tsx`（新增）：
  - 用例「翻译在飞时采样快失败，翻译按钮仍保持 loading 且再点不重发」：mock `translateDataset` 为可控挂起 Promise，`sampleDataset` 立即 reject（400「采样参数无效」）；在同一拍 `act` 内依次触发翻译与采样按钮 click，等待采样错误提示出现后断言：① 翻译按钮 class 仍含 `ant-btn-loading`；② 再点翻译按钮 `translateDataset` 调用仍为 1 次；③ 采样按钮已无 `ant-btn-loading`；④ resolve 翻译后翻译按钮 loading 正常解除且调用仍 1 次（不留永久 loading）。

## 3. 参考依据

- t580 巡检 C1 报告（任务书最小改法建议：`busyRef: Set<string>` + 派生 busy）。
- 同文件既有并发保护先例：`DataManagement.tsx` 的导出忙态（`exportingRef` + `exportingActions`）与 `DataManagement.exportBusy.test.tsx`（先回的一只只清自己那格，不许清掉另一只在飞的 loading）。
- 既有 React 19 / antd v5 `Button` loading 行为：loading 按钮带 `ant-btn-loading` 类并在样式层拦截指针，但程序化 `.click()` 与极短窗口内的连点仍需 handler 内的 ref 守卫兜底。
- `docs/shared/solutions/` 与 AGENTS.md「先调研再改、定向验证、不吞异常」：本改动不改变任何后端契约与错误文案，`apiErrorDetail` 错误透传路径保持原样。

## 4. 验证方式与实际结果

- RED（反证，临时把 `DataManagement.tsx` 覆盖为 HEAD 版本跑新测试，跑完恢复修改版）：
  - `cd augmentor/web && npx vitest run src/pages/DataManagement.busy.test.tsx`
  - 结果：1 failed（retry x1），`AssertionError: expected 'ant-btn css-dev-only-do-not-override-…' to contain 'ant-btn-loading'`（采样快失败后翻译按钮的 loading 已被清掉，精确复现目标缺陷）。
- GREEN（修改版）：同一命令 1 passed（首跑 1751ms，重跑 1329ms）。
- 全量 `DataManagement` 相关套件回归：`npx vitest run src/pages/DataManagement` → 17 个测试文件全部通过，共 74 tests passed（含 sample、translate、formats、demo、delete、exportBusy、staleList、pageClamp、pageReset、uploadPrecheck、a11y 等），Duration 70.13s，EXIT=0。
- 类型检查：`cd augmentor/web && npx tsc --noEmit`（即 package.json 的 `typecheck` 脚本）→ 无输出，EXIT=0。（仓库无 `tsconfig.app.json`，首次带 `-p tsconfig.app.json` 报 TS5058 路径不存在，改用项目默认 `tsconfig.json` 重跑通过。）
- ESLint：`npx eslint src/pages/DataManagement.tsx src/pages/DataManagement.busy.test.tsx --max-warnings 0` → 无输出，EXIT=0。

## 5. 遗留风险与边界

- 未做真实浏览器人工连点截图验收（本任务书验收口径为定向 vitest + tsc + eslint + 反证 RED）；真实浏览器流程验收由后续独立验收任务执行。
- 动作键按「动作类型」而非「目标文件名」记账：同一动作键在飞时重复点同一按钮会被拦截，不同动作之间允许并发（例如翻译在飞时可同时跑格式转换）。若后端内部对同一源文件有不可并发约束，当前由后端错误返回提示，前端不新增跨动作全局锁。
- 「加载演示数据」保留全局 `busyRef.current.size > 0` 拦截（因为它会向固定文件名 `demo_data.json` 上传写盘）；其它 7 个写动作只锁自己的动作键，不再互相置灰。
