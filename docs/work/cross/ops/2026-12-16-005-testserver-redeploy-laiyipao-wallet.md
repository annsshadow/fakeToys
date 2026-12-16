# 2026-12-16-005 测试服重部 laiyipao（钱包合并与回归修复）

- 日期：2026-12-16
- 主机：测试服（地址不入库，见部署环境变量 / SSH 配置别名）
- 目的：把上一轮部署之后 `laiyipao/server` 的两笔改动送上测试服：
  - `7f02a9579` perf(laiyipao): 钱包变动与流水合并成一条语句
  - `6034c012d` fix(laiyipao): 钱包归属守卫与流水失败用例跟随合并语句
- 迁移：无新增（`00034_verification_verifier_id_index` 已于上一轮随启动生效）。

## 构建

```bash
cd laiyipao/server
GOOS=linux GOARCH=amd64 CGO_ENABLED=0 go build -trimpath -ldflags "-s -w" \
  -o ../../.deploy-tmp/lyp-server-amd64 ./cmd/api
```

- 产物：19,701,922 B
- md5：`49b666fe4aa1750a9777adb269ef7d13`（上传后远端复核一致）

## 部署

1. `scp` 到远端临时目录；
2. `cp -p` 备份旧二进制为 `/usr/local/laiyipao/bin/lyp-server-amd64.old-<时间戳>`；
3. `install -m 755` 覆盖；
4. `systemctl restart laiyipao`。

## 验证

- `systemctl is-active laiyipao` → `active`
- `GET 127.0.0.1:9020/healthz` → `{"ok":true,...}`
- `GET 127.0.0.1:9020/readyz` → `{"db":"up","ok":true}`

## 回滚

```bash
cp -p /usr/local/laiyipao/bin/lyp-server-amd64.old-<时间戳> \
      /usr/local/laiyipao/bin/lyp-server-amd64
systemctl restart laiyipao
```
