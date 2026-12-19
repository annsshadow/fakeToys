# Office 预览族 html/content 键集不一致：有意契约（已用带库测试钉住）

- 日期：2026-12-20（工作树取证时间 2026-12-19）
- 任务：t592（DTO 线已按 t587 note §5 选项 3 收尾，本单只查这一处）
- 结论：**有意契约，不是缺陷**。未改产品代码，新增带库契约测试钉住两种响应形状。

## 1. 事实

`file_assemble_control/src/lib.rs` 的 `attachment2_id_office_preview_type_type`（:2057）按文件类型分流：

| 分支 | 响应键 | contentType |
|---|---|---|
| docx / xlsx / pptx 渲染成功 | `{id, name, html}` | `text/html` |
| 降级（非 Office、解析失败、含复杂内容） | `{id, name, content}`（base64 原字节） | 真实 mime |

即两路的键集不同：`html` vs `content`。

## 2. 判定：有意契约

设计出处：`docs/work/oa4rust/plans/2026-11-08-018-feat-oa4rust-remaining-gap-closure-plan.md`
U5（Office 文档 HTML 预览，约 :311-355）：

> 3. 根据 extension/mime_type 判断文件格式：
>    - `.docx`：… 转换为 HTML
>    - 其他格式：降级返回 `{content: base64, contentType: mime}`（当前行为）
> 4. 返回 `{html: "…", contentType: "text/html"}` 或降级响应

也就是说：`html` 是**可渲染**预览，`content` 是**原始字节**的 base64。两者语义不同，
不是同一字段的两种拼写；`id`/`name` 两路都有（当前实现的附加）。

## 3. 前端消费方（实查）

`grep 'office/preview|office_preview|officePreview|attachment2'` 在
`frontend/apps/desktop/src`、`frontend/packages/{apis,sdk}`、`mobile/src`（排除 node_modules/dist）：

- 只命中 `attachment2/list/{id}` 与 `attachment2/{id}` 的 list/delete；
- **没有任何前端（含 mobile）调用 office preview**。

所以目前既没有「前端只读 html ⇒ 降级时预览空白」的实证，也没有需要兼容的消费方。
MCP 侧也只登记了路由（`mcp_server/src/generated_routes.rs`），没有形状声明。

## 4. 处置：补测试钉住（按任务第 3 条「有意契约」分支）

新增 `crates/file_assemble_control/tests/office_preview_keys.rs`（带库，scratch 库，跑完删除）：

1. `fallback_branch_returns_content_not_html`：非 Office 文件（txt/plain）→ 键恰为
   `["content","contentType","id","name"]`，**没有 html**，`contentType == "text/plain"`，
   `content == base64(原字节)`；
2. `rendered_branch_returns_html`：最小 .docx（zip + `word/document.xml`）→ 键恰为
   `["contentType","html","id","name"]`，`contentType == "text/html"`，html 含正文；
3. `stranger_cannot_preview`：非属主 → `AppError::Forbidden`（既有 `require_owner` 门）。

为什么不「统一键」：两路的值语义不同（HTML 渲染 vs base64 原文），统一只能靠加一个空
`html` 或塞 base64 进 `html`，前者改变既有契约形状、后者是错误语义；且没有任何消费方证据
支持这种改动。

## 5. 过程中自己的一个错误（如实记）

第一版三个用例共用一个 scratch 库名，并行跑时 `DROP DATABASE ... FORCE` 与 `CREATE DATABASE`
互相踩（第二个用例在迁移处失败）。改为每个用例一个库名后全过。

## 6. 门禁（exit code）

| 命令 | 结果 |
|---|---|
| `cargo +1.100.1 test -p file_assemble_control`（一次性 PG 55476，已删） | 0（lib 125 passed / 29 ignored；集成 1 + 3 passed） |
| `cargo +1.100.1 check -p file_assemble_control --all-targets` | 0 |
| `cargo +1.100.1 fmt --check` | 0 |
| `cargo +1.100.1 clippy -p file_assemble_control --all-targets -- -D warnings` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |

## 7. 限制

- 没有消费方，所以「契约是否有用」本身没有实证；本单只钉住「现在是什么形状、为什么」。
- 若将来前端接入预览，需要同时处理 `html` 与 `content` 两路（或由后端统一）。
