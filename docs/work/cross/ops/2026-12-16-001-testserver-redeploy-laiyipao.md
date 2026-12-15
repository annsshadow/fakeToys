# 测试服回归部署：laiyipao（持续迭代轮）

- 日期：2026-12-16（02:31–02:34）
- 类型：**测试服部署记录**（人工执行，非 CI；真值不入库，主机一律写作 `oa4rust-test` 别名）
- 触发：持续迭代目标里用户已授权「必要时部署测试服」；上一轮部署（2026-12-15-005）之后 laiyipao 有 4 笔行为修复。

## 0. 结论

| 线 | 状态 | 说明 |
|---|---|---|
| laiyipao 后端 | **已重部署** | 二进制 md5 `458a75779ed1e92c097bd798c876227a`（19,701,922 B）；`healthz` / `readyz` 均 200 |
| oa4rust 后端 / H5 | 未重部署 | 自上次部署后后端只有脚本与 CI 改动，H5 源码未变 |
| augmentor | 不在此主机 | 只影响本地/CI 门禁 |

## 1. 覆盖的提交（上一轮部署之后）

- `a10299a6a` fix(laiyipao): 放弃战斗退还体力改用 levels 表权威
- `6f7a4b7cf` fix(laiyipao): 回放展示的关卡改用 levels 表权威
- `4272ad4b7` fix(laiyipao): 后台战报总怪数改用 levels 表权威
- `dd93b10bb` fix(laiyipao): 卡关诊断推进百分比改用 levels 表权威

无迁移变更，未跑 `lyp-migrate`。

## 2. 构建

```
cd laiyipao/server
GOOS=linux GOARCH=amd64 CGO_ENABLED=0 go build -trimpath -ldflags "-s -w" -o lyp-server-amd64 ./cmd/api
```

（与 `laiyipao/deploy/README.md` 同口径；`-s -w` 剥离后 19,701,922 B。）

## 3. 替换与冒烟

- 上传到远端 `/tmp/deploy-cont/lyp-server-amd64`，`md5sum` 与本地一致后才替换。
- 远端：`install -m 0755` 到 `.new` → 旧件备份为 `/usr/local/laiyipao/bin/lyp-server-amd64.old-cont` → `mv` 覆盖 → `systemctl restart laiyipao`。
- 冒烟：`systemctl is-active laiyipao` = active；直连 `127.0.0.1:9020/healthz` = 200、`/readyz` = 200；远端二进制 md5 与上传一致。
- nginx 路由配置未变，本轮未重复做 Host 探测式冒烟。

## 3.1 部署后回归（同日）

`TEST_DATABASE_URL` 指向已迁移 + 已 seed 的 `laiyipao` 库，`go test ./... -count=1 -timeout 30m`：
**17 个包全 ok，exit 0**（httpapi 402.5s、service 618.0s、store 138.3s、seeder 27.5s、domain 9.2s）。
另核对 `git log bf4ba2e90..HEAD -- laiyipao/server` 为空、工作树干净：线上二进制与当前 Go 源码一致。

## 4. 回滚

```
cp -p /usr/local/laiyipao/bin/lyp-server-amd64.old-cont /usr/local/laiyipao/bin/lyp-server-amd64
systemctl restart laiyipao
```

## 5. 边界

- 仅健康检查冒烟，未做登录后业务流 E2E（未触碰真值数据）。
- 远端 `/tmp/deploy-cont/` 与 `.old-cont` 保留作回滚与复核。
