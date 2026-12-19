# mocked e2e 扩展：公告发布（t514）

- 日期：2026-12-19
- 接续 t512（note 058）。**mocked 契约用例**：后端由 `page.route` 拦截，不证明真实后端集成；真实集成由 Rust 测试与 live e2e（CI）负责。未改 live e2e。
- 新增：`oa4rust/e2e-mocked/announcement.write.spec.ts`

## 1. 选型：为什么先做公告管理

在 desktop 剩余写操作页面里按「有真实后端调用 + 简单表单 + admin 权限面」排序，公告管理（`AnnouncementAdmin.vue`，路由 `/admin/announcements`）是最容易闭环的一个。申诉/考勤/会议页表单更大、依赖更多。

## 2. 端点与选择器（file:line）

| 端点 | 位置 |
|---|---|
| `GET /ai/assemble/control/ann/list` | `AnnouncementAdmin.vue:133` |
| `POST /ai/assemble/control/ann/create` body `{title, content}` | `:152` |
| `POST /ai/assemble/control/ann/update` body `{id, title, content}` | `:210` |
| `POST /ai/assemble/control/ann/delete/{id}` | `:174` |

选择器：`#ann-title`（`:21`）、`#ann-content`（`:31`）、提交按钮「发布公告」（`:34-36`）、表单错误 `#ann-form-error`（`:33`）。

启动依赖：`page.goto` 整页重载 ⇒ mock `GET /authentication/who` 必须同时带上 **`roleList: ['admin']`**（admin 路由守卫读它；只给 `roles` 会被重定向回工作台）。

## 3. 用例

- `create-ok`：填标题/正文 → 发布 → 断言 `POST .../ann/create` 载荷 `{title:'E2E 公告', content:'E2E 正文'}` 且只发一次、按钮恢复。
- `create-fail`：400 `{type:'error', message:'标题已存在'}` → `#ann-form-error` 可见、按钮恢复。

实跑：

```
ok 1 ... 公告发布（create-ok）：载荷正确、反馈与按钮状态一致、不重复提交 (793ms)
ok 2 ... 公告发布（create-fail）：载荷正确、反馈与按钮状态一致、不重复提交 (675ms)
2 passed (3.2s)
```

## 4. 注入反证

把 `AnnouncementAdmin.vue` 的 create 端点改成 `.../ann/create-injected`：

```
before 3A4F344007525C803DB94CE2FBC14CF02D502F43D05374D86BE2BA0E51A8F6DF
  Error: expect(received).toHaveLength(expected)  Expected length: 1
  2 failed        INJECTED=1
after  3A4F344007525C803DB94CE2FBC14CF02D502F43D05374D86BE2BA0E51A8F6DF
sha256_equal=True；还原后整套 11 passed   RESTORED=0
```

## 5. 门禁退出码

| 命令 | 退出码 |
|---|---|
| `pnpm exec playwright test --config=playwright.mocked.config.ts` | 0（11 passed） |
| `pnpm typecheck` | 0 |
| `pnpm exec vitest run`（全量） | 0（2659 passed） |
| `node scripts/check-docs-integrity.mjs` | 0 |

## 6. 未做 / 说明

- 公告的编辑/删除、申诉审核、考勤申诉、会议创建未覆盖（表单更大、依赖更多）。
- 未发现真实产品缺陷（`roleList` 是测试 mock 的搭建问题）。
