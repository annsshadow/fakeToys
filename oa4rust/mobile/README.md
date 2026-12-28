# @oa4rust/mobile — OA4Rust 跨平台移动端

基于 **uni-app（Vue 3 + Vite + TypeScript）** 的跨多平台移动端，作为 `oa4rust-web`
monorepo 的一个 workspace 成员（`apps/mobile`），与桌面端 `apps/desktop` 共享
`oa4rust` 后端的 API 契约。

## 平台目标

| 目标 | 命令 | 说明 |
| --- | --- | --- |
| H5 | `pnpm dev:h5` / `pnpm build:h5` | 浏览器，Cookie 鉴权开箱即用 |
| 微信小程序 | `pnpm dev:mp-weixin` / `pnpm build:mp-weixin` | 需配置 mp-weixin appid |
| 原生 App | `pnpm dev:app` / `pnpm build:app` | HBuilderX / 云打包 |

产物输出到 `apps/mobile/unpackage/dist/`。

## 架构决策

- **仅复用契约类型**：从 `@oa4rust/sdk` `import type`（`O2User` / `OrgGroup` /
  `PagedResponse` / `ApiResponse`），编译期擦除，避免把桌面端 SDK 的
  `vue-router` / `@tanstack/vue-query` / 浏览器 `fetch` 运行时拖进移动端，
  也规避 uni-app 自带 Vue 构建（`@dcloudio/uni-h5-vue`）与桌面 `vue` 的双份 Vue 冲突。
- **uni.request 传输层**（`src/services/http.ts`）：与桌面 `ApiClient` 语义对齐
  （401 自动 refresh 重试、403 权限错误、统一 `ApiError` / `ApiResponse`），
  底层换成 `uni.request` / `uni.uploadFile` 以跨平台运行。
- **精选端点**（`src/services/index.ts`）：只暴露适合移动端的高频模块
  （auth / process / message / file / org / general），端点全部对齐 `oa4rust`
  后端**已注册的 axum 路由**（与各 crate 的 `routes.rs` / `u2_router.rs` 一致，
  含桌面 E2E 实跑通过的 `/task/{id}/complete|reject` 审批与
  `message im` 会话收发族），不把 3892 条路由全量打进移动包。

## 鉴权模型（重要）

`oa4rust` 后端采用 **HttpOnly Cookie** 会话：

- **H5 目标**：同源部署或经 dev-server 代理（`/api` → `http://localhost:3000`），
  请求携带 `withCredentials`，Cookie 鉴权直接可用。
- **原生 / 小程序目标**：需 `setApiBase` 指向后端绝对地址（`import.meta.env.VITE_OA_API_BASE`）。
  Cookie 会话在原生容器 / 小程序中不会自动跨域携带。后端**已支持 Bearer 解析**（`shared/middleware/token.rs`），但签发与客户端 `Authorization` 注入未接线；属安全架构新需求，且这两端不是当前交付目标 ⇒ 已定性「不做」，见 `docs/oa4rust/09-maintenance.md` §7。
  当前 H5 目标用 Cookie 即可，无需额外动作。

## 开发

```bash
# 从 monorepo 根
pnpm install                                        # 安装全部 workspace 依赖
pnpm --filter @oa4rust/mobile typecheck             # tsc 检查（SDK 经 tsconfig paths 走源码）
pnpm --filter @oa4rust/mobile dev:h5                # 启动 H5（默认 :5174）
```

> ⚠️ **`vite` 是精确 pin（当前 `6.4.3`），不要升到 8.x**：`@dcloudio/vite-plugin-uni` 的 peer
> 是精确 pin `vite: "5.2.8"`，而工作区安全 override（`vite@<=6.4.2` → `6.4.3`）把 ≤6.4.2 顶到
> 6.4.3，6.4.3 正是「uni 工具链可用」与「过安全线」的交点。升到 vite 8 会换成 Rolldown，
> `@dcloudio/uni-cli-shared` 的 `parseVueComponentImports` 在 `build:mp-weixin` 时抛
> `TypeError: Cannot read properties of undefined (reading 'context')`（2026-10-10 dependabot
> 升到 8.3.4 造成；回钉 6.4.3 后 H5 与 mp-weixin 双构建复绿）。桌面端不受此 pin 约束。

页面：`login`（登录）、`index`（工作台）、`process`（审批：待办/已办/我发起）、
`start`（发起流程）、`attendance`（考勤打卡）、`doc`（内容/文档）、`contacts`（通讯录）、
`calendar`（日历）、`collect`（我的收藏）、`browse`（浏览）、`search`（搜索）、
`recycle`（回收站）、`team`（我的团队）、`review`（内容审核）、`message`（消息中心）、
`draft`（草稿箱）、`mine`（我的），底部 tabBar 5 项（工作台/审批/通讯录/内容/我的）。
