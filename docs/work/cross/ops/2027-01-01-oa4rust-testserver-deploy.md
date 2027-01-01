# 测试服部署 oa4rust（2027-01-01）

- 日期：2027-01-01
- 类型：**测试服部署记录**（人工执行，非 CI；真值不入库，主机/域名一律写作 `<TEST_HOST>` / `<YOUR_TEST_DOMAIN>`）
- 触发：把已推送的 oa4rust 修复提交 `b2cf3834e` 部署到测试服并验证
- 执行：本机 Docker 交叉编译后端、本机 vite/uni 构建桌面端与 H5、scp 上传、远端备份替换、systemd 重启、回环冒烟

## 0. 一句话结论

| 线 | 状态 | 新版本 | 冒烟结果 |
|---|---|---|---|
| oa4rust 后端 | **已部署** | Linux 二进制 md5 `bb4767fb03f5093a369f2943976638f9`（91,353,480 B） | `systemctl is-active` = active；`/health` 200 `ok`；远端文件与运行进程 exe md5 均与本地一致 |
| oa4rust web（桌面端） | **已部署** | 入口 `assets/index-BwyAxC07.js`（来自 `oa4rust/frontend/dist/web`） | 回环 + 占位 Host：`/oa4rust/` 200、入口 JS 200、`<title>OA4Rust</title>` |
| oa4rust H5 | **已部署** | 入口 `assets/index-BrJs6dD9.js`（来自 `oa4rust/mobile/dist/build/h5`） | 回环 + 占位 Host：`/oa4rust-h5/` 200、入口 JS 200 |

- 对应源码：`b2cf3834e`（`origin/main` 已包含该提交；本任务未 commit/push）。
- 部署前已核对 `git diff --stat b2cf3834e..HEAD -- oa4rust` 为空，工作树中的 oa4rust 与触发提交一致。

## 1. 构建

- 后端：`docker run --rm -v "<REPO>/oa4rust/backend:/work" -w /work rust:1.100.1-bookworm bash -c "cargo build --release --locked --bin oa4rust"`，产物 `oa4rust/backend/target/release/oa4rust`，91,353,480 B，md5 `bb4767fb03f5093a369f2943976638f9`。
  - 注意：Windows/MSYS 下挂载路径需用 `$(pwd -W)` 形式；直接用 `/d/...` 会让容器内 `/work` 为空。
- 桌面端：`pnpm --filter @oa4rust/desktop exec vite build` -> `oa4rust/frontend/dist/web`（base `/oa4rust/`），入口 `assets/index-BwyAxC07.js`。
- H5：`pnpm --filter @oa4rust/mobile build:h5` -> `oa4rust/mobile/dist/build/h5`（base `/oa4rust-h5/`），入口 `assets/index-BrJs6dD9.js`。

## 2. 打包与部署

- 时间戳 `TS=20270101-0237`。
- 归档（仓库 `tmp/`，gitignored）：
  - `oa4rust-backend-<TS>.tar.gz`：28,693,851 B，md5 `1cf6b3219f1aa86f235ea1895049ffee`
  - `oa4rust-web-<TS>.tar.gz`：241,282 B，md5 `e5646de5916ee7b97a3200f171ecc070`
  - `oa4rust-h5-<TS>.tar.gz`：204,622 B，md5 `c45c53012cd826667d31acf7872199a0`
- 备份：远端 `/usr/local/oa4rust/{oa4rust,web,h5}` 先 `cp -a` 为同名 `.bak-<TS>`，逐项校验存在（旧二进制 90,948,016 B）。
- 上传：`scp` 到 `/tmp/oa4rust-deploy-<TS>/`，远端与本地 md5 三件全部一致。
- 切换：
  - web：解压到 `web.incoming-<TS>` 并校验 `index.html` 与 `assets/index-*.js`，`mv web web.old-tmp-<TS>` -> `mv web.incoming-<TS> web` -> 清理 `web.old-tmp-<TS>`。
  - h5：同 web 的 incoming/old-tmp 原子切换流程。
  - 后端：`systemctl stop oa4rust` -> `install -m 0755 oa4rust.incoming-<TS>/oa4rust /usr/local/oa4rust/oa4rust` -> `systemctl start oa4rust`，等待 `active`；失败则自动回装 `.bak-<TS>` 并重启。
- 本轮未执行数据库迁移（新进程日志：`0 applied, 132 already applied (skipped)`），未触碰 `pgdata`、远端配置与业务数据。

## 3. 验证

- `systemctl is-active oa4rust` -> `active`。
- 回环 `/health` -> HTTP 200，body `ok`。
- 运行进程 `MainPID` 的 `/proc/<pid>/exe` md5 = `bb4767fb03f5093a369f2943976638f9`，与本地构建产物一致；`/usr/local/oa4rust/oa4rust` 文件 md5 相同。
- nginx 回环（`--resolve` 到 127.0.0.1，Host/域名不落盘不回显）：`/oa4rust/` 200、`assets/index-BwyAxC07.js` 200、`/oa4rust-h5/` 200、`assets/index-BrJs6dD9.js` 200、`/oa4rust-api/health` 200；web 首页含 `<title>OA4Rust</title>`。
- 启动日志（过滤后）：`migrations: 0 applied, 132 already applied (skipped)`、`single-instance mode: ...`、`listening on 0.0.0.0:3010`；过滤窗口内无 ERROR/WARN。

## 4. 回滚

- web：`mv /usr/local/oa4rust/web /usr/local/oa4rust/web.bad && mv /usr/local/oa4rust/web.bak-<TS> /usr/local/oa4rust/web`。
- h5：`mv /usr/local/oa4rust/h5 /usr/local/oa4rust/h5.bad && mv /usr/local/oa4rust/h5.bak-<TS> /usr/local/oa4rust/h5`。
- 后端：`systemctl stop oa4rust && install -m 0755 /usr/local/oa4rust/oa4rust.bak-<TS> /usr/local/oa4rust/oa4rust && systemctl start oa4rust`。

## 5. 未做 / 边界

- 未做登录后业务流 E2E（不触碰账号与真值数据），仅做服务健康、静态入口与 API 健康冒烟。
- 未修改业务源码、远端 nginx/systemd 配置、数据库数据或 `pgdata`；未执行 git commit/push/部署以外的操作。
- 域名级冒烟在远端回环执行，域名/主机/凭据不落盘、不回显；本记录只含占位符。
- 本地归档位于 gitignored `tmp/`，未提交。
