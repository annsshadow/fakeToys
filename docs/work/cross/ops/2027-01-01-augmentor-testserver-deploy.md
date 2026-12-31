# augmentor 测试服部署（2027-01-01）

- 日期：2027-01-01
- 类型：**测试服部署记录**（人工执行，非 CI；真值不入库，域名一律写作 `<YOUR_TEST_DOMAIN>`）
- 触发：把 `b1c3ff4f436d47cbfc839b93eff618e040159c30`（augmentor 81 个开放 issue 修复后的收口提交）部署到测试服并验证
- 执行：本机构建 web、打包、`scp` 上传、远端备份与替换、systemd 重启、回环与域名级冒烟
- 未 commit / 未 push（部署产物与本文记录之外无仓库变更）

## 0. 一句话结论

| 线 | 状态 | 版本 / 产物 | 冒烟结果 |
|---|---|---|---|
| augmentor 后端 + web | **已部署** | `b1c3ff4f436d47cbfc839b93eff618e040159c30`；入口 `index-XNJCHZcq.js` | `systemctl is-active` = active；回环 `/api/health` 200 `{"status":"ok","version":"3.0.0"}`；域名级 `/augmentor/` 200、`/augmentor-api/api/health` 200、入口 JS 200 |
| 旧版回滚资产 | **已保留** | 代码包备份 + `web/dist.old-20270101-021456`（90 个文件） | 备份 tar md5 与清单见 §3 |
| config/data/venv/checkpoints | **未触碰** | mtime 均早于部署时刻 | §4.3 |

## 1. 前端构建

```bash
cd augmentor/web
VITE_BASE=/augmentor/ VITE_API_BASE=/augmentor-api/api npm run build
VITE_BASE=/augmentor/ VITE_API_BASE=/augmentor-api/api npm run build:check
```

- `build`：3890 modules，689–716 ms，产物 `augmentor/web/dist`。
- `build:check` 全部通过：入口 `index-XNJCHZcq.js` 46.5 kB ≤ 50；11 个页面 chunk 齐全且 ≤ 100 kB；首屏 modulepreload 不含 echarts；大 vendor 未超基线；index.html 引用的产物全部在场；产物内无未替换占位符。
- 注意：`build:check` 脚本内部会再次执行 `build`，最终 dist 为同一次构建结果，md5 打包前后一致。

## 2. 打包（不含真值）

```bash
cd augmentor
tar czf ../tmp/deploy-t32/aug-new-20270101-021456.tgz \
  --exclude='__pycache__' --exclude='*.pyc' \
  augmentor api cli.py requirements.txt requirements-core.txt \
  requirements-dev.txt requirements-legacy.txt requirements.lock.json web/dist
```

- 仓库顶层实际入口为 `augmentor/api/main.py`（systemd `ExecStart=venv/bin/python -m uvicorn api.main:app`，`WorkingDirectory=/usr/local/augmentor`），故包内只需 `augmentor/`、`api/`、`cli.py`、`requirements*`、`web/dist`。
- 远端顶层的 `main.py` / `pipeline.py` / `quality.py` / `stage_gate.py` / `deps.py` / `diagnostics.py` / `exceptions.py` / `visualizer.py` / `audit.py` 是历史兼容脚本，服务入口不引用，本包**不覆盖**，保持原样。
- 包尺寸 1.3M；包内**不含** `config.yaml`、`data/`、`venv/`、`etc/`、`checkpoints/`、任何 `.env`（解包后逐项校验不存在）。
- 产物 md5：`efb745b2584c4e2eff8aa59031965cab`；上传到远端 `/tmp/aug-new-20270101-021456.tgz` 后 `md5sum` 一致。

## 3. 远端备份

```bash
ssh oa4rust-test 'cd /usr/local/augmentor && mkdir -p backups && tar czf backups/aug-backup-20270101-021456.tgz \
  augmentor api web/dist cli.py requirements.txt requirements-core.txt requirements-dev.txt \
  requirements-legacy.txt requirements.lock.json'
```

- 备份文件：`/usr/local/augmentor/backups/aug-backup-20270101-021456.tgz`（3.1M，md5 `3bb8d97375d4195be8825263a1a5723b`）。
- web 原地回滚点：`/usr/local/augmentor/web/dist.old-20270101-021456`（切换前的完整 dist，90 个文件，含 `index.html`）。
- 备份与回滚点均只含代码/产物，不含 `config.yaml`、`data/`、`venv/` 等运行时真值。

## 4. 部署过程

### 4.1 替换

```bash
cd /usr/local/augmentor
rm -rf .incoming-20270101-021456 && mkdir .incoming-20270101-021456
tar xzf /tmp/aug-new-20270101-021456.tgz -C .incoming-20270101-021456
# 校验 augmentor/__init__.py、api/main.py、web/dist/index.html 存在；确认未带 config/data/venv/etc/checkpoints/.env
systemctl stop augmentor
rsync -a --delete .incoming-20270101-021456/augmentor/ augmentor/
rsync -a --delete .incoming-20270101-021456/api/ api/
cp -f .incoming-20270101-021456/cli.py cli.py
# web 原子切换
cp -a .incoming-20270101-021456/web/dist web/dist.new-20270101-021456
mv web/dist web/dist.old-20270101-021456
mv web/dist.new-20270101-021456 web/dist
systemctl start augmentor
```

- 上传代码后抽查远端 5 个关键文件 md5，与本地一致：`augmentor/vector/faiss.py`、`augmentor/cache.py`、`augmentor/pipeline.py`、`augmentor/versioning.py`、`api/routes/augment.py`。
- 服务停机仅覆盖 `rsync` 两目录与 web 两次 `mv` 的时间窗口；替换完成后立即 `systemctl start`。

### 4.2 依赖

- 部署前逐个比对 5 个 requirements 文件（`requirements.txt`、`-core`、`-dev`、`-legacy`、`requirements.lock.json`）与远端现有文件：**全部一致**。
- 结论：**未安装、未升级任何 Python 包，venv 未改动**。

### 4.3 受保护路径

部署时间为 2027-01-01 02:15–02:16（CST），以下路径 mtime 均早于部署，未被覆盖：

| 路径 | mtime |
|---|---|
| `config.yaml` | 2026-12-28 18:23 |
| `checkpoints/` | 2026-11-25 12:02 |
| `venv/` | 2026-12-24 19:07 |
| `etc/` | 2026-11-20 11:08 |
| `data/` | 2026-12-28 21:34 |

## 5. 验证

1. **服务状态**：`ssh -o BatchMode=yes oa4rust-test 'systemctl is-active augmentor'` → `active`；`SubState=running`，`NRestarts=0`。
2. **回环健康检查**：`ssh -o BatchMode=yes oa4rust-test 'curl -sS -o /dev/null -w "%{http_code}" http://127.0.0.1:8000/api/health'` → `200`；正文 `{"status":"ok","version":"3.0.0"}`。回环根路径 `/` → 200。
3. **域名级冒烟**（在部署机上从 nginx 配置进程内解析 Host，仅回显状态码，域名不回显、不落库）：
   - `https://<YOUR_TEST_DOMAIN>/augmentor/` → 200
   - `https://<YOUR_TEST_DOMAIN>/augmentor-api/api/health` → 200
   - `https://<YOUR_TEST_DOMAIN>/augmentor/assets/index-XNJCHZcq.js` → 200
   - 明文 `http://<YOUR_TEST_DOMAIN>/augmentor/` → 301（跳转 HTTPS，符合预期）
4. **前端产物完整性**：`web/dist/index.html` 引用 `/augmentor/assets/...`，逐个 `test -f` 全部在场；`web/dist.old-20270101-021456/index.html` 存在且共 90 个文件，可回滚。
5. **日志**：`journalctl -u augmentor --since '10 min ago' -p warning` → `No entries`（重启后无 warning/error）。

## 6. 回滚

```bash
ssh oa4rust-test
cd /usr/local/augmentor
systemctl stop augmentor
# 方式 A：仅回滚 web（不影响后端）
rm -rf web/dist && mv web/dist.old-20270101-021456 web/dist
# 方式 B：代码整体还原（含 web/dist）
mkdir -p .rollback && tar xzf backups/aug-backup-20270101-021456.tgz -C .rollback
rsync -a --delete .rollback/augmentor/ augmentor/
rsync -a --delete .rollback/api/ api/
cp -f .rollback/cli.py cli.py
rm -rf web/dist && cp -a .rollback/web/dist web/dist
systemctl start augmentor
curl -sS -o /dev/null -w '%{http_code}\n' http://127.0.0.1:8000/api/health   # 期望 200
```

- 回滚不改 `config.yaml` / `data/` / `venv/` / `etc/` / `checkpoints/`；无需重新安装依赖（本次未动 venv）。

## 7. 边界与残留

- 未修改任何业务源码；仓库变更仅本文档（另有 `tmp/deploy-t32/` 为 gitignored 临时产物）。
- 远端残留（可手动清理，不影响服务）：`/tmp/aug-new-20270101-021456.tgz`、`/usr/local/augmentor/.incoming-20270101-021456`、`/usr/local/augmentor/web/dist.old-20270101-021456`、备份 tar。
