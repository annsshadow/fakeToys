# t216 迁移守卫扩展：Down 存在性与白名单

- 元数据补录（t267）：任务 t216 ｜ attempt 未记录（原台账未记录） ｜ 执行主体 未记录（原台账未署名） ｜ 日期 2026-12-23（文件名） ｜ 父提交 未记录（原台账未声明） ｜ 判定 未记录（§5 结果有数据，无 verdict）

## 1. 任务

落实 t215 的低危 G1：`laiyipao/server/internal/store/migrations_parse_test.go` 的守卫不只跑 `m.Up`，
还要验证 `m.Down`。

- ① 00008+ 每个迁移断言 Down 存在且可解析。
- ② 00001–00007 缺 Down 用显式白名单并注明理由。
- ③ 00043 的 Down 必须恢复旧 CHECK，并断言注释说明「有 off 行时回滚会失败」。
- ④ 保持无需数据库（goose 解析器 + 假驱动）。

## 2. 依据（修前事实）

- 目录共 43 个迁移，其中 36 个带 `-- +goose Down`；缺的恰好是 00001–00007
  （core / game_config / progression / battle / defense / economy / admin，初始 schema）。
- 原守卫只对每个迁移跑 `m.Up(db)` 并只识别解析错误；Down 段写坏或缺失它看不出来。
- goose v3.30.2 在 `Migration.run` 里先 `sqlparser.ParseSQLMigration` 再连库；
  `m.Down(db)` 走同一路径。Down 是否存在无法从包外读取（解析结果在未导出字段 `sql`），
  只能从迁移文件原文判断。

## 3. 改动

- `migrations_parse_test.go`：
  - 新增 `downMigrationWhitelist`（仅 1–7，各带理由：初始建库，回滚等于删库）。
  - 新增 `TestAllMigrationsHaveDown`：读文件原文判 `-- +goose Down`；
    白名单内的迁移若已有 Down 会报「白名单过期」；白名单外的缺失直接报红；
    有 Down 的迁移再跑 `m.Down(db)`，只把解析错误判红（执行阶段碰假驱动是预期的）；
    白名单里的版本号必须真实存在。
  - 新增 `TestMigration00043DownRestoresModeCheck`：Down 段必须含
    `CHECK (mode IN ('shadow', 'enforce'))`，注释必须提到 off / 回滚 / 失败。

## 4. 验证

- RED（白名单为空时）：`TestAllMigrationsHaveDown` 报 7 条
  `00001_core.sql … 00007_admin.sql 缺 -- +goose Down`；00043 用例 PASS。
- GREEN（补白名单后）：`go test ./internal/store/ -run 'TestAllMigrationsParse|TestAllMigrationsHaveDown|TestMigration00043DownRestoresModeCheck'` → ok。
- `gofmt -l`、`go vet ./internal/store/` → 干净。

## 5. 结果

Down 守卫上线：00008+ 缺 Down 或 Down 解析失败都会在测试里报红；初始 7 个迁移的例外被显式记录。

## 6. 提交与遗留

- 测试与台账分组提交（hash 见任务回报）。
- 遗留：白名单只覆盖 00001–00007；未来若确需不可回滚的迁移，必须显式加白名单并写理由。
