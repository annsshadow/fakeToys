# t589 — augmentor/web 未处理 rejection / ErrorBoundary 覆盖审计

- 日期：2026-12-20
- 任务：t589（augmentor/web 错误可见性审计，非 a11y）
- 范围：`augmentor/web/src`，只读审计 + 一处确定性缺陷最小修复

## 1. 审计结论

### 1.1 未处理 rejection 枚举（只读）

- 临时审计脚本扫描 `augmentor/web/src` 下全部非测试 `.ts/.tsx` 的 async 函数体：164 个 async 定义。
- **无 catch 的 async 定义**全部是 `services/api.ts` 的 service 层函数（刻意向上抛，由调用页 catch —— 分层正确），外加 `Versions.tsx:116` 的 `runRowAction`（其 4 个 task 回调在 `:219/:230/:261/:277` 内部均已 catch）与测试 setup（不算产品代码）。
- **空 catch 块**仅 2 处：
  - `Augmentation.tsx:156`（终态刷新文件列表失败，有注释说明是有意降级 —— 非缺陷）；
  - 测试 setup（非产品代码）。
- 全库 170 处 `catch` / `message.error` / `onError` 逐个核对：所有用户触发的 async 动作（query/mutation/onClick/useEffect）都有本地 catch + 可见提示。

### 1.2 ErrorBoundary / unhandledrejection 覆盖（只读）

- 全库 grep `ErrorBoundary|componentDidCatch|getDerivedStateFromError|unhandledrejection` = **零匹配**。
- `main.tsx:10` 直接 `createRoot(...).render(<StrictMode><ConfigProvider><App/></ConfigProvider></StrictMode>)`，无 ErrorBoundary；`App.tsx:146-160` 仅 `Suspense`，无错误边界。
- **判定**：全局兜底缺失客观存在，但因为没有"用户触发后静默失败"的实际后果（所有 async 点已本地 catch），按"宁缺毋滥"**不硬修** —— 补全局边界会引入新的行为面而无确定性收益。

### 1.3 唯一确定性缺陷：进度轮询失败静默

- `Augmentation.tsx` 的 `checkProgress`（`:126-172`）catch 原为：
  ```
  } catch {
    if (!runningRef.current) setPolling(false)
  }
  ```
- 运行中（`runningRef.current === true`）`getProgress` 失败时**完全静默**：无 message、无日志、polling 不收、进度面板停在旧读数，用户误以为任务仍在正常跑。
- 对照**同功能**的 `AugmentForm.tsx:70-75`：同一段进度轮询早有 `pollErrorShownRef` + `message.error(apiErrorDetail(err, '获取增强进度失败'))` 的成熟模式 —— 唯独 `Augmentation` 页漏了。这是可证伪的确定性缺口，非猜测。

## 2. 最小修复

只改 `augmentor/web/src/pages/Augmentation.tsx`，把 `AugmentForm.tsx` 的成熟模式移植过来：

1. 新增 `const pollErrorShownRef = useRef(false)`（`:126` 附近）。
2. `checkProgress` 成功一拍后 `pollErrorShownRef.current = false`（重置去重窗口）。
3. `catch (err)` 内：未提示过则 `message.error(apiErrorDetail(err, '获取增强进度失败'))` 并置位；保留原有 A408 的"运行中继续等 / 不在运行收表"逻辑不变。

不动 service 层、不动其他页面、不动 ErrorBoundary。

## 3. RED → GREEN

新增 `augmentor/web/src/pages/T589.progressError.test.tsx`（3 条 RTL 测试）：

- ① 失败时后端 detail 文案可见；
- ② 运行中连续失败只提示一次（去重）；
- ③ 成功一拍后再次失败会重新提示（去重窗口可恢复）。

**RED（旧代码）**：3 failed —— `AssertionError: expected "Mock" to be called with arguments: [ StringContaining "进度服务暂时不可用" ]`，以及 `expected "Mock" to be called 2 times, but got 0 times`。

**GREEN（修复后）**：3 passed。

## 4. 注入反证

- 修复版 `Augmentation.tsx` SHA256 = `213C9414BEF786508FD169DD89325640E4F7DCDA9E1C6B35D5A4C61ADA2D3C4A`。
- 注入：把 `message.error(apiErrorDetail(err, '获取增强进度失败'))` 换成 `message.error('获取增强进度失败')`（去掉后端 detail 漏斗）。
- 结果：①②精确变红（断言后端 detail 文案"进度服务暂时不可用"失败），③仍绿（只数调用次数、不检查文案）—— 证明可见性断言确实挂在真实实现上。
- 字节级还原后 SHA256 = `213C9414BEF786508FD169DD89325640E4F7DCDA9E1C6B35D5A4C61ADA2D3C4A`，与注入前一致；备份文件已删除。

## 5. 门禁

| 门禁 | 命令 | 结果 |
|---|---|---|
| typecheck | `pnpm run typecheck` | EXIT=0 |
| format:check | `pnpm exec prettier --check`（改动两文件） | EXIT=0 |
| lint | `pnpm exec eslint`（改动两文件） | EXIT=0 |
| test | `pnpm run test`（全量） | 53 文件 / 571 测试全绿，EXIT=0 |
| build:check | `pnpm run build:check` | 体检通过，EXIT=0 |

> lint/format 只查改动文件（仓库有既有的 antd `rowKey` 弃用告警，不越界修）。

## 6. 边界

- 不 git add / commit / push。
- 不碰 `.local.keys`；无真实密钥/域名。
- 无新依赖；未改后端。
