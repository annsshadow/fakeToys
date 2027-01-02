# 来一炮 · 文档总览

仿微信小游戏玩法内核自研的**塔防 + 元素反应** H5 游戏。美术 100% Canvas 程序化绘制，不使用任何原作名称、素材、UI 或文案。

本页是 `docs/` 站的来一炮文档入口；源码与运行说明见仓库根目录的 `laiyipao/README.md`。

---

## 现量复核（2027-01-03）

> 现量以基线 `cfa7cd65a`（main，2027-01-03）的代码与生成夹具为准。更早的 `docs/work/cross/ops/2026-11-14-001-current-state.md`（2026-11-15 复核）仅作历史参考，其中测试与迁移数字已过期。

| 项 | 现量 | 依据 |
|---|---|---|
| 发布站点 | 文档站为 Hugo + OINK（配置 `docs/site/hugo.yaml`），在线路径小写化；本页导航表的路径与之一致 | `docs/site/hugo.yaml`、本页导航表 |
| 文档构成 | 本目录 16 个 Markdown 文件：1 篇总览（本页）+ 15 篇专题（01–15，含原系统册 8 篇拍平至同级） | `docs/projects/laiyipao/` |
| 后端 | Go 1.26.12 / Fiber v3 v3.8.0 / pgx v5.14.1 / goose v3.30.2；`routes.go` 的 `Register` 注册 **136** 条（Get 77 / Post 42 / Put 13 / Delete 4；含根路径 `/healthz`、`/readyz`、条件注册的 `/metrics` 3 条，`/api/v1` 下 133 条；管理端 62 条含登录）；迁移 **44** 个（00001–00044）、`CREATE TABLE` **62** 处（62 个不同表名） | `laiyipao/server/go.mod`、`internal/httpapi/routes.go`、`server/migrations/` |
| 内容规模 | 关卡 100 / 波次 800；敌人 21；基础技能 24 + 合成技能 18；装备 18；反应 7；地形 5 类（25 关有地形，其中 15 关为两种同类并存） | `server/testdata/smoke_levels.json`、`reaction_specs.json`（`cmd/vectors` 产出） |
| 验证状态 | 最新可引用整轮证据为 2027-01-01 `t20`（配合 `47c5e6e4f`）：Go 22 包 `go test`/`go vet` 与 admin/miniapp 全量 test/type-check/lint 全绿；本轮文档刷新**未重跑**测试，精确用例数以带日期的实跑输出为准 | `docs/work/cross/ops/2027-01-01-testserver-deploy-laiyipao.md`、`2027-01-01-testserver-deploy-final.md` |
| 已知边界 | 编号是历史引用锚，不重排；已在代码落地的条目在原位追加现状说明，仍开放的条目见 `05-已知限制.md` | `05-已知限制.md` |

---

## 文档导航

以下在线 URL 均按 Hugo 小写路径（<SITE_BASE_URL> 为站点基址占位符，部署时替换）。

| 分册 | 内容 | 在线路径 |
|---|---|---|
| [游戏设计](/laiyipao/01-游戏设计/) | 玩法内核、元素反应、关卡与经济数值的设计意图 | `/laiyipao/01-游戏设计/` |
| [实现内容与验证](/laiyipao/02-实现内容与验证/) | 当前实现规模、平衡实测数据、验证状态与测试方法论 | `/laiyipao/02-实现内容与验证/` |
| [工程约束](/laiyipao/03-工程约束/) | 代码组织、分层约定、质量门禁等硬性规则 | `/laiyipao/03-工程约束/` |
| [决策记录](/laiyipao/04-决策记录/) | 关键技术选型的背景与取舍 | `/laiyipao/04-决策记录/` |
| [已知限制](/laiyipao/05-已知限制/) | 明确未做或有意不做的部分 | `/laiyipao/05-已知限制/` |
| [运维手册](/laiyipao/06-运维手册/) | 部署、监控、故障处置流程 | `/laiyipao/06-运维手册/` |
| [系统架构](/laiyipao/07-系统架构/) | 分层架构与模块边界 | `/laiyipao/07-系统架构/` |
| [服务端](/laiyipao/08-服务端/) | Go Fiber 服务端实现 | `/laiyipao/08-服务端/` |
| [H5 端](/laiyipao/09-h5端/) | H5 客户端实现 | `/laiyipao/09-h5端/` |
| [运营后台](/laiyipao/10-运营后台/) | Vue 3 运营后台 | `/laiyipao/10-运营后台/` |
| [API 参考](/laiyipao/11-api参考/) | 136 条路由逐项契约（编号表为历史锚，完整以 routes.go 为准） | `/laiyipao/11-api参考/` |
| [数据模型](/laiyipao/12-数据模型/) | 迁移、建表与数据结构 | `/laiyipao/12-数据模型/` |
| [部署指南](/laiyipao/13-部署指南/) | 部署与环境 | `/laiyipao/13-部署指南/` |
| [契约](/laiyipao/14-契约/) | 前后端契约 | `/laiyipao/14-契约/` |
| [升级进度](/laiyipao/15-升级进度/) | 升级循环记录、当前位置与续接步骤 | `/laiyipao/15-升级进度/` |

原系统册已拍平至本目录同级，可通过上方导航表逐篇访问。

## 代码结构

```
laiyipao/
├─ server/     Go Fiber + PostgreSQL 后端
├─ miniapp/    uni-app（仅 H5 端）
├─ admin/      Vue 3 运营后台 + 玩家玩法文档站
└─ scripts/    端到端验收脚本
```

!!! note "文档与源码的关系"
    原八本系统册已拍平到本目录同级并按主题重编。
    工程约束 / 已实现内容 / 已知边界三章的条目编号与拆分前一致；
    文中出现的仓库内路径（如 `laiyipao/server/...`）指**源码仓库**中的位置，本站不包含源码。
