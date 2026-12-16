# 测试服重部 laiyipao（审计日志/波次/钱包批量修复）

- 日期：2026-12-16
- 来源：仓库 HEAD `3b2b2ff24`（含自上次 laiyipao 部署以来全部 `laiyipao/server` 提交）
- 主机：`<TEST_HOST>`（SSH 别名，真实地址不入库）
- 产物：`lyp-server-amd64`，19,722,402 字节，md5 `86a6c7accf531854654e2013715136dd`

## 构建

```bash
cd laiyipao/server
GOOS=linux GOARCH=amd64 CGO_ENABLED=0 \
  go build -trimpath -ldflags "-s -w" -o ../../.deploy-tmp/lyp-server-amd64 ./cmd/api
```

## 部署

```bash
scp .deploy-tmp/lyp-server-amd64 <TEST_HOST>:/tmp/lyp-server-amd64.new
ssh <TEST_HOST> 'md5sum /tmp/lyp-server-amd64.new   # 必须与本地一致
  cp -p /usr/local/laiyipao/bin/lyp-server-amd64 /usr/local/laiyipao/bin/lyp-server-amd64.old-<时间戳>
  install -m 755 /tmp/lyp-server-amd64.new /usr/local/laiyipao/bin/lyp-server-amd64
  systemctl restart laiyipao'
```

## 验证

- 远端 md5 与本地一致（`86a6c7ac…`）
- `systemctl is-active laiyipao` → `active`
- `curl 127.0.0.1:9020/healthz` → `{"ok":true,...}`
- `curl 127.0.0.1:9020/readyz` → `{"db":"up","ok":true}`
- 本次无迁移变更（migrations 目录自上次部署无新文件）

## 回滚

```bash
ssh <TEST_HOST> 'install -m 755 /usr/local/laiyipao/bin/lyp-server-amd64.old-<时间戳> \
  /usr/local/laiyipao/bin/lyp-server-amd64 && systemctl restart laiyipao'
```
