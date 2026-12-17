# 测试服重部 laiyipao（round 90）

- 日期：2026-12-17
- 主机：`<TEST_HOST>`（`oa4rust-test`）
- 目标：把 `opt1000/laiyipao-r660` 当前 HEAD（`b747fca43`）的 laiyipao 服务端二进制送上测试服并验证。
- 相对上一次部署（`142ea4c93`）共 56 个提交，其中服务端 16 个（含 6 个新迁移 00034–00039）。

## 构建

```bash
cd laiyipao/server
GOOS=linux GOARCH=amd64 CGO_ENABLED=0 go build -trimpath -ldflags "-s -w" \
  -o ../../.deploy-tmp/lyp-server-amd64 ./cmd/api
```

- 产物：19,734,690 B
- md5：`977c537b655a972cf88378fe6f42bfb7`

## 部署

1. `scp .deploy-tmp/lyp-server-amd64 <TEST_HOST>:/tmp/lyp-server-amd64-new`
2. 远端 `md5sum` 与本地一致（同上）。
3. 备份旧件：`cp -p /usr/local/laiyipao/bin/lyp-server-amd64 /usr/local/laiyipao/bin/lyp-server-amd64.old-<ts>`（本次 `<ts>` = 20261217130753）。
4. `install -m 755 /tmp/lyp-server-amd64-new /usr/local/laiyipao/bin/lyp-server-amd64 && rm -f /tmp/lyp-server-amd64-new`
5. `systemctl restart laiyipao`

## 验证

- `systemctl is-active laiyipao` → `active`
- `GET http://127.0.0.1:9020/healthz` → `{"ok":true,...}`
- `GET http://127.0.0.1:9020/readyz` → `{"db":"up","ok":true}`
- 迁移随启动自动应用（`MIGRATIONS_ON_BOOT` 默认开启）：`goose_db_version` 已应用 40 行、`MAX(version_id)=39`，30–39 全部在位。
- 新索引已存在：`idx_client_events_occurred`（00039）、`idx_refresh_tokens_expires` / `idx_admin_tokens_expires`（00038）、`idx_admin_audit_logs_admin_id_id`（00037）、`idx_user_sign_ins_sign_date`（00036）、`idx_admin_audit_logs_target_id`（00035）、`idx_replay_verifications_verifier_id_id`（00034）。

## 回滚

```bash
cp -p /usr/local/laiyipao/bin/lyp-server-amd64.old-<ts> /usr/local/laiyipao/bin/lyp-server-amd64
systemctl restart laiyipao
```

- 二进制回滚只回退程序；00034–00039 均为纯增索引迁移，旧二进制可与之共存，无需回滚数据库。
- 本次新开关默认关闭：`--expired-tokens`、`--client-events-days` 都需显式给值才清理；`--client-events-days` 默认 0。

## 说明

- 部署后本地 `.deploy-tmp/` 已删除。
- 未做登录后的真实业务流 E2E（不触碰线上真值数据）；服务端改动由各轮带库测试与独立复核覆盖。
