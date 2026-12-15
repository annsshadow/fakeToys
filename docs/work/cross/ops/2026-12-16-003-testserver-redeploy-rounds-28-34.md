# 测试服重新部署：laiyipao（round 28–34 累积的 9 个提交）

- 日期：2026-12-16
- 目标：`<TEST_HOST>` 上的 laiyipao 服务（二进制 `/usr/local/laiyipao/bin/lyp-server-amd64`，systemd 单元 `laiyipao`）
- 源码：`HEAD=369e0db85`（部署前工作树干净）
- 二进制：19,697,826 B，`md5=4a6ebce311b64f1c3a654fb66302bcea`

## 为什么部署

上一次部署记录在 `2026-12-16-001-testserver-redeploy-laiyipao.md`（当时覆盖到 `dd93b10bb`）。
之后 `laiyipao/server` 又有 9 个提交，其中 3 个是**行为修复**，测试服必须跟上才能验证：

| 提交 | 说明 |
|---|---|
| 369e0db85 | flush 期间完成的在途加载不得把旧值写回缓存 |
| 039fdb0c5 | 熔断判定移出闸门锁 |
| 70c15d00a | /config 内容版本按关卡快照代次记忆化 |
| 2b524c123 | 邮件列表对真实库报错（`claimed` 列、timestamptz 扫描），周期补足合并为一条 |
| f48399db6 | 埋点入库改用 pgx.Batch |
| f9a440bf3 | 关卡缓存锁外加载 + singleflight |
| 370cfb8d8 / 515a66b02 | gofmt 漂移 |
| e76696018 | 关卡波次一次查完（去掉逐关 N+1） |

**无迁移变更**：`git log bf4ba2e90..HEAD -- laiyipao/server/migrations` 为空。

## 做法

```sh
# 本地构建（Windows 交叉编译）
cd laiyipao/server
GOOS=linux GOARCH=amd64 CGO_ENABLED=0 go build -trimpath -ldflags "-s -w" \
  -o ../../.deploy-tmp/lyp-server-amd64 ./cmd/api
md5sum .deploy-tmp/lyp-server-amd64        # 4a6ebce311b64f1c3a654fb66302bcea

# 上传并核对
scp .deploy-tmp/lyp-server-amd64 <TEST_HOST>:/tmp/lyp-server-amd64.new
ssh <TEST_HOST> 'md5sum /tmp/lyp-server-amd64.new'

# 备份 + 安装 + 重启
ssh <TEST_HOST> '
  ts=$(date +%Y%m%d-%H%M%S)
  cp -p /usr/local/laiyipao/bin/lyp-server-amd64 /usr/local/laiyipao/bin/lyp-server-amd64.old-$ts
  install -m 755 /tmp/lyp-server-amd64.new /usr/local/laiyipao/bin/lyp-server-amd64
  systemctl restart laiyipao && sleep 2
  systemctl is-active laiyipao
  curl -fsS http://127.0.0.1:9020/healthz; echo
  curl -fsS http://127.0.0.1:9020/readyz;  echo
'
rm -rf .deploy-tmp
```

## 结果

- 上传后的 md5 与本地一致：`4a6ebce311b64f1c3a654fb66302bcea`
- `systemctl is-active laiyipao` → `active`
- `/healthz` → `{"ok":true,"time":"…"}`
- `/readyz` → `{"db":"up","ok":true}`
- 备份：`/usr/local/laiyipao/bin/lyp-server-amd64.old-<ts>`

## 回滚

```sh
ssh <TEST_HOST> 'cp -p /usr/local/laiyipao/bin/lyp-server-amd64.old-<ts> /usr/local/laiyipao/bin/lyp-server-amd64 && systemctl restart laiyipao'
```
