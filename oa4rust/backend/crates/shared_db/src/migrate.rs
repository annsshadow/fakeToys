// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

// ──────────────────────────────────────────────────────────────────────────────
// migrate — 内置数据库迁移运行器
//
// 设计目标：让 oa4rust 在启动时（或 `oa4rust --migrate-only` 时）自行按序应用
// `migrations/` 下的全部正向 SQL，无需手工执行，也不需要外部迁移工具。
//
// 实现约束（离线优先）：
//   - 不引入运行时依赖。迁移目录通过编译期烘焙的
//     `CARGO_MANIFEST_DIR/../../migrations` 解析（即工作区根 migrations/），
//     允许被环境变量 `MIGRATIONS_DIR` 覆盖（部署时指向随包分发的 migrations/）。
//   - 校验和使用已缓存的 sha2 + base64，避免新增 crate。
//
// 关键约定：
//   - 正向迁移文件名形如 `NNN_description.sql`；`*_rollback.sql` 与 `archive/`
//     下的文件**不会**被自动应用（仅用于手工回滚）。
//   - 每条迁移在独立事务内执行，成功后在 `schema_migrations` 落记录
//     （version + sha256 校验和 + 耗时）。
//   - 已应用且校验和一致的迁移会被跳过（幂等）；校验和不一致默认 loudly fail，
//     防止"改了已上线迁移却悄悄跳过"的静默错误。确需放行时只能用
//     `MIGRATIONS_ALLOW_CHECKSUM_DRIFT=1` 显式逃生（会大声告警并更新存储校验和）。
//   - `migrate --rollback-to <version> [--apply]` 是对称的回滚入口：默认
//     dry-run，先校验目标版本与正/回滚配对，再逆序执行 `*_rollback.sql`；
//     `--apply` 才真正改库，任一条失败即停（不回滚已成功的条目）。
// ──────────────────────────────────────────────────────────────────────────────

use base64::{Engine as _, engine::general_purpose::STANDARD as B64};
use deadpool_postgres::Pool;
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::path::PathBuf;

use crate::db::dialect;

/// 默认迁移目录：编译期烘焙为工作区根 `migrations/`。
/// 部署时可用环境变量 `MIGRATIONS_DIR` 覆盖。
fn migrations_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("MIGRATIONS_DIR") {
        return PathBuf::from(dir);
    }
    PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../migrations"))
}

/// 单次迁移运行结果汇总。
#[derive(Debug, Default, Clone)]
pub struct MigrationReport {
    /// 本次新应用的迁移文件名。
    pub applied: Vec<String>,
    /// 因已应用且校验和一致而跳过的迁移文件名。
    pub skipped: Vec<String>,
}

impl MigrationReport {
    pub fn total(&self) -> usize {
        self.applied.len() + self.skipped.len()
    }
}

/// 回滚计划中的一条：正向版本 → 它的回滚文件。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RollbackEntry {
    /// `schema_migrations.version`（正向迁移文件名）。
    pub version: String,
    /// 与正向版本同号的 `*_rollback.sql` 文件名。
    pub rollback_file: String,
}

/// 回滚计划：目标版本解析 + 正/回滚配对校验的结果。
#[derive(Debug, Default, Clone)]
pub struct RollbackPlan {
    /// 保留的最新版本；`None` 表示回滚到空库（目标 `0`）。
    pub keep: Option<String>,
    /// 逆序执行清单（最新 → 最旧）。
    pub entries: Vec<RollbackEntry>,
}

/// [`rollback_migrations`] 的结果（dry-run 时 `rolled_back` 为空）。
#[derive(Debug, Default, Clone)]
pub struct RollbackReport {
    /// 是否为 dry-run（未改库）。
    pub dry_run: bool,
    /// 回滚后保留的最新版本；`None` 表示全部回滚。
    pub keep: Option<String>,
    /// 计划执行的回滚文件（逆序，与执行顺序一致）。
    pub planned: Vec<String>,
    /// 实际执行成功的回滚文件（`--apply` 且未失败时等于 `planned`）。
    pub rolled_back: Vec<String>,
}

/// 把 `tokio_postgres` 的错误展开成可定位的文本。
///
/// ⚠️ 直接 `{}` 打印 `tokio_postgres::Error` 只会得到 **"db error"** ——
/// 真正的原因（SQLSTATE、服务端 message、DETAIL/HINT）在 `as_db_error()` 里。
/// 迁移运行器是启动路径上唯一会改库结构的组件，它失败时运维最需要的就是
/// 「哪条 SQLSTATE、哪个列/表」；只剩 "db error" 的话，排查只能靠人肉把
/// 迁移文件逐条贴进 psql 复现（实测踩过：019 因为库结构漂移缺列而失败，
/// 日志里只有 "db error"，看不出是 `column "person_unique" does not exist`）。
fn describe_pg_error(e: &deadpool_postgres::tokio_postgres::Error) -> String {
    if let Some(db) = e.as_db_error() {
        let mut s = format!("{} (SQLSTATE {})", db.message(), db.code().code());
        if let Some(detail) = db.detail() {
            s.push_str(&format!("; detail: {detail}"));
        }
        if let Some(hint) = db.hint() {
            s.push_str(&format!("; hint: {hint}"));
        }
        return s;
    }
    // 非服务端错误（IO 断开、协议错误）没有 SQLSTATE，退到 source 链。
    if let Some(src) = std::error::Error::source(e) {
        return format!("{src}");
    }
    e.to_string()
}

/// O1：多实例并发启动时的迁移串行化锁（PG 会话级 advisory lock 的 key）。
///
/// 改前真实后果（O1 探针实测，两个运行者并发跑同一空库）：
/// `CREATE TABLE IF NOT EXISTS schema_migrations` 并发执行撞 pg_type 唯一索引
/// （后到者 SQLSTATE 23505，`pg_type_typname_nsp_index` 冲突），该实例
/// `run_migrations` 返回 Err → 启动失败。滚动重启/多副本部署必踩。
///
/// 取值为 i64 常量（"oa_migra" 的 ASCII），advisory lock 作用域是单库，
/// 与业务侧其它 advisory lock 撞 key 的概率可忽略。
const MIGRATION_ADVISORY_LOCK_KEY: i64 = 0x6F61_5F6D_6967_7261;

/// 校验和漂移的显式逃生口。默认关闭；只有确认漂移无害时临时开启。
const ALLOW_CHECKSUM_DRIFT_ENV: &str = "MIGRATIONS_ALLOW_CHECKSUM_DRIFT";

/// 已应用迁移的校验和与磁盘文件不一致时的处置决定。
///
/// 抽成纯函数是为了让这条分支**不依赖数据库**也能单测：
/// DB 用例在无 `DATABASE_URL` 时只能 SKIP，不能算通过。
#[derive(Debug, PartialEq, Eq)]
enum ChecksumDriftAction {
    /// 校验和一致：已应用，跳过重放。
    SkipUnchanged,
    /// 文件在应用后被改动：默认拒绝启动（错误信息带修复步骤）。
    Fail { message: String },
    /// 显式开启逃生口：大声告警后更新存储校验和（不重放）。
    AllowAndUpdate,
}

/// 解析逃生口取值：只有显式的真值才开启，未设置/其它值一律关闭。
fn parse_allow_checksum_drift(value: Option<&str>) -> bool {
    matches!(value.map(str::trim), Some("1" | "true" | "TRUE" | "yes"))
}

fn allow_checksum_drift() -> bool {
    parse_allow_checksum_drift(std::env::var(ALLOW_CHECKSUM_DRIFT_ENV).ok().as_deref())
}

fn checksum_drift_action(
    name: &str,
    stored: &str,
    current: &str,
    allow_drift: bool,
) -> ChecksumDriftAction {
    if stored == current {
        return ChecksumDriftAction::SkipUnchanged;
    }
    if allow_drift {
        return ChecksumDriftAction::AllowAndUpdate;
    }
    ChecksumDriftAction::Fail {
        message: format!(
            "migration checksum drift detected for {name}: database has {stored}, file has {current}.\n\
             An already-applied migration file was modified after it ran; refusing to start\n\
             (the schema no longer matches the migration history, and silently rewriting the\n\
             stored checksum would hide that).\n\
             Fix one of:\n\
             1) restore the original file: git checkout -- migrations/{name} (then retry);\n\
             2) if the change is intentional: revert {name} and put it in a NEW migration\n\
                with the next number;\n\
             3) if you verified the drift is harmless (e.g. comments only) and the schema\n\
                already matches:\n\
                  UPDATE schema_migrations SET checksum = '{current}' WHERE version = '{name}';\n\
                or re-run once with {ALLOW_CHECKSUM_DRIFT_ENV}=1 (loudly warns and updates the\n\
                stored checksum without replaying). Never leave that variable set in production."
        ),
    }
}

/// 应用全部未执行的迁移。幂等、可重复调用。
///
/// 返回 [`MigrationReport`]，便于启动日志与测试断言。
///
/// 当 `DATABASE_DIALECT=mysql`（或 `DB_DIALECT=mysql`）时，
/// 自动将 PostgreSQL 语法的迁移 SQL 重写为 MySQL 兼容语法。
///
/// 并发语义：进入迁移前先取会话级 advisory lock（O1），后到实例阻塞等待
/// 持锁实例跑完全部迁移；拿到锁后逐版本重查 `schema_migrations`，已应用的
/// 自然跳过。锁在函数返回前显式释放（成功/失败路径都释放），防止归还连接
/// 到池后残留会话锁毒害后续使用者；若连接中断，PG 会在断连时自动释放。
/// 锁获取语句不经方言重写：驱动恒为 tokio-postgres，与 DB_DIALECT 无关。
pub async fn run_migrations(pool: &Pool) -> anyhow::Result<MigrationReport> {
    let mut client = pool.get().await?;

    client
        .query_one(
            "SELECT pg_advisory_lock($1)",
            &[&MIGRATION_ADVISORY_LOCK_KEY],
        )
        .await
        .map_err(|e| {
            anyhow::anyhow!(
                "acquiring migration advisory lock failed: {}",
                describe_pg_error(&e)
            )
        })?;

    let result = run_migrations_inner(&mut client).await;

    // 无论成败都显式释放锁；释放失败只在迁移本身成功时才上抛
    // （迁移已失败时保留根因，不用锁释放错误覆盖它）。
    let unlock = client
        .query_one(
            "SELECT pg_advisory_unlock($1)",
            &[&MIGRATION_ADVISORY_LOCK_KEY],
        )
        .await;
    match (result, unlock) {
        (Ok(report), Ok(_)) => Ok(report),
        (Err(e), _) => Err(e),
        (Ok(_), Err(e)) => Err(anyhow::anyhow!(
            "releasing migration advisory lock failed: {}",
            describe_pg_error(&e)
        )),
    }
}

async fn run_migrations_inner(
    client: &mut deadpool_postgres::Object,
) -> anyhow::Result<MigrationReport> {
    let dir = migrations_dir();
    anyhow::ensure!(
        dir.exists(),
        "migrations directory not found at {} (override with MIGRATIONS_DIR)",
        dir.display()
    );
    let d = dialect();

    // 1) 确保迁移追踪表存在（按方言重写列类型）
    let create_table_sql = d.format_sql(
        "CREATE TABLE IF NOT EXISTS schema_migrations (\n\
            version     TEXT PRIMARY KEY,\n\
            applied_at  TIMESTAMPTZ NOT NULL DEFAULT now(),\n\
            checksum    TEXT NOT NULL,\n\
            execution_ms INTEGER NOT NULL DEFAULT 0\n\
        );",
    );
    client.batch_execute(&create_table_sql).await?;

    // 2) 收集正向迁移（排除 archive/ 子目录与 *_rollback.sql），按文件名排序
    let mut entries: Vec<(String, String)> = Vec::new(); // (filename, sql)
    for entry in std::fs::read_dir(&dir)
        .map_err(|e| anyhow::anyhow!("cannot read {}: {}", dir.display(), e))?
    {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            continue;
        }
        let fname = match path.file_name().and_then(|s| s.to_str()) {
            Some(f) => f.to_string(),
            None => continue,
        };
        if fname.ends_with("_rollback.sql") {
            continue;
        }
        let sql = std::fs::read_to_string(&path)
            .map_err(|e| anyhow::anyhow!("cannot read {}: {}", path.display(), e))?;
        entries.push((fname, sql));
    }
    entries.sort_by(|a, b| a.0.cmp(&b.0));

    let mut report = MigrationReport::default();

    for (name, sql) in entries {
        let mut hasher = Sha256::new();
        hasher.update(sql.as_bytes());
        let checksum = B64.encode(hasher.finalize());

        let already: Option<String> = client
            .query_opt(
                &d.format_sql("SELECT checksum FROM schema_migrations WHERE version = $1"),
                &[&name],
            )
            .await?
            .map(|r| r.get(0));

        if let Some(existing) = already {
            match checksum_drift_action(&name, &existing, &checksum, allow_checksum_drift()) {
                ChecksumDriftAction::SkipUnchanged => {
                    report.skipped.push(name);
                    continue;
                }
                // 默认：拒绝启动，错误里带修复步骤（不再静默改库）。
                ChecksumDriftAction::Fail { message } => return Err(anyhow::anyhow!(message)),
                // 显式逃生口：大声告警后更新存储校验和，但不重放迁移。
                ChecksumDriftAction::AllowAndUpdate => {
                    tracing::warn!(
                        "MIGRATION CHECKSUM DRIFT EXPLICITLY ALLOWED via {ALLOW_CHECKSUM_DRIFT_ENV}=1 \
                         for {} ({} -> {}); updating stored checksum WITHOUT replaying. \
                         The database schema may no longer match this file!",
                        name,
                        existing,
                        checksum
                    );
                    client
                        .execute(
                            &d.format_sql(
                                "UPDATE schema_migrations SET checksum = $1 WHERE version = $2",
                            ),
                            &[&checksum, &name],
                        )
                        .await?;
                    report.skipped.push(name);
                    continue;
                }
            }
        }

        // 3) 按方言重写 SQL
        let rewritten_sql = d.format_sql(&sql);

        // 4) 在事务内执行
        let tx = client.transaction().await?;
        let start = std::time::Instant::now();

        if rewritten_sql.trim().is_empty() {
            tx.execute(
                &d.format_sql("INSERT INTO schema_migrations (version, checksum, execution_ms) VALUES ($1, $2, $3)"),
                &[&name, &checksum, &0i32],
            )
            .await?;
            tx.commit().await?;
            report.applied.push(name.clone());
            tracing::info!(target: "migrate", "skipped empty migration {}", name);
            continue;
        }

        tx.batch_execute(&rewritten_sql)
            .await
            .map_err(|e| anyhow::anyhow!("migration {} failed: {}", name, describe_pg_error(&e)))?;
        let ms = start.elapsed().as_millis() as i32;
        tx.execute(
            &d.format_sql("INSERT INTO schema_migrations (version, checksum, execution_ms) VALUES ($1, $2, $3)"),
            &[&name, &checksum, &ms],
        )
        .await?;
        tx.commit().await?;

        tracing::info!(target: "migrate", "applied migration {} ({} ms)", name, ms);
        report.applied.push(name.clone());
    }

    Ok(report)
}

// ──────────────────────────────────────────────────────────────────────────────
// 回滚运行器（--rollback-to）
//
// 迁移只增不减，回滚是唯一的退路：发布出问题时要在**不恢复整库备份**的前提下
// 退回上一个版本。回滚比正向更危险（DROP/ALTER 丢数据），所以这里的顺序是：
//   1) 先解析目标版本（必须已应用），2) 校验每条待回滚迁移都有同号
//   `*_rollback.sql`，3) 默认只 dry-run 列出清单，4) `--apply` 才逐条在事务里
//   执行并删除 `schema_migrations` 记录，任一条失败即停。
// 规划与执行分离：`plan_rollback` 是纯函数，无库也能单测（DB 用例无
// `DATABASE_URL` 时只能 SKIP，不能算通过）。
// ──────────────────────────────────────────────────────────────────────────────

/// 解析 `--rollback-to` 的目标版本，返回回滚后保留的最新版本（`None` = 全清）。
///
/// 匹配规则：
///   - `0` 表示回滚全部；
///   - 精确文件名优先（如 `110_x.sql`）；
///   - 否则按前缀匹配：纯数字目标补 `_`（`006` → `006_`），避免 `06` 误命中
///     `060_*`/`061_*` 等无关编号组；同号组（006/007/089）解析到组内**最后**
///     应用的那条，保证一个编号组要么全保留、要么全回滚。
fn resolve_rollback_target(applied: &[String], target: &str) -> anyhow::Result<Option<String>> {
    let target = target.trim();
    anyhow::ensure!(!target.is_empty(), "--rollback-to target must not be empty");
    if target == "0" {
        return Ok(None);
    }
    if applied.iter().any(|v| v == target) {
        return Ok(Some(target.to_string()));
    }
    let prefix = if target.chars().all(|c| c.is_ascii_digit()) {
        format!("{target}_")
    } else {
        target.to_string()
    };
    let matched: Vec<&String> = applied.iter().filter(|v| v.starts_with(&prefix)).collect();
    anyhow::ensure!(
        !matched.is_empty(),
        "target version {target} is not applied (applied: {} migration(s), e.g. {})",
        applied.len(),
        applied
            .iter()
            .take(3)
            .cloned()
            .collect::<Vec<_>>()
            .join(", ")
    );
    // `applied` 已排序，最后一条即该编号组的最大版本。
    Ok(matched.last().map(|v| (*v).clone()))
}

/// 规划一次回滚：解析目标、校验正/回滚配对，产出逆序执行清单。
///
/// 纯函数（不碰数据库/文件系统），便于在无库环境覆盖「目标不存在」「缺回滚
/// 文件」这些必须在执行前就失败的路径。任何校验失败都返回 `Err`，调用方不得
/// 执行任何 SQL。
fn plan_rollback(
    applied: &[String],
    forward_files: &[String],
    rollback_files: &[String],
    target: &str,
) -> anyhow::Result<RollbackPlan> {
    let mut applied_sorted = applied.to_vec();
    applied_sorted.sort();
    let mut deduped = applied_sorted.clone();
    deduped.dedup();
    anyhow::ensure!(
        deduped.len() == applied_sorted.len(),
        "schema_migrations contains duplicate versions; refusing to roll back"
    );
    anyhow::ensure!(
        !applied_sorted.iter().any(|v| v.ends_with("_rollback.sql")),
        "schema_migrations contains *_rollback.sql entries; migration history is polluted, refusing to roll back"
    );

    let keep = resolve_rollback_target(&applied_sorted, target)?;
    let to_rollback: Vec<String> = applied_sorted
        .iter()
        .rev()
        .filter(|v| keep.as_ref().is_none_or(|k| *v > k))
        .cloned()
        .collect();

    let forward: BTreeSet<&str> = forward_files.iter().map(String::as_str).collect();
    let rollback: BTreeSet<&str> = rollback_files.iter().map(String::as_str).collect();

    let mut entries = Vec::with_capacity(to_rollback.len());
    let mut missing_forward = Vec::new();
    let mut missing_rollback = Vec::new();
    for version in &to_rollback {
        if !forward.contains(version.as_str()) {
            missing_forward.push(version.clone());
        }
        // `111_x.sql` → `111_x_rollback.sql`（与正向文件同号配对）。
        let rollback_file = format!(
            "{}_rollback.sql",
            version.strip_suffix(".sql").unwrap_or(version)
        );
        if !rollback.contains(rollback_file.as_str()) {
            missing_rollback.push(rollback_file.clone());
        }
        entries.push(RollbackEntry {
            version: version.clone(),
            rollback_file,
        });
    }
    anyhow::ensure!(
        missing_forward.is_empty(),
        "applied migration(s) have no forward file on disk: {}",
        missing_forward.join(", ")
    );
    anyhow::ensure!(
        missing_rollback.is_empty(),
        "refusing to roll back: missing *_rollback.sql for {} (every rolled-back migration must be reversible)",
        missing_rollback.join(", ")
    );

    Ok(RollbackPlan { keep, entries })
}

/// 读取迁移目录里的正向/回滚文件名（不含子目录）。
fn scan_migration_files(dir: &std::path::Path) -> anyhow::Result<(Vec<String>, Vec<String>)> {
    let mut forward = Vec::new();
    let mut rollback = Vec::new();
    for entry in std::fs::read_dir(dir)
        .map_err(|e| anyhow::anyhow!("cannot read {}: {}", dir.display(), e))?
    {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            continue;
        }
        let Some(fname) = path.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        let fname = fname.to_string();
        if fname.ends_with("_rollback.sql") {
            rollback.push(fname);
        } else if fname.ends_with(".sql") {
            forward.push(fname);
        }
    }
    forward.sort();
    rollback.sort();
    Ok((forward, rollback))
}

/// 回滚已应用的迁移到 `target` 版本（保留 `target` 及其之前的全部迁移）。
///
/// 默认 dry-run，只返回计划；`apply = true` 才逐条执行 `*_rollback.sql` 并在
/// 同一事务里删除 `schema_migrations` 记录。执行顺序是最新 → 最旧；任一条
/// 失败立即返回错误（当前条事务回滚，之前成功的条目保持已回滚，之后的条目
/// 不再尝试）——不会清库，也不会自动重放。
///
/// 与 [`run_migrations`] 共用同一把 advisory lock，回滚和正向迁移不会并发。
pub async fn rollback_migrations(
    pool: &Pool,
    target: &str,
    apply: bool,
) -> anyhow::Result<RollbackReport> {
    let mut client = pool.get().await?;
    client
        .query_one(
            "SELECT pg_advisory_lock($1)",
            &[&MIGRATION_ADVISORY_LOCK_KEY],
        )
        .await
        .map_err(|e| {
            anyhow::anyhow!(
                "acquiring migration advisory lock failed: {}",
                describe_pg_error(&e)
            )
        })?;

    let result = rollback_migrations_inner(&mut client, target, apply).await;

    let unlock = client
        .query_one(
            "SELECT pg_advisory_unlock($1)",
            &[&MIGRATION_ADVISORY_LOCK_KEY],
        )
        .await;
    match (result, unlock) {
        (Ok(report), Ok(_)) => Ok(report),
        (Err(e), _) => Err(e),
        (Ok(_), Err(e)) => Err(anyhow::anyhow!(
            "releasing migration advisory lock failed: {}",
            describe_pg_error(&e)
        )),
    }
}

async fn rollback_migrations_inner(
    client: &mut deadpool_postgres::Object,
    target: &str,
    apply: bool,
) -> anyhow::Result<RollbackReport> {
    let dir = migrations_dir();
    anyhow::ensure!(
        dir.exists(),
        "migrations directory not found at {} (override with MIGRATIONS_DIR)",
        dir.display()
    );
    let (forward, rollback) = scan_migration_files(&dir)?;

    let applied: Vec<String> = client
        .query(
            "SELECT version FROM schema_migrations ORDER BY version ASC",
            &[],
        )
        .await
        .map_err(|e| {
            anyhow::anyhow!(
                "cannot read schema_migrations (has this database ever been migrated?): {}",
                describe_pg_error(&e)
            )
        })?
        .into_iter()
        .map(|r| r.get(0))
        .collect();

    // 先校验：目标必须已应用，每条待回滚迁移必须有同号回滚文件。
    let plan = plan_rollback(&applied, &forward, &rollback, target)?;
    let planned: Vec<String> = plan
        .entries
        .iter()
        .map(|e| e.rollback_file.clone())
        .collect();
    for f in &planned {
        tracing::info!(target: "migrate", "rollback plan: {}", f);
    }
    let mut report = RollbackReport {
        dry_run: !apply,
        keep: plan.keep.clone(),
        planned,
        rolled_back: Vec::new(),
    };
    if !apply {
        return Ok(report);
    }

    let d = dialect();
    for entry in &plan.entries {
        let path = dir.join(&entry.rollback_file);
        let sql = std::fs::read_to_string(&path)
            .map_err(|e| anyhow::anyhow!("cannot read {}: {}", path.display(), e))?;
        let tx = client.transaction().await?;
        let start = std::time::Instant::now();
        if !sql.trim().is_empty() {
            tx.batch_execute(&d.format_sql(&sql)).await.map_err(|e| {
                anyhow::anyhow!(
                    "rollback {} failed: {} (stopped here: this migration was rolled back, \
                     earlier ones in this run stay rolled back, later ones were not attempted)",
                    entry.rollback_file,
                    describe_pg_error(&e)
                )
            })?;
        }
        tx.execute(
            &d.format_sql("DELETE FROM schema_migrations WHERE version = $1"),
            &[&entry.version],
        )
        .await?;
        tx.commit().await?;
        let ms = start.elapsed().as_millis();
        tracing::info!(
            target: "migrate",
            "rolled back {} via {} ({} ms)",
            entry.version,
            entry.rollback_file,
            ms
        );
        report.rolled_back.push(entry.rollback_file.clone());
    }

    Ok(report)
}

/// 读取当前已应用的迁移版本列表（按 applied_at 升序），用于诊断与测试。
pub async fn applied_versions(pool: &Pool) -> anyhow::Result<Vec<String>> {
    let client = pool.get().await?;
    let rows = client
        .query(
            "SELECT version FROM schema_migrations ORDER BY applied_at ASC",
            &[],
        )
        .await?;
    Ok(rows.into_iter().map(|r| r.get::<_, String>(0)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    // ──────────────────────────────────────────────────────────────────────
    // 校验和漂移分支的**非 DB** 单测：下面的 PG 用例依赖 DATABASE_URL，
    // 无库时只能 SKIP；这条分支（已应用迁移被改动）是启动安全的关键路径，
    // 必须有不需要数据库也能变红的覆盖。
    // ──────────────────────────────────────────────────────────────────────
    #[test]
    fn checksum_drift_fails_loud_by_default_and_needs_explicit_escape() {
        let stored = "AAAASTOREDCHECKSUMAAAAAAAAAAAAAAAAAAAAAAAAA=";
        let current = "BBBBCURRENTCHECKSUMBBBBBBBBBBBBBBBBBBBBBBBBB=";

        // 一致 → 正常幂等跳过。
        assert_eq!(
            checksum_drift_action("001_x.sql", stored, stored, false),
            ChecksumDriftAction::SkipUnchanged
        );
        assert_eq!(
            checksum_drift_action("001_x.sql", stored, stored, true),
            ChecksumDriftAction::SkipUnchanged,
            "一致时逃生口不应改变行为"
        );

        // 漂移 + 默认 → 必须失败，且错误里给出可操作的修复步骤。
        match checksum_drift_action("001_x.sql", stored, current, false) {
            ChecksumDriftAction::Fail { message } => {
                for needle in [
                    "001_x.sql",
                    stored,
                    current,
                    "git checkout",
                    "UPDATE schema_migrations",
                    "MIGRATIONS_ALLOW_CHECKSUM_DRIFT=1",
                ] {
                    assert!(
                        message.contains(needle),
                        "修复信息缺少 {needle:?}，实际: {message}"
                    );
                }
            }
            other => panic!("默认必须失败而不是改库继续，实际: {other:?}"),
        }

        // 只有显式开启才允许改库继续。
        assert_eq!(
            checksum_drift_action("001_x.sql", stored, current, true),
            ChecksumDriftAction::AllowAndUpdate
        );

        // 逃生口默认关闭：未设置 / 假值都不算开启。
        assert!(!parse_allow_checksum_drift(None));
        assert!(!parse_allow_checksum_drift(Some("")));
        assert!(!parse_allow_checksum_drift(Some("0")));
        assert!(!parse_allow_checksum_drift(Some("false")));
        assert!(parse_allow_checksum_drift(Some("1")));
        assert!(parse_allow_checksum_drift(Some("true")));
        assert!(parse_allow_checksum_drift(Some(" yes ")));
    }

    // ──────────────────────────────────────────────────────────────────────
    // 回滚规划的非 DB 单测：目标解析与正/回滚配对必须在执行任何 SQL 前完成。
    // ──────────────────────────────────────────────────────────────────────
    fn v(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn rollback_plan_validates_target_and_pairing_before_execution() {
        let forward = v(&["001_a.sql", "002_b.sql", "003_c.sql"]);
        let rollback = v(&[
            "001_a_rollback.sql",
            "002_b_rollback.sql",
            "003_c_rollback.sql",
        ]);
        let applied = v(&["001_a.sql", "002_b.sql", "003_c.sql"]);

        // 目标 001：逆序回滚 003、002，保留 001。
        let plan = plan_rollback(&applied, &forward, &rollback, "001").expect("plan");
        assert_eq!(plan.keep.as_deref(), Some("001_a.sql"));
        assert_eq!(
            plan.entries
                .iter()
                .map(|e| e.rollback_file.as_str())
                .collect::<Vec<_>>(),
            vec!["003_c_rollback.sql", "002_b_rollback.sql"]
        );

        // 精确文件名同样可用。
        let plan = plan_rollback(&applied, &forward, &rollback, "002_b.sql").expect("exact");
        assert_eq!(plan.entries.len(), 1);

        // 目标 0：全部回滚。
        let plan = plan_rollback(&applied, &forward, &rollback, "0").expect("all");
        assert_eq!(plan.keep, None);
        assert_eq!(plan.entries.len(), 3);

        // 未应用的目标：直接失败。
        let err = plan_rollback(&applied, &forward, &rollback, "099").expect_err("unknown target");
        assert!(format!("{err}").contains("not applied"), "{err}");

        // 空库 + 目标 0 是合法的 no-op；空库 + 具体目标则失败。
        assert!(
            plan_rollback(&[], &forward, &rollback, "0")
                .expect("empty no-op")
                .entries
                .is_empty()
        );
        assert!(plan_rollback(&[], &forward, &rollback, "001").is_err());
    }

    #[test]
    fn rollback_plan_resolves_duplicate_number_groups_and_refuses_unpaired() {
        let forward = v(&["006_a.sql", "006_b.sql", "007_a.sql", "008_a.sql"]);
        let rollback = v(&[
            "006_a_rollback.sql",
            "006_b_rollback.sql",
            "007_a_rollback.sql",
            "008_a_rollback.sql",
        ]);
        // 乱序传入：规划器必须先排序。
        let applied = v(&["008_a.sql", "006_b.sql", "007_a.sql", "006_a.sql"]);

        // 同号组（006 两个文件）解析到组内最后一条：要么全保留，要么全回滚。
        let plan = plan_rollback(&applied, &forward, &rollback, "006").expect("group");
        assert_eq!(
            plan.keep.as_deref(),
            Some("006_b.sql"),
            "同号组应解析到组内最后一条"
        );
        assert_eq!(
            plan.entries
                .iter()
                .map(|e| e.version.as_str())
                .collect::<Vec<_>>(),
            vec!["008_a.sql", "007_a.sql"]
        );

        // 缺回滚文件：必须在执行前失败并点名。
        let rollback_missing = v(&[
            "006_a_rollback.sql",
            "006_b_rollback.sql",
            "007_a_rollback.sql",
        ]);
        let err =
            plan_rollback(&applied, &forward, &rollback_missing, "006").expect_err("unpaired");
        let msg = format!("{err}");
        assert!(msg.contains("008_a_rollback.sql"), "{msg}");
        assert!(msg.contains("missing"), "{msg}");

        // 已应用但磁盘上没有正向文件（历史污染）：同样拒绝。
        let forward_missing = v(&["006_a.sql", "006_b.sql", "007_a.sql"]);
        let err = plan_rollback(&applied, &forward_missing, &rollback, "006")
            .expect_err("orphan applied");
        assert!(format!("{err}").contains("008_a.sql"), "{err}");
    }

    #[test]
    fn rollback_target_prefix_does_not_match_unrelated_number_groups() {
        let forward = v(&["006_a.sql", "060_a.sql"]);
        let rollback = v(&["006_a_rollback.sql", "060_a_rollback.sql"]);
        let applied = v(&["006_a.sql", "060_a.sql"]);
        // "06" 不补下划线时会被误当成 060 组的前缀；补 "_" 后必须匹配不到。
        let err =
            plan_rollback(&applied, &forward, &rollback, "06").expect_err("06 is not a group");
        assert!(format!("{err}").contains("not applied"), "{err}");
    }

    // ──────────────────────────────────────────────────────────────────────
    // 迁移运行器此前**覆盖率 0%**（116 行）。它是启动路径上唯一会改数据库结构的
    // 组件，而且失败方式极其安静：一条迁移写错 → 启动失败；顺序错 → 后续迁移
    // 全红；幂等坏 → 每次重启都重放一遍。
    //
    // 这里用真实的 PG（`testing::test_pool()`，读 `DATABASE_URL`）跑完整链路。
    // 两条用例合并成一个 `#[tokio::test]`：`MIGRATIONS_DIR` 是进程级环境变量，
    // 拆成并行用例会互相干扰。
    // ──────────────────────────────────────────────────────────────────────

    const MIGRATIONS_DIR_KEY: &str = "MIGRATIONS_DIR";

    #[tokio::test]
    #[allow(clippy::await_holding_lock)] // ENV_LOCK 必须覆盖整段异步迁移，串行化环境变量
    async fn migrations_are_ordered_idempotent_and_fail_loud_on_missing_dir() {
        // 无数据库时 SKIP（与 O1 并发用例一致）：DB 用例没跑 ≠ 通过，
        // 校验和漂移分支另有不依赖 DB 的单测覆盖。
        if !crate::testing::is_db_available().await {
            eprintln!("SKIP: no database available");
            return;
        }
        // 与其它改环境变量的测试串行：`run_migrations` 内部会调 `dialect()`，
        // 而那个全局 OnceLock 只能初始化一次。若此刻别的测试正把 `DB_DIALECT`
        // 设成 mysql，这批 PG 迁移会被改写成 MySQL 语法执行，
        // 报 `syntax error at end of input`（实测踩过）。
        let _env_guard = crate::testing::ENV_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());

        let pool = crate::testing::test_pool();

        // 迁移只在 postgres 方言下才有意义（其它方言会把 SQL 重写掉）。
        // 环境里真的配了别的方言时直接跳过，而不是给出一个假的失败。
        if dialect().name() != "postgres" {
            eprintln!("skip: 当前方言是 {}，PG 迁移用例不适用", dialect().name());
            return;
        }

        // ① 从当前库状态跑一遍：全量应用（或全量跳过，取决于库是否已迁移过）
        let first = run_migrations(&pool).await.expect("first migration run");
        assert!(
            first.total() > 0,
            "迁移目录里必须至少有一条正向迁移（rollback 不计）"
        );
        assert!(
            first.applied.iter().all(|f| f.ends_with(".sql")),
            "报告里记的是文件名"
        );
        assert!(
            first.applied.iter().all(|f| !f.contains("rollback")),
            "rollback 迁移不得被自动应用"
        );

        // ② 再跑一遍：必须全部跳过（幂等）。重放的后果是重复建表/重复插种子，
        //    在容器化部署里表现为「重启一次就失败一次」。
        let second = run_migrations(&pool).await.expect("second migration run");
        assert!(
            second.applied.is_empty(),
            "第二次运行不应再应用任何迁移，实际: {:?}",
            second.applied
        );
        assert_eq!(
            second.skipped.len(),
            first.total(),
            "第二次应把第一次的全部记为 skipped"
        );

        // ③ 追踪表必须与实际应用数一致，且版本号唯一（主键保证，这里做行为级校验）
        let versions = applied_versions(&pool).await.expect("applied_versions");
        assert_eq!(versions.len(), first.total());
        let mut unique = versions.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(
            unique.len(),
            versions.len(),
            "schema_migrations 出现重复版本"
        );

        // ④ 目录不存在时必须**报错**而不是「0 条迁移、静默成功」。
        //    静默成功的后果是：部署时漏拷 migrations/，服务照常启动，
        //    然后在第一次查询时炸在缺表上——现场完全看不出根因。
        let saved = std::env::var(MIGRATIONS_DIR_KEY).ok();
        unsafe {
            std::env::set_var(MIGRATIONS_DIR_KEY, "definitely-not-a-real-dir-oa4rust");
        }
        let err = run_migrations(&pool)
            .await
            .expect_err("missing dir must fail");
        let msg = format!("{err}");
        assert!(
            msg.contains("migrations directory not found"),
            "错误信息应点明目录缺失，实际: {msg}"
        );
        match saved {
            Some(v) => unsafe { std::env::set_var(MIGRATIONS_DIR_KEY, v) },
            None => unsafe { std::env::remove_var(MIGRATIONS_DIR_KEY) },
        }

        // ⑤ 校验和漂移（fail-loud）：已应用且文件被改（存储 checksum 与文件
        //    不一致）时，默认必须**报错拒绝启动**并给出修复步骤，不得静默改写
        //    存储 checksum 继续（那会把「迁移历史被篡改」藏起来）；只有显式
        //    MIGRATIONS_ALLOW_CHECKSUM_DRIFT=1 才允许大声告警后更新并跳过重放。
        let target = second.skipped.first().expect("第二次应全部 skip").clone();
        let bad_checksum = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";
        {
            let c = pool.get().await.expect("获取 client");
            c.execute(
                &dialect()
                    .format_sql("UPDATE schema_migrations SET checksum = $1 WHERE version = $2"),
                &[&bad_checksum, &target],
            )
            .await
            .expect("把存储 checksum 改成错误值");
        }
        let drift_err = run_migrations(&pool)
            .await
            .expect_err("默认必须因校验和漂移而失败");
        let drift_msg = format!("{drift_err}");
        assert!(
            drift_msg.contains(&target),
            "错误应点名迁移，实际: {drift_msg}"
        );
        assert!(
            drift_msg.contains("git checkout"),
            "错误应给出修复步骤，实际: {drift_msg}"
        );
        assert!(
            drift_msg.contains("MIGRATIONS_ALLOW_CHECKSUM_DRIFT=1"),
            "错误应说明显式逃生口，实际: {drift_msg}"
        );
        {
            let c = pool.get().await.expect("获取 client");
            let stored: Option<String> = c
                .query_opt(
                    &dialect()
                        .format_sql("SELECT checksum FROM schema_migrations WHERE version = $1"),
                    &[&target],
                )
                .await
                .expect("查询 checksum")
                .map(|r| r.get(0));
            assert_eq!(
                stored.as_deref(),
                Some(bad_checksum),
                "默认失败时不得静默改掉存储 checksum"
            );
        }

        // 显式逃生口：大声告警后更新存储 checksum，但绝不重放迁移。
        let saved_escape = std::env::var(ALLOW_CHECKSUM_DRIFT_ENV).ok();
        unsafe { std::env::set_var(ALLOW_CHECKSUM_DRIFT_ENV, "1") };
        let third = run_migrations(&pool).await;
        match saved_escape {
            Some(v) => unsafe { std::env::set_var(ALLOW_CHECKSUM_DRIFT_ENV, v) },
            None => unsafe { std::env::remove_var(ALLOW_CHECKSUM_DRIFT_ENV) },
        }
        let third = third.expect("显式逃生口应允许继续");
        assert!(
            third.applied.iter().all(|f| f != &target),
            "校验和变更后不应重放迁移 {target}"
        );
        assert!(
            third.skipped.contains(&target),
            "逃生口下应记为 skipped（仅更新 checksum）"
        );
        {
            let c = pool.get().await.expect("获取 client");
            let stored: Option<String> = c
                .query_opt(
                    &dialect()
                        .format_sql("SELECT checksum FROM schema_migrations WHERE version = $1"),
                    &[&target],
                )
                .await
                .expect("查询 checksum")
                .map(|r| r.get(0));
            assert_ne!(
                stored.as_deref(),
                Some(bad_checksum),
                "逃生口下 checksum 应被更新回文件实际值"
            );
        }

        // ⑥ 空迁移分支（第八轮补）：SQL 为空（如占位/注释-only 文件）时，仍必须
        // 落版本记录并记为 applied，但不能执行任何 SQL（无建表副作用）。
        let empty_dir =
            std::env::temp_dir().join(format!("oa4rust_empty_migrations_{}", std::process::id()));
        std::fs::create_dir_all(&empty_dir).expect("创建临时迁移目录");
        std::fs::write(empty_dir.join("000_empty.sql"), "").expect("写入空迁移");
        let saved2 = std::env::var(MIGRATIONS_DIR_KEY).ok();
        unsafe {
            std::env::set_var(MIGRATIONS_DIR_KEY, empty_dir.to_str().expect("UTF-8 路径"));
        }
        let fourth = run_migrations(&pool)
            .await
            .expect("empty migration must run");
        assert_eq!(
            fourth.applied,
            vec!["000_empty.sql".to_string()],
            "空迁移应记为 applied"
        );
        assert!(fourth.skipped.is_empty(), "首次运行无 skip");
        match saved2 {
            Some(v) => unsafe { std::env::set_var(MIGRATIONS_DIR_KEY, v) },
            None => unsafe { std::env::remove_var(MIGRATIONS_DIR_KEY) },
        }
        {
            let c = pool.get().await.expect("获取 client");
            c.execute(
                &dialect().format_sql("DELETE FROM schema_migrations WHERE version = $1"),
                &[&"000_empty.sql"],
            )
            .await
            .expect("清理测试版本记录");
        }
        std::fs::remove_dir_all(&empty_dir).ok();

        // ⑦ read_dir 失败分支（第十六轮补）：MIGRATIONS_DIR 指向一个**文件**而
        // 非目录时，`std::fs::read_dir` 必须报错（"cannot read …"），不能把
        // 文件路径当成空目录静默返回 0 条迁移——部署漏拷 migrations/ 时若
        // 恰好有同名文件占位，静默成功会拖到启动后第一次查询才炸。
        let file_path = std::env::temp_dir().join(format!(
            "oa4rust_migrations_file_{}.sql",
            std::process::id()
        ));
        std::fs::write(&file_path, "not a directory").expect("写临时文件");
        let saved3 = std::env::var(MIGRATIONS_DIR_KEY).ok();
        unsafe {
            std::env::set_var(MIGRATIONS_DIR_KEY, file_path.to_str().expect("UTF-8 路径"));
        }
        let err5 = run_migrations(&pool)
            .await
            .expect_err("迁移目录是文件时必须报错");
        let msg5 = format!("{err5}");
        assert!(
            msg5.contains("cannot read"),
            "应点明无法读取迁移目录，实际: {msg5}"
        );
        match saved3 {
            Some(v) => unsafe { std::env::set_var(MIGRATIONS_DIR_KEY, v) },
            None => unsafe { std::env::remove_var(MIGRATIONS_DIR_KEY) },
        }
        std::fs::remove_file(&file_path).ok();

        // ⑧ 坏迁移 SQL 必须 loud 失败（第二十轮补）：迁移文件内容非法时，
        // 事务内执行必须报错并点名文件——不能静默跳过（否则坏迁移在部署里
        // 被当作已应用，启动照常、首次查询才炸）。
        //
        // ⚠️ R17：错误里必须带**真实的库错误**（SQLSTATE + message），
        // 不能只是 `tokio_postgres::Error` 的 Display 输出 "db error" ——
        // 后者让运维无法判断是语法错、缺列还是权限问题（实测库结构漂移时
        // 019 只报 "db error"，得手工把 SQL 贴进 psql 才看出缺 `person_unique`）。
        let bad_dir =
            std::env::temp_dir().join(format!("oa4rust_bad_migration_{}", std::process::id()));
        std::fs::create_dir_all(&bad_dir).expect("创建临时迁移目录");
        std::fs::write(bad_dir.join("001_bad.sql"), "THIS IS NOT SQL;").expect("写坏迁移");
        let saved5 = std::env::var(MIGRATIONS_DIR_KEY).ok();
        unsafe {
            std::env::set_var(MIGRATIONS_DIR_KEY, bad_dir.to_str().expect("UTF-8 路径"));
        }
        let err7 = run_migrations(&pool).await.expect_err("坏迁移必须失败");
        let msg7 = format!("{err7}");
        assert!(
            msg7.contains("001_bad.sql"),
            "错误信息应点名坏迁移文件，实际: {msg7}"
        );
        assert!(
            msg7.contains("42601"),
            "错误信息应带 SQLSTATE（语法错 42601），实际: {msg7}"
        );
        assert!(
            msg7.contains("syntax error"),
            "错误信息应带服务端 message，实际: {msg7}"
        );
        assert!(
            !msg7.contains("failed: db error"),
            "不得退化成不透明的 \"db error\"，实际: {msg7}"
        );
        match saved5 {
            Some(v) => unsafe { std::env::set_var(MIGRATIONS_DIR_KEY, v) },
            None => unsafe { std::env::remove_var(MIGRATIONS_DIR_KEY) },
        }
        std::fs::remove_dir_all(&bad_dir).ok();
    }

    // ──────────────────────────────────────────────────────────────────────
    // O1 探针/回归：多实例并发迁移必须串行。
    //
    // 场景：滚动重启/多副本部署时两个实例同时启动，都会执行 run_migrations。
    // DDL 与种子都写成幂等（IF NOT EXISTS / ON CONFLICT DO NOTHING），但每条
    // 迁移收尾的 `INSERT INTO schema_migrations` 不幂等：两个运行者看到同一条
    // 版本未应用，先后 INSERT 同一 version → 后到者主键冲突（SQLSTATE 23505），
    // 整个迁移事务回滚，该实例启动失败。
    // ──────────────────────────────────────────────────────────────────────

    /// 用 DATABASE_URL 的凭据连到指定库名（scratch 库专用）。
    fn pool_to_db(dbname: &str) -> Pool {
        let raw = std::env::var("DATABASE_URL")
            .unwrap_or_else(|_| "postgres://oa4rust:password@localhost:5432/oa4rust".to_string());
        let url = url::Url::parse(&raw).expect("invalid DATABASE_URL");
        let mut cfg = deadpool_postgres::tokio_postgres::Config::new();
        cfg.host(url.host_str().unwrap_or("localhost"))
            .port(url.port().unwrap_or(5432))
            .user(url.username())
            .password(url.password().unwrap_or(""))
            .dbname(dbname);
        let mgr = deadpool_postgres::Manager::new(cfg, deadpool_postgres::tokio_postgres::NoTls);
        Pool::builder(mgr).max_size(2).build().unwrap()
    }

    /// 重建 scratch 库（存在则强删重建），返回库名。
    async fn fresh_scratch_db(dbname: &str) -> String {
        let admin = pool_to_db("postgres");
        let client = admin.get().await.expect("admin 连接");
        client
            .execute(
                &format!("DROP DATABASE IF EXISTS {dbname} WITH (FORCE)"),
                &[],
            )
            .await
            .expect("drop scratch db");
        client
            .execute(&format!("CREATE DATABASE {dbname}"), &[])
            .await
            .expect("create scratch db");
        dbname.to_string()
    }

    async fn drop_scratch_db(dbname: &str) {
        let admin = pool_to_db("postgres");
        if let Ok(client) = admin.get().await {
            client
                .execute(
                    &format!("DROP DATABASE IF EXISTS {dbname} WITH (FORCE)"),
                    &[],
                )
                .await
                .ok();
        }
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)] // MIGRATIONS_DIR 是进程级变量，须串行化
    async fn concurrent_migration_runs_are_serialized() {
        if !crate::testing::is_db_available().await {
            eprintln!("SKIP: no database available");
            return;
        }
        let _env_guard = crate::testing::ENV_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if dialect().name() != "postgres" {
            eprintln!("skip: 当前方言非 postgres");
            return;
        }

        let dbname = fresh_scratch_db("oa_par_mig_o1").await;

        // 临时迁移目录：pg_sleep 拉宽竞态窗口，保证两个运行者必然重叠。
        let dir = std::env::temp_dir().join(format!("oa_par_mig_o1_{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("创建临时迁移目录");
        std::fs::write(dir.join("001_sleep.sql"), "SELECT pg_sleep(0.5);").unwrap();
        std::fs::write(
            dir.join("002_table.sql"),
            "CREATE TABLE o1_probe_t (id int);",
        )
        .unwrap();
        std::fs::write(
            dir.join("003_seed.sql"),
            "INSERT INTO o1_probe_t VALUES (1);",
        )
        .unwrap();

        let saved = std::env::var(MIGRATIONS_DIR_KEY).ok();
        unsafe {
            std::env::set_var(MIGRATIONS_DIR_KEY, dir.to_str().expect("UTF-8 路径"));
        }

        let pool_a = pool_to_db(&dbname);
        let pool_b = pool_to_db(&dbname);
        let (ra, rb) = tokio::join!(run_migrations(&pool_a), run_migrations(&pool_b));

        match saved {
            Some(v) => unsafe { std::env::set_var(MIGRATIONS_DIR_KEY, v) },
            None => unsafe { std::env::remove_var(MIGRATIONS_DIR_KEY) },
        }

        let ok_a = ra
            .as_ref()
            .map(|r| r.applied.len())
            .map_err(|e| e.to_string());
        let ok_b = rb
            .as_ref()
            .map(|r| r.applied.len())
            .map_err(|e| e.to_string());
        eprintln!("runner A: {ok_a:?}; runner B: {ok_b:?}");

        // 两个实例都必须启动成功；全部迁移恰好被应用一次。
        assert!(ra.is_ok(), "实例 A 迁移失败: {:?}", ra.err());
        assert!(rb.is_ok(), "实例 B 迁移失败: {:?}", rb.err());
        let total_applied = ra.unwrap().applied.len() + rb.unwrap().applied.len();
        assert_eq!(total_applied, 3, "3 条迁移必须恰好被应用一次（两实例合计）");

        // 库内状态自证：3 条版本记录、表存在且只有 1 行种子。
        let client = pool_a.get().await.unwrap();
        let versions: i64 = client
            .query_one("SELECT count(*) FROM schema_migrations", &[])
            .await
            .unwrap()
            .get(0);
        assert_eq!(versions, 3);
        let rows: i64 = client
            .query_one("SELECT count(*) FROM o1_probe_t", &[])
            .await
            .unwrap()
            .get(0);
        assert_eq!(rows, 1, "种子迁移必须恰好执行一次");

        std::fs::remove_dir_all(&dir).ok();
        drop_scratch_db(&dbname).await;
    }

    // ──────────────────────────────────────────────────────────────────────
    // 回滚演练：正向 → 回滚到目标 → 正向重放 → schema 全量对账。
    //
    // 需要真实 PG（DATABASE_URL）；无库时 SKIP（不算通过）。用 scratch 库，
    // 不碰 DATABASE_URL 指向的库本身。目标选在 107（只有正向文件）之后：
    // 回滚 108 及以后的全部版本，覆盖 111/112（scripts/schema_diff.py 对账的
    // 那两批列），并保证每条待回滚迁移都真的执行过 `*_rollback.sql`。
    // 设置 OA_REHEARSAL_KEEP_DB=1 时保留 scratch 库，供外部 schema_diff.py 对账。
    // ──────────────────────────────────────────────────────────────────────

    /// 全量 schema 指纹：列、索引、约束、视图、序列各一行文本，排序后返回。
    /// 回滚+重放后必须逐行相等——比只查 111/112 两列更强。
    async fn schema_fingerprint(pool: &Pool) -> Vec<String> {
        let c = pool.get().await.expect("fingerprint connection");
        let mut out = Vec::new();
        let cols = c
            .query(
                "SELECT table_name || '.' || column_name || ' ' || data_type || \
                 ' null=' || is_nullable || ' default=' || coalesce(column_default, '-') \
                 FROM information_schema.columns WHERE table_schema = 'public'",
                &[],
            )
            .await
            .expect("fingerprint columns");
        out.extend(
            cols.into_iter()
                .map(|r| format!("column {}", r.get::<_, String>(0))),
        );
        let idx = c
            .query(
                "SELECT indexname || ': ' || indexdef FROM pg_indexes WHERE schemaname = 'public'",
                &[],
            )
            .await
            .expect("fingerprint indexes");
        out.extend(
            idx.into_iter()
                .map(|r| format!("index {}", r.get::<_, String>(0))),
        );
        let cons = c
            .query(
                "SELECT conname || ': ' || pg_get_constraintdef(oid) FROM pg_constraint \
                 WHERE connamespace = 'public'::regnamespace",
                &[],
            )
            .await
            .expect("fingerprint constraints");
        out.extend(
            cons.into_iter()
                .map(|r| format!("constraint {}", r.get::<_, String>(0))),
        );
        let views = c
            .query(
                "SELECT viewname || ': ' || definition FROM pg_views WHERE schemaname = 'public'",
                &[],
            )
            .await
            .expect("fingerprint views");
        out.extend(
            views
                .into_iter()
                .map(|r| format!("view {}", r.get::<_, String>(0))),
        );
        let seqs = c
            .query(
                "SELECT sequence_name FROM information_schema.sequences \
                 WHERE sequence_schema = 'public'",
                &[],
            )
            .await
            .expect("fingerprint sequences");
        out.extend(
            seqs.into_iter()
                .map(|r| format!("sequence {}", r.get::<_, String>(0))),
        );
        out.sort();
        out
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)] // ENV_LOCK 覆盖整段异步迁移，串行化 MIGRATIONS_DIR
    async fn rollback_to_target_then_replay_restores_schema() {
        if !crate::testing::is_db_available().await {
            eprintln!("SKIP: no database available");
            return;
        }
        let _env_guard = crate::testing::ENV_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if dialect().name() != "postgres" {
            eprintln!("skip: 当前方言非 postgres");
            return;
        }

        let dbname = fresh_scratch_db("oa_rollback_rehearsal").await;
        let pool = pool_to_db(&dbname);

        // ① 正向到最新，记录版本集合与 schema 指纹。
        let first = run_migrations(&pool).await.expect("forward migrations");
        let applied_all = applied_versions(&pool).await.expect("applied versions");
        assert_eq!(applied_all.len(), first.total());
        let before = schema_fingerprint(&pool).await;

        let target = applied_all
            .iter()
            .find(|v| v.starts_with("107_"))
            .expect("107 必须已应用")
            .clone();
        let keep_idx = applied_all
            .iter()
            .position(|v| v == &target)
            .expect("target position");
        let expected_rollbacks = applied_all.len() - keep_idx - 1;
        assert!(
            expected_rollbacks >= 12,
            "演练应覆盖足够多的回滚，实际 {expected_rollbacks}"
        );

        // ② dry-run：只列计划，不动库。
        let dry = rollback_migrations(&pool, &target, false)
            .await
            .expect("dry-run");
        assert!(dry.dry_run);
        assert_eq!(dry.keep.as_deref(), Some(target.as_str()));
        assert_eq!(dry.planned.len(), expected_rollbacks);
        assert!(dry.rolled_back.is_empty());
        eprintln!(
            "rollback plan to {target} ({} entries, newest first): {:?}",
            dry.planned.len(),
            dry.planned
        );
        // 逆序：第一条必须是最大版本。
        assert_eq!(
            dry.planned.first(),
            Some(&format!(
                "{}_rollback.sql",
                applied_all
                    .last()
                    .expect("non-empty")
                    .strip_suffix(".sql")
                    .expect("version ends with .sql")
            )),
            "回滚必须从最新版本开始"
        );
        assert_eq!(
            applied_versions(&pool).await.unwrap().len(),
            applied_all.len(),
            "dry-run 不得改库"
        );

        // ③ 未应用的目标：必须在执行前失败，且库不变。
        let err = rollback_migrations(&pool, "000_not_applied.sql", true)
            .await
            .expect_err("unknown target must fail");
        assert!(format!("{err}").contains("not applied"), "{err}");
        assert_eq!(
            applied_versions(&pool).await.unwrap().len(),
            applied_all.len()
        );

        // ④ 真正回滚：逐条逆序执行并删除版本记录。
        let real = rollback_migrations(&pool, &target, true)
            .await
            .expect("rollback apply");
        assert!(!real.dry_run);
        assert_eq!(real.rolled_back, real.planned);
        assert_eq!(real.rolled_back.len(), expected_rollbacks);
        let kept = applied_versions(&pool).await.unwrap();
        assert_eq!(kept.len(), keep_idx + 1);
        assert_eq!(kept.last(), Some(&target));

        // ⑤ 重放：被回滚的版本必须原样重新应用，最终版本集合与最初一致。
        let replay = run_migrations(&pool).await.expect("replay");
        let mut replayed = replay.applied.clone();
        replayed.sort();
        let mut expected: Vec<String> = applied_all[keep_idx + 1..].to_vec();
        expected.sort();
        assert_eq!(replayed, expected, "重放集合必须等于被回滚的版本集合");
        assert_eq!(replay.skipped.len(), keep_idx + 1);
        let mut after_versions = applied_versions(&pool).await.unwrap();
        after_versions.sort();
        let mut sorted_all = applied_all.clone();
        sorted_all.sort();
        assert_eq!(after_versions, sorted_all, "重放后版本集合必须与最初一致");

        // ⑥ schema 对账：列/索引/约束/视图/序列指纹必须与最初逐行相等。
        let after = schema_fingerprint(&pool).await;
        let only_before: Vec<&String> = before.iter().filter(|x| !after.contains(x)).collect();
        let only_after: Vec<&String> = after.iter().filter(|x| !before.contains(x)).collect();
        assert!(
            only_before.is_empty() && only_after.is_empty(),
            "回滚+重放后 schema 与最初不一致:\n  仅回滚前有: {only_before:#?}\n  仅重放后有: {only_after:#?}"
        );

        if std::env::var("OA_REHEARSAL_KEEP_DB").is_ok() {
            eprintln!("kept scratch db {dbname} for external schema_diff.py verification");
        } else {
            drop_scratch_db(&dbname).await;
        }
    }
}
