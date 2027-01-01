# 2027-01-01 测试服部署记录（laiyipao，t21 收窄范围）

- 日期：2027-01-01
- 任务：`t21`（attempt `db970e5d-6646-4c7d-8d38-534d130a207e`），captain 已确认部署授权；`t31`（oa4rust）/`t32`（augmentor）并行部署，本记录仅覆盖 laiyipao。
- 分支/提交：`dsh-1df2d021-06da`（已推送 origin 同名分支）；本次部署提交 `47c5e6e4f`（`fix(laiyipao): 修复 64 个开放 issue 并补齐前后端回归`）。
- 约束：未修改业务源码；未新增 commit/push；未回显真实域名/主机/IP/凭据；产物与密钥仅来自本地不入库 `.local.keys`（in-process 注入）。

## 前置确认

- 三项独立验证通过：`t29`（oa4rust 143 项，修订后 5 条后端 verify + pnpm test/test:mobile/typecheck/build 全绿）、`t23`（augmentor 81 项，Python 全量 11341 passed/8 skipped + Web 759/759 + lint + build）、`t20`（laiyipao 64 项，Go 22 包 go test/vet + admin/miniapp 全量全绿）。
- 提交前扫描：按项目分批 `git add` 后对 staged diff 做密钥/DSN/IP 模式扫描，命中 0；`tmp/` 产物未入提交。

## 构建（本地）

- 后端：`cd laiyipao/server && CGO_ENABLED=0 GOOS=linux GOARCH=amd64 go build -ldflags "-s -w" -o ../deploy/bin/lyp-server-amd64 ./cmd/api`。
- admin：`cd laiyipao/admin && VITE_API_BASE=https://<YOUR_TEST_DOMAIN>/laiyipao-api/api/v1 npm run build:only`（base `/laiyipao-admin/`）。
- miniapp H5：`cd laiyipao/miniapp && VITE_API_BASE=https://<YOUR_TEST_DOMAIN>/laiyipao-api/api/v1 npm run build:h5`（H5 `index.html` 包含 `id="app"`，资源相对路径）。
- 产物校验：
  - `lyp-server-amd64` MD5 `641a940608ecb19bd908d6c7fa3bb8fe`（20,349,090 B）
  - `lyp-admin-47c5e6e4f.tgz` MD5 `6a586b80dc657b5ca11755be5ec1d098`
  - `lyp-h5-47c5e6e4f.tgz` MD5 `d4240e9a0d4097f4b22f653cc83eef5f`

## 备份（远端，脱敏）

- 时间戳：`20270101-022322`（远端）。
- 备份：
  - `/usr/local/laiyipao/bin/lyp-server-amd64.bak-20270101-022322`（备份前 MD5 `2a88863e26a673757a7409ce1579ce2e`）
  - `/usr/local/laiyipao/admin.bak-20270101-022322`
  - `/usr/local/laiyipao/h5.bak-20270101-022322`

## 部署

- `scp` 上传到远端 `/tmp`，远端 `md5sum` 与本地一致后安装。
- 二进制：`install -m 0755 /tmp/lyp-server-amd64 /usr/local/laiyipao/bin/lyp-server-amd64`。
- 前端：解压到 `/tmp` 新目录并校验 `index.html` 后原子替换 `/usr/local/laiyipao/admin`、`/usr/local/laiyipao/h5`（旧目录保留为 `.old-20270101-022322`）。
- `systemctl restart laiyipao`；`nginx -t` 通过；`systemctl reload nginx`。

## 冒烟（脱敏）

- `systemctl is-active laiyipao` = `active`。
- 回环：`GET http://127.0.0.1:9020/healthz` => `200 {"ok":true,...}`。
- HTTPS 回环（带 `Host: <YOUR_TEST_DOMAIN>`）：
  - `GET /laiyipao-admin/` => `200`，HTML 含 `assets/index-BGD1Exk-.js`。
  - `GET /laiyipao-h5/` => `200`，HTML 含 `id="app"`。
  - `GET /laiyipao-api/healthz` => `200 {"ok":true,...}`。
  - `GET /laiyipao-api/api/v1/config` => `200`（公开配置返回，`require_login:true`），确认 API 路由可达。
- 远端已安装二进制 MD5 = `641a940608ecb19bd908d6c7fa3bb8fe`（与本地一致）。

## 回滚

```bash
# 后端
install -m 0755 /usr/local/laiyipao/bin/lyp-server-amd64.bak-20270101-022322 /usr/local/laiyipao/bin/lyp-server-amd64
systemctl restart laiyipao

# admin
rm -rf /usr/local/laiyipao/admin.rollback-bad && mv /usr/local/laiyipao/admin /usr/local/laiyipao/admin.rollback-bad
cp -a /usr/local/laiyipao/admin.bak-20270101-022322 /usr/local/laiyipao/admin

# h5
rm -rf /usr/local/laiyipao/h5.rollback-bad && mv /usr/local/laiyipao/h5 /usr/local/laiyipao/h5.rollback-bad
cp -a /usr/local/laiyipao/h5.bak-20270101-022322 /usr/local/laiyipao/h5

nginx -t && systemctl reload nginx
```

## 待办（阻塞 t21 完成）

- 等待 captain 转达 `t31`/`t32` 完成后，执行三项目最终跨项目冒烟并补 `docs/work/cross/ops/2027-01-01-testserver-deploy-final.md`。
