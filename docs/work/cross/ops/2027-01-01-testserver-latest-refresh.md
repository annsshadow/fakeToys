# 测试服最新版刷新（2027-01-01 16:00）

- 类型：测试服部署记录（人工执行，非 CI；真实域名/主机/凭据不入库、不回显）。
- 触发：把 origin/main 最新提交（统一 GLASS 主题 PR #797、统计修复 PR #799）与修复 288 个 issue 的发布分支合并后，刷新三项目测试服。
- 部署源码：`3310e9b8a`（`merge: 合并 origin/main 的统一主题与统计修复`，已推送 `origin/dsh-1df2d021-06da`；第一父提交 `4b41bafb2`，第二父提交 `ff368a3f6`）。

## 1. 合并冲突处置

| 文件 | 处置 |
|---|---|
| `augmentor/augmentor/statistics.py` | 取 origin/main 版本（整列 `require_item_text` 校验并逐行保留原始行号，PR #799 已带回归测试） |
| `augmentor/web/src/pages/DataManagement.tsx` | 保留本分支的同名文件唯一选项 `selectableFiles.map`，采用主题类 `pct-aug-dinlineflex-aicenter-gap4`；重复目录告警的 `style={{ marginBottom: 12 }}` 改为 `className="pct-aug-mb3"` 以通过主题守卫 |
| `augmentor/web/src/pages/System.tsx` | 保留流式口径修复（`送交处理`、`被丢掉 = max(0, processed - total_output)` 及口径说明），样式改用主题类 `pct-aug-mt3` / `pct-aug-mt2-fsxs-op075` 与 `var(--pct-danger)`；质量告警阈值说明保留并改用主题类 |

## 2. 合并后验证

- `augmentor`：`python -m pytest tests/unit/test_statistics.py -q` → 46 passed（子集运行不满足全量覆盖率门槛，属预期）。
- `augmentor/web`：`npx vitest run` → 81 个测试文件、765 个用例全部通过（首次合并后 `pctTheme.contract.test.ts` 报 `DataManagement.tsx` 内联样式，修复后复跑全绿）；`npm run lint` 通过；`VITE_BASE=/augmentor/ VITE_API_BASE=/augmentor-api/api npm run build:check` 通过，入口 `assets/index-1YUE-vRo.js`。
- `oa4rust`：`pnpm --filter @oa4rust/desktop exec vite build` 通过（入口 `assets/index-Dygx_vEF.js`）；`pnpm --filter @oa4rust/mobile build:h5` 通过（入口 `assets/index-KfLb278e.js`）。
- `laiyipao`：`VITE_API_BASE=/laiyipao-api/api/v1 npm run build:only`（admin，入口 `assets/index-ClbAiRc_.js`）与 `npm run build:h5`（H5，入口 `assets/index-Bw_PbVA8.js`）通过；改用同源相对 API 基址，构建产物内已含 `/laiyipao-api/api/v1`。
- 后端：origin/main 相对本分支未改动 `oa4rust/backend`、`laiyipao/server`；本机已有产物 `oa4rust/backend/target/release/oa4rust`（md5 `bb4767fb03f5093a369f2943976638f9`）与 `laiyipao/deploy/bin/lyp-server-amd64`（md5 `641a940608ecb19bd908d6c7fa3bb8fe`）即最新源码构建，远端文件与运行中进程 md5 与本地一致，本轮未重编译、未重启这两个后端。

## 3. 产物与校验（时间戳 20270101-1600）

| 归档（仓库 tmp/，未入库） | 大小 | md5 |
|---|---|---|
| `aug-new-20270101-1600.tgz` | 1,319,686 B | `39223b1745505b6728e8b63e5342345d` |
| `oa-web-20270101-1600.tgz` | 261,102 B | `d74fde2c418ccc37c308773698da3fa0` |
| `oa-h5-20270101-1600.tgz` | 215,740 B | `d558d286e61e8a1da027d5271832c5a5` |
| `lyp-admin-20270101-1600.tgz` | 559,099 B | `02fbe3c10e7dac22579c21f8d287009e` |
| `lyp-h5-20270101-1600.tgz` | 394,324 B | `fde1a935e0ebdbf783e160360479f09a` |

上传至远端 `/tmp/oa-merge-20270101-1600/` 后 `md5sum` 与本地一致。

## 4. 远端切换与备份

- augmentor（`/usr/local/augmentor`）：`backups/aug-backup-20270101-1600.tgz`；`web/dist.old-20270101-1600` 为旧前端回滚点；停止服务 → `rsync -a --delete` 替换 `augmentor/` 与 `api/`、覆盖 `cli.py`、原子切换 `web/dist` → 启动。包内已校验不含 `config.yaml`/`data`/`venv`/`etc`/`checkpoints`/`.env`，未改 requirements、未安装 Python 包。
- oa4rust（`/usr/local/oa4rust`）：旧 `web`、`h5` 保留为 `web.bak-20270101-1600`、`h5.bak-20270101-1600`；新产物解压到 incoming 目录校验 `index.html` 后原子替换。
- laiyipao（`/usr/local/laiyipao`）：旧 `admin`、`h5` 保留为 `admin.old-20270101-1600`、`h5.old-20270101-1600`（另有 `admin.bak-20270101-1600`、`h5.bak-20270101-1600`）；新产物解压到 `/tmp` 校验后原子替换。
- 未修改远端 nginx/systemd 配置、数据库、账号或业务数据。

## 5. 部署后冒烟（全部通过）

- `systemctl is-active augmentor oa4rust laiyipao` → `active active active`。
- 回环：augmentor `http://127.0.0.1:8000/api/health` 200 `{"status":"ok","version":"3.0.0"}`；oa4rust `http://127.0.0.1:3010/health` 200 `ok`；laiyipao `http://127.0.0.1:9020/healthz` 200 `{"ok":true,...}`。
- 经 nginx（回环地址 + Host 头，域名不回显）：`/oa4rust/`、`/oa4rust-h5/`、`/augmentor/`、`/laiyipao-admin/`、`/laiyipao-h5/` 均 200，入口分别为 `assets/index-Dygx_vEF.js`、`assets/index-KfLb278e.js`、`assets/index-1YUE-vRo.js`、`assets/index-ClbAiRc_.js`、`assets/index-Bw_PbVA8.js`，五个入口 JS 请求均 200；`/oa4rust-api/health`、`/augmentor-api/api/health`、`/laiyipao-api/healthz` 均 200。
- 远端部署文件 md5 与本地逐一一致：`augmentor/augmentor/statistics.py` `299636b11084925ad2acd22c9f977323`；augmentor 入口 `f621b40026b77320a3e906f21eb1be04`；oa4rust web `c697ce4ead8a50947b9ec49df6e7394b`；oa4rust H5 `bdfdf1559028d6ba2af84dc3011d7c76`；laiyipao admin `58fcd1ff16632fa48055c90f8055d078`；laiyipao H5 `0d6ec6f0398ee02a1dd1c8cfa4e8ee54`。

## 6. 回滚

- augmentor：`systemctl stop augmentor && cd /usr/local/augmentor && rm -rf augmentor api && tar xzf backups/aug-backup-20270101-1600.tgz && mv web/dist web/dist.bad-20270101-1600 && cp -a web/dist.old-20270101-1600 web/dist && systemctl start augmentor`。
- oa4rust：`cd /usr/local/oa4rust && mv web web.bad && mv web.bak-20270101-1600 web && mv h5 h5.bad && mv h5.bak-20270101-1600 h5`。
- laiyipao：`cd /usr/local/laiyipao && mv admin admin.bad && mv admin.old-20270101-1600 admin && mv h5 h5.bad && mv h5.old-20270101-1600 h5`。

## 7. 边界与未做

- 仅做服务健康、静态入口/资源可达与哈希核对，未做登录后业务流 E2E，未触碰账号与真实业务数据。
- 合并后未重跑 augmentor 全量 pytest（合并仅改 `statistics.py` 且采用上游已测试版本，定向 46 用例通过）；全量 Web 765 用例、lint、build 与三项目全部前端构建均通过。