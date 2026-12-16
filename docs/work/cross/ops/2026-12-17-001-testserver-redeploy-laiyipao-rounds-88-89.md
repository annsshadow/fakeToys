# 测试服重部 laiyipao（round 89）

- 日期：2026-12-17
- 主机：`<TEST_HOST>`（`oa4rust-test`）
- 目标：把 `opt1000/laiyipao-r660` 当前 HEAD 的 laiyipao 服务端二进制送上测试服并验证。

## 构建

```bash
cd laiyipao/server
GOOS=linux GOARCH=amd64 CGO_ENABLED=0 go build -trimpath -ldflags "-s -w" \
  -o ../../.deploy-tmp/lyp-server-amd64 ./cmd/api
```

- 产物：19,730,594 B
- md5：`0cfe890fe0d3db3bca67bdd76dc60695`

## 部署

1. `scp .deploy-tmp/lyp-server-amd64 <TEST_HOST>:/tmp/lyp-server-amd64-new`
2. 远端 `md5sum` 与本地一致（同上）。
3. 备份旧件：`cp -p /usr/local/laiyipao/bin/lyp-server-amd64 /usr/local/laiyipao/bin/lyp-server-amd64.old-<ts>`（本次 `<ts>` = 20261217000444）。
4. `install -m 755 /tmp/lyp-server-amd64-new /usr/local/laiyipao/bin/lyp-server-amd64 && rm -f /tmp/lyp-server-amd64-new`
5. `systemctl restart laiyipao`

## 验证

- `systemctl is-active laiyipao` → `active`
- `GET http://127.0.0.1:9020/healthz` → `{"ok":true,...}`
- `GET http://127.0.0.1:9020/readyz` → `{"db":"up","ok":true}`

## 回滚

```bash
cp -p /usr/local/laiyipao/bin/lyp-server-amd64.old-<ts> /usr/local/laiyipao/bin/lyp-server-amd64
systemctl restart laiyipao
```

## 说明

- 本次无迁移变更（迁移随启动自动应用，MIGRATIONS_ON_BOOT 默认开启）。
- 部署后本地 `.deploy-tmp/` 已删除。
