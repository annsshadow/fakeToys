# AttendanceApp.status-values：逐条判断（t738）

- 日期：2026-12-20
- 文件：`oa4rust/frontend/apps/desktop/src/views/AttendanceApp.status-values.contract.test.ts`

## 1. 逐条判断

| 断言 | 对象 | 判断 | 处置 |
|---|---|---|---|
| 三函数可被真实执行 | 执行真实 `statusTxt/statusClass/deriveAttendanceStats` | 本来就是行为 | 保留 |
| statusTxt 英文值域 → 中文文案 | 真实函数调用 | 行为 | 保留 |
| statusClass 英文值域 → 类名 | 真实函数调用 | 行为 | 保留 |
| `source.includes('.badge.normal/.late/.pending')` ×3 | AttendanceApp.vue 源码里的 CSS 类定义 | **源码断言**：CSS 类定义没有可观测运行时行为；真挂载 AttendanceApp 需整套 sdk/vue-query/session harness（本族外） | **保留**，改为格式无关正则 `\.badge\.<cls>\b`（容忍空白/选择器组合写法） |
| 数字串 1/2 兼容 | 真实函数调用 | 行为 | 保留 |
| 后端四键形状统计 | 真实 `deriveAttendanceStats` | 行为 | 保留 |
| 请假只认数字 3 | 真实函数 | 行为 | 保留 |
| leaves 优先 | 真实函数 | 行为 | 保留 |
| 未知值回退 | 真实函数 | 行为 | 保留 |

原文件无 mutate 元测试。

## 2. 注入证明（改坏行为 → 精确红 → SHA256 还原）

把 `statusTxt` 的 normal 分支返回值改成 `'正常X'`（随后还原，哈希一致）：

```
× statusTxt 对后端英文值域返正确文案且非破折号
× 数字串1/2兼容保留
Tests  2 failed | 6 passed (8)
AssertionError: expected '正常X' to be '正常' // Object.is equality
```

## 3. 格式无关证明

- 三条样式守卫已改为正则（引号/空白无关）。
- 其余断言执行真实函数，与源码格式无关。
（如实说明：本次未单独构造「旧 needle 红」的变体；旧写法是 `includes` 精确串，改成 `.badge.` 之外的选择器写法即会红，新正则不会。）

## 4. 门禁

| 命令 | 结果 |
|---|---|
| 定向 vitest | 0（8 passed） |
| `pnpm typecheck` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |
