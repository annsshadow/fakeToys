# 测试服重新部署：laiyipao 后端（2026-12-16 第 2 次）

- 目标主机：`<TEST_HOST>`（ssh 别名 `oa4rust-test`，真值不入库）
- 部署提交：`5a71ee96d`（HEAD），二进制从该提交交叉编译
- 产物：`lyp-server-amd64`，19,701,922 B，md5 `d22d2dede02a0d289c2a8be988ebfd79`
  （`GOOS=linux GOARCH=amd64 CGO_ENABLED=0 go build -trimpath -ldflags "-s -w" ./cmd/api`）

## 步骤

1. scp 到远端临时路径，`md5sum` 与本地一致后 `install -m 755` 到
   `/usr/local/laiyipao/bin/lyp-server-amd64`；旧件备份为
   `lyp-server-amd64.old-<时间戳>`（同目录已有多个历史备份）。
2. `systemctl restart laiyipao` → `active`；
   `http://127.0.0.1:9020/healthz` → `{"ok":true,...}`，
   `/readyz` → `{"db":"up","ok":true}`。
3. 迁移：服务启动时 `MIGRATIONS_ON_BOOT` 默认 true，本次包含
   `00034_verification_verifier_id_index.sql`（`verification_records`
   的 `(verifier_id, id DESC)` 索引）。没有单独的 `lyp-migrate` 调用；
   启动成功即迁移成功（失败会中止启动）。

## 本次包含的主要变更（自上次部署以来）

- 钱包变动与流水合并为一条 CTE（`7f02a9579`），并修复归属过滤回归（`6034c012d`）。
- 后台用户详情验真统计改为两阶段聚合（`a81c90108`）。
- 验真查询走新索引的查询整形（`1060cebdc`）。

## 回滚

`cp -p /usr/local/laiyipao/bin/lyp-server-amd64.old-<时间戳> /usr/local/laiyipao/bin/lyp-server-amd64 && systemctl restart laiyipao`。
迁移 00034 是纯加索引，回滚二进制不需要撤销它（`goose Down` 可删）。
