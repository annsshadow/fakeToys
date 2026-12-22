# mocked e2e「会议 写操作闭环」不可做：desktop 已无会议页面（t527）

- 日期：2026-12-19
- 结论：**没有可 mock 的会议页面/写操作**，因此没有新建 `meeting.write.spec.ts`。需要 captain 决定是把该项关掉，还是换成别的模块。

## 1. 取证（file:line）

| 证据 | 内容 |
|---|---|
| `oa4rust/frontend/apps/desktop/src/main.ts:35` | 「非 OA 功能（论坛/IM/**会议**/设计器/部署运维/PDF/三方成员等）及旧 URL 别名已彻底裁撤。」 |
| `views/` 目录 | 没有 Meeting 视图或组件；与会议相关的只有 `views/meetingStatus.ts`（状态到文案/样式的纯函数） |
| `views/meetingStatus.ts` 的引用 | 除自身定义与 `meetingStatus.contract.test.ts` 外**零引用**（已 grep 全部非测试 ts/vue） |
| `oa4rust/e2e/meeting-business.spec.ts` | 用例内 `test.skip(true, '当前桌面端无会议管理页（main.ts 已裁撤 /app/meeting；会议能力仅存于日历）')` |
| `views/CalendarApp.vue` | 完全不含 meeting 字样（grep 0 命中）——连「会议能力仅存于日历」的说法也已过时，日历是日程不是会议 |

## 2. 判定

- 不是「找不到选择器」，而是**产品面不存在**：没有会议页面、没有会议写端点调用方、没有入口。
- 强行写 `meeting.write.spec.ts` 只能 mock 一个不存在的 UI，属于造假 e2e，不能证明任何东西。

## 3. 建议（待 captain 拍板）

1. 关闭该项：mocked e2e 的模块清单里去掉「会议」（它不在 desktop 的产品面里）。
2. 或替换为**真实存在**的模块：例如内容中心的「栏目/文档」写操作、个人中心设置写操作、或日历日程的创建/删除（CalendarApp 的写端点）。

## 4. 门禁

- 未改任何代码：`pnpm typecheck` / 全量 `pnpm exec vitest run` 见任务回报。
- `node scripts/check-docs-integrity.mjs` → EXIT=0。

未碰 `.local.keys`，未 git add/commit/push。
