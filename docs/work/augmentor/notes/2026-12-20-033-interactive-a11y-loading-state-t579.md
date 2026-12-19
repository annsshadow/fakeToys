# t579 交互级 a11y 剩余维度：异步按钮忙碌态语义

- 日期：2026-12-20
- 范围：`augmentor/web`（只读审计 + 最小修复），不碰产品后端、不碰 `.local.keys`、不 git add/commit/push。

## 1. 只读审计清单（先只读，不盲改）

对 `augmentor/web/src` 全量扫描 + RTL 探针实测，四个维度逐项判定：

| 维度 | 证据（file:line / 探针） | 判定 | 严重度 |
| --- | --- | --- | --- |
| 图标按钮可读名 | 精确括号配平脚本扫描全部自闭合 `<Button>`：仅 DataManagement 2 个且均带 `aria-label`；带 children 的 Button 全有可见文字；Tag closable 仅 Augmentation.tsx:328，antd 原生 close 图标 `role=button`+`aria-label="Close"` | 非缺陷（t547 已覆盖） | — |
| 装饰性图标 aria-hidden | 全项目零手工 `aria-hidden`；antd 图标内部自带 `aria-hidden` 或 `role=img`+label | 非缺陷（库层已处理） | — |
| Tabs 契约（aria-selected/tabindex/aria-controls/aria-labelledby） | antd6 原生探针：tab 元素 `aria-selected=true/false`、`tabindex=0/-1`、`aria-controls`、`aria-labelledby` 齐全；tabpanel `aria-labelledby`+`tabindex=0`。Quality.tsx:585、Security.tsx:180 两处 Tabs 均原生 | 非缺陷（库层完整） | — |
| Modal 打开/关闭焦点陷阱与焦点返回 | antd6 rc-dialog 原生：打开后焦点移入弹窗；关闭后回到触发元素（探针 FOCUS_AFTER_OPEN 命中弹窗内按钮）。项目无 `focusTriggerAfterClose={false}` / `destroyOnClose` 反配置（grep 40 处确认） | 非缺陷（库层完整） | — |
| 键盘可达（Enter/Space/Esc） | antd Button/Select/Modal/Popconfirm 原生支持；项目零自定义可点击 `div/span onClick`、`role=button`、`onKeyDown`（grep 零匹配） | 非缺陷 | — |
| **loading/禁用态状态语义** | antd6 loading 按钮 DOM 探针：`{"disabled":false,"ariaBusy":null,"ariaDisabled":null,"cls":"... ant-btn-loading"}`；键盘 Enter 虽被内部拦截（`onClickCalls=0`），但辅助技术读到的是「按钮可操作」 | **确定性缺陷** | 中（WCAG 4.1.2 Name, Role, Value） |

结论：前五个维度均由 antd 库层或既有 t547/t553/t569 守卫覆盖，无项目层确定性缺陷；**唯一可修项**是 loading 按钮缺忙碌态语义。

## 2. 确定性缺陷与修复

- 缺陷：Export 页两个异步长操作按钮（预览转换结果 `Export.tsx:164`、批量导出 `Export.tsx:238`）在请求在飞时，DOM 无 `aria-busy` / `aria-disabled`，`disabled=false`。屏幕阅读器用户无法感知按钮正忙，与其「重复点击无效」的实际行为不符。
- 修复（最小、仅两处）：
  - 预览按钮 `aria-busy={busy === 'preview'}`、`aria-disabled={busy !== null}`
  - 批量导出按钮 `aria-busy={busy === 'batch'}`、`aria-disabled={busy !== null}`
- 不撞既有 aria-label 计数守卫：新增的是 `aria-busy`/`aria-disabled`，非 `aria-label`；R578/R580/R582/T547 守卫全绿。
- `aria-disabled={busy !== null}` 而非仅自身忙：任一操作在飞时两只按钮都不可操作（互斥逻辑 `disabled={busy === 对方}` 已存在），语义与之一致。

## 3. RED → GREEN 原文

测试文件：`augmentor/web/src/pages/T579.loadingA11y.test.tsx`（2 用例，RTL + 真实 Export 页 + deferred 控制请求在飞）。

RED（旧代码，两用例均精确红在同一断言）：

```
× 预览按钮在请求在飞时暴露 aria-busy/aria-disabled，完成后复原
  → expect(element).toHaveAttribute("aria-busy", "true")
    Expected the element to have attribute: aria-busy="true"
× 批量导出按钮在请求在飞时暴露 aria-busy/aria-disabled，完成后复原
  → expect(element).toHaveAttribute("aria-busy", "true")
    Expected the element to have attribute: aria-busy="true"
 Test Files  1 failed (1)      Tests  2 failed (2)
```

GREEN（修复后）：

```
✓ 预览按钮在请求在飞时暴露 aria-busy/aria-disabled，完成后复原  907ms
✓ 批量导出按钮在请求在飞时暴露 aria-busy/aria-disabled，完成后复原  811ms
 Test Files  1 passed (1)      Tests  2 passed (2)
```

## 4. 注入反证

把预览按钮 `aria-busy={busy === 'preview'}` 篡改为 `aria-busy={busy === 'batch'}`（错误端点）：

```
× 预览按钮…  → expect "aria-busy" "true" 失败（拿到 "false"）
✓ 批量导出按钮… 仍绿
 Test Files  1 failed (1)      Tests  1 failed (1) | 1 passed
```

精确变红、批量用例不受影响，证明测试锁定的是**具体按钮的语义真值**而非泛泛属性存在性。

字节级还原：
- 修复后基线 SHA256 = `0658493EE82445374C3450ECE6EEA692FDAB3CF0BFA0B61EF782D6C1B9138152`
- 还原后 SHA256 = `0658493EE82445374C3450ECE6EEA692FDAB3CF0BFA0B61EF782D6C1B9138152`（MATCH=True）

## 5. 门禁（全绿）

在 `augmentor/web` 下：

| 命令 | 结果 |
| --- | --- |
| `pnpm typecheck` | EXIT=0 |
| `pnpm format:check` | EXIT=0（All matched files use Prettier code style） |
| `pnpm lint` | EXIT=0（eslint . --max-warnings 0） |
| `pnpm test` | EXIT=0，52 files / 568 tests 全通过 |
| `pnpm build:check` | EXIT=0（体检通过，11 页 chunk 齐全） |

## 6. 改动文件

- `augmentor/web/src/pages/Export.tsx`（2 处加 aria-busy/aria-disabled）
- `augmentor/web/src/pages/T579.loadingA11y.test.tsx`（新增，2 用例）

临时探针 `T579.probe.test.tsx` 已删除；仓库无其他残留。未 git add/commit/push。
