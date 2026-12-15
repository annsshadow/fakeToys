# 2026-12-16 测试服再发布：关卡波次批量加载

- 时间：2026-12-16 04:18（+08:00）
- 目标主机：`oa4rust-test`（地址不入库；见本机 ssh 配置）
- 覆盖的提交（自上次发布 `bf4ba2e90` 之后 `laiyipao/server` 的全部改动）：
  - `e76696018` perf(laiyipao): 关卡波次一次查完，去掉逐关 N+1
  - `370cfb8d8` style(laiyipao): single_instance.go 注释块按 gofmt 重排（无行为变化）
- 构建：
  ```bash
  cd laiyipao/server
  GOOS=linux GOARCH=amd64 CGO_ENABLED=0 \
    go build -trimpath -ldflags "-s -w" -o lyp-server-amd64 ./cmd/api
  ```
  - 产物 19,701,922 B，md5 `57c309c997356ada20c336520baf345c`（上传后远端核对一致）。
- 发布：
  1. `scp lyp-server-amd64 <host>:/tmp/lyp-server-amd64.new`
  2. 远端核对 md5；
  3. 备份旧件为 `/usr/local/laiyipao/bin/lyp-server-amd64.old-r25`；
  4. `install -m 755` 覆盖 `/usr/local/laiyipao/bin/lyp-server-amd64`；
  5. `systemctl restart laiyipao`。
- 结果：`systemctl is-active laiyipao` → `active`；
  `GET http://127.0.0.1:9020/healthz` → `{"ok":true,...}`；
  `GET .../readyz` → `{"db":"up","ok":true}`。
- 迁移：无（本次不涉及表结构）。
- 回滚：`cp -p /usr/local/laiyipao/bin/lyp-server-amd64.old-r25 /usr/local/laiyipao/bin/lyp-server-amd64 && systemctl restart laiyipao`。
- 说明：本次只为把波次批量加载上线；`/config` 的缓存重建从 1 + N 次往返降为 2 次。
