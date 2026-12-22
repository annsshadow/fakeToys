// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

// ──────────────────────────────────────────────────────────────────────────────
// storage — Blob 存储后端抽象（plan002 U6a/U6b）
//
// 提供 `BlobStorage` trait 与两个实现：
//   - `DbBlobStorage`：no-op 占位。现状（=行为基线）是 FILE_FILE.content 以
//     base64 TEXT 存于 DB 行内，由 file_assemble_control 的 SQL 直接读写，
//     内容与文件元数据行耦合在同一条 INSERT/SELECT 里，无法在不改动该 crate
//     的前提下拆出独立的 put/get/delete（put 需要补齐 name/person 等 NOT NULL
//     元数据列，且 content 为 base64 编码、与 bytes 不对称）。因此 DB 后端下
//     存储层无职责：put/delete 返回 Ok(())（保持兼容、不产生副作用），
//     get 显式返回 Err（fail loud：内容仍在 FILE_FILE.content 行内，
//     由现有代码路径直读，storage 层拿不到也不应伪造数据）。
//     file_assemble_control 迁移到本抽象时再实现真实语义。
//   - `FsBlobStorage`：写 `<root>/<key>` 文件，自动创建父目录；key 中的 `/`
//     作为路径分隔符，拒绝 `..` 等穿越组件。
//
// 工厂 `storage_from_env()`：STORAGE_BACKEND=fs|db（默认 db）；
// fs 时 STORAGE_ROOT 指定根目录（缺失视为启动期配置错误，panic 尽早暴露）。
// ──────────────────────────────────────────────────────────────────────────────

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use async_trait::async_trait;

/// Blob 存储后端：以不透明的 `key` 存取字节内容。
#[async_trait]
pub trait BlobStorage: Send + Sync {
    async fn put(&self, key: &str, bytes: &[u8]) -> Result<(), String>;
    async fn get(&self, key: &str) -> Result<Vec<u8>, String>;
    async fn delete(&self, key: &str) -> Result<(), String>;
}

/// DB 后端占位实现，语义见模块级文档注释。
#[derive(Clone, Copy, Debug, Default)]
pub struct DbBlobStorage;

#[async_trait]
impl BlobStorage for DbBlobStorage {
    async fn put(&self, _key: &str, _bytes: &[u8]) -> Result<(), String> {
        Ok(())
    }

    async fn get(&self, _key: &str) -> Result<Vec<u8>, String> {
        Err(
            "DbBlobStorage is a placeholder: blobs live in FILE_FILE.content rows \
             and are read directly by file_assemble_control; not yet routed through BlobStorage"
                .to_string(),
        )
    }

    async fn delete(&self, _key: &str) -> Result<(), String> {
        Ok(())
    }
}

/// 本地文件系统后端：`<root>/<key>`。
#[derive(Clone, Debug)]
pub struct FsBlobStorage {
    root: PathBuf,
}

/// 同目录并发写的临时文件序号（配合进程 id 保证互不冲突）。
static BLOB_TMP_SEQ: AtomicU64 = AtomicU64::new(0);

impl FsBlobStorage {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// 将 key 解析为 root 下的安全路径；拒绝绝对 key 与 `..` 组件以防目录穿越。
    /// 注意：这里只做**词法**校验，符号链接/竞态由 `ensure_within_root` 在真实打开路径上兜底。
    fn resolve(&self, key: &str) -> Result<PathBuf, String> {
        if key.is_empty() {
            return Err("empty blob key".to_string());
        }
        let rel = Path::new(key);
        if rel.is_absolute() || key.starts_with('/') || key.starts_with('\\') || key.contains(':') {
            return Err(format!("invalid blob key: {key:?}"));
        }
        for comp in rel.components() {
            match comp {
                std::path::Component::ParentDir | std::path::Component::CurDir => {
                    return Err(format!("invalid blob key component in {key:?}"));
                }
                std::path::Component::Normal(part) => {
                    let name = part.to_string_lossy();
                    // Windows 语义：尾点/尾空格会被文件系统规范化（写 `a.` 实际落 `a`），
                    // 设备名（CON/NUL/COM1…）会打开设备而不是普通文件。
                    if name.trim_end_matches(['.', ' ']) != name {
                        return Err(format!(
                            "invalid blob key segment (trailing dot/space) in {key:?}"
                        ));
                    }
                    let stem = name.split('.').next().unwrap_or("").to_ascii_uppercase();
                    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
                        || (stem.len() == 4
                            && (stem.starts_with("COM") || stem.starts_with("LPT"))
                            && stem.as_bytes()[3].is_ascii_digit());
                    if reserved {
                        return Err(format!("reserved device name in blob key: {key:?}"));
                    }
                    if name
                        .chars()
                        .any(|c| matches!(c, '<' | '>' | '"' | '|' | '?' | '*') || c.is_control())
                    {
                        return Err(format!("invalid character in blob key: {key:?}"));
                    }
                }
                _ => return Err(format!("invalid blob key component in {key:?}")),
            }
        }
        Ok(self.root.join(rel))
    }

    /// unix openat 路径用的相对 key（即 `root.join(rel)` 的逆）；只做词法切分。
    #[cfg(unix)]
    fn resolve_rel(&self, key: &str) -> Result<PathBuf, String> {
        let path = self.resolve(key)?;
        path.strip_prefix(&self.root)
            .map(Path::to_path_buf)
            .map_err(|_| format!("invalid blob key: {key:?}"))
    }

    /// root 的真实绝对路径（已建目录）：canonicalize 消除 root 自身的 symlink/`..`，
    /// 后续的包含判定才有意义。仅 Windows 保底路径使用；unix 走 openat 逐段打开。
    #[cfg(not(unix))]
    fn canonical_root(&self) -> Result<PathBuf, String> {
        std::fs::create_dir_all(&self.root)
            .map_err(|e| format!("create storage root {:?}: {e}", self.root))?;
        std::fs::canonicalize(&self.root)
            .map_err(|e| format!("resolve storage root {:?}: {e}", self.root))
    }

    /// 只读操作：root 不存在时返回 None（不因读取而建目录）。
    #[cfg(not(unix))]
    fn canonical_root_existing(&self) -> Result<Option<PathBuf>, String> {
        match std::fs::canonicalize(&self.root) {
            Ok(p) => Ok(Some(p)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(format!("resolve storage root {:?}: {e}", self.root)),
        }
    }

    /// 包含判定（Windows 的 TOCTOU 兜底）：candidate 必须是 root 之内，且两者都必须
    /// 是 canonicalize 后的真实路径。独立成纯函数，便于在无 symlink 权限的环境做注入反证。
    #[cfg_attr(unix, allow(dead_code))]
    fn ensure_within_root(root: &Path, candidate: &Path) -> Result<(), String> {
        if candidate.starts_with(root) {
            Ok(())
        } else {
            Err(format!(
                "blob path escapes storage root: candidate={candidate:?} root={root:?}"
            ))
        }
    }

    /// unix 下把目录收紧到 0700（Windows 无对应语义）。
    #[cfg(not(unix))]
    async fn tighten_dir(_path: &Path) -> Result<(), String> {
        Ok(())
    }
}

// ── unix：openat + O_NOFOLLOW 逐段打开 ─────────────────────────────────────
//
// canonicalize + 前缀判定仍有 check-then-open 窗口（校验后、打开前路径被换成
// symlink）。这里从已打开的根目录 fd 出发逐段 openat(O_NOFOLLOW)：任何一层是
// symlink 都在打开时失败，「判定」与「使用」是同一个句柄，窗口消失。
// rename/unlink 同样以 fd 为基准：最终段若是 symlink，只会被替换/删除链接本身。
#[cfg(unix)]
mod unix_openat {
    use std::ffi::OsStr;
    use std::io::{Read, Write};
    use std::os::fd::OwnedFd;
    use std::path::Path;

    use rustix::fs::{self, AtFlags, Mode, OFlags};

    /// 逐段打开 root 下的目录；`create` 时对缺失段 mkdirat(0700)。
    /// 每一级都 O_NOFOLLOW|O_DIRECTORY，symlink 组件在 openat 处即失败。
    fn open_dir_chain(root: &Path, rel: &Path, create: bool) -> Result<OwnedFd, String> {
        let mut dir = fs::open(
            root,
            OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC,
            Mode::empty(),
        )
        .map_err(|e| format!("open storage root {root:?}: {e}"))?;
        for comp in rel.components() {
            let name = comp.as_os_str();
            if create {
                match fs::mkdirat(&dir, name, Mode::from_bits_truncate(0o700)) {
                    Ok(()) | Err(rustix::io::Errno::EXIST) => {}
                    Err(e) => return Err(format!("create dir {name:?}: {e}")),
                }
            }
            dir = fs::openat(
                &dir,
                name,
                OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
                Mode::empty(),
            )
            .map_err(|e| format!("open dir {name:?} (no-follow): {e}"))?;
        }
        Ok(dir)
    }

    fn split(rel: &Path) -> Result<(&Path, &OsStr), String> {
        let parent = rel
            .parent()
            .ok_or_else(|| format!("invalid blob key: {rel:?}"))?;
        let name = rel
            .file_name()
            .ok_or_else(|| format!("invalid blob key: {rel:?}"))?;
        Ok((parent, name))
    }

    pub(super) fn read(root: &Path, rel: &Path) -> Result<Vec<u8>, String> {
        let (parent, name) = split(rel)?;
        let dir = open_dir_chain(root, parent, false)?;
        let fd = fs::openat(
            &dir,
            name,
            OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::empty(),
        )
        .map_err(|e| format!("open blob {rel:?} (no-follow): {e}"))?;
        let mut file = std::fs::File::from(fd);
        let mut out = Vec::new();
        file.read_to_end(&mut out)
            .map_err(|e| format!("read blob {rel:?}: {e}"))?;
        Ok(out)
    }

    pub(super) fn write_atomic(
        root: &Path,
        rel: &Path,
        bytes: &[u8],
        seq: u64,
    ) -> Result<(), String> {
        let (parent, name) = split(rel)?;
        let dir = open_dir_chain(root, parent, true)?;
        // 既有目录可能来自更早版本（0755），这里收紧；失败不致命。
        let _ = fs::fchmod(&dir, Mode::from_bits_truncate(0o700));

        let tmp = format!(
            ".{}.{}.{}.tmp",
            name.to_string_lossy(),
            std::process::id(),
            seq
        );
        let tmp_path = Path::new(&tmp);
        let fd = fs::openat(
            &dir,
            tmp_path,
            OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::from_bits_truncate(0o600),
        )
        .map_err(|e| format!("create temp blob {rel:?}: {e}"))?;
        let mut file = std::fs::File::from(fd);
        let written = file.write_all(bytes).and_then(|()| file.sync_all());
        drop(file);
        if let Err(e) = written {
            let _ = fs::unlinkat(&dir, tmp_path, AtFlags::empty());
            return Err(format!("write blob {rel:?}: {e}"));
        }
        // renameat 原子替换目录项：目标若为 symlink 只会被替换，不会跟随。
        fs::renameat(&dir, tmp_path, &dir, name).map_err(|e| {
            let _ = fs::unlinkat(&dir, tmp_path, AtFlags::empty());
            format!("commit blob {rel:?}: {e}")
        })
    }

    pub(super) fn remove(root: &Path, rel: &Path) -> Result<(), String> {
        let (parent, name) = split(rel)?;
        let dir = open_dir_chain(root, parent, false)?;
        match fs::unlinkat(&dir, name, AtFlags::empty()) {
            Ok(()) | Err(rustix::io::Errno::NOENT) => Ok(()),
            Err(e) => Err(format!("delete blob {rel:?}: {e}")),
        }
    }
}

#[cfg(unix)]
#[async_trait]
impl BlobStorage for FsBlobStorage {
    /// 原子写：在已 O_NOFOLLOW 打开的父目录 fd 里写临时文件（0600）→ renameat。
    async fn put(&self, key: &str, bytes: &[u8]) -> Result<(), String> {
        let rel = self.resolve_rel(key)?;
        std::fs::create_dir_all(&self.root)
            .map_err(|e| format!("create storage root {:?}: {e}", self.root))?;
        let root = self.root.clone();
        let bytes = bytes.to_vec();
        let seq = BLOB_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
        tokio::task::spawn_blocking(move || unix_openat::write_atomic(&root, &rel, &bytes, seq))
            .await
            .map_err(|e| format!("join error: {e}"))?
    }

    async fn get(&self, key: &str) -> Result<Vec<u8>, String> {
        let rel = self.resolve_rel(key)?;
        let root = self.root.clone();
        tokio::task::spawn_blocking(move || unix_openat::read(&root, &rel))
            .await
            .map_err(|e| format!("join error: {e}"))?
    }

    /// 幂等：删除不存在的 key 视为成功；父目录链全程 O_NOFOLLOW。
    async fn delete(&self, key: &str) -> Result<(), String> {
        let rel = self.resolve_rel(key)?;
        let root = self.root.clone();
        tokio::task::spawn_blocking(move || unix_openat::remove(&root, &rel))
            .await
            .map_err(|e| format!("join error: {e}"))?
    }
}

/// Windows 保底：没有 openat/O_NOFOLLOW 语义，保留 canonicalize 前缀判定。
/// 残余窗口（校验与打开之间可被替换）在根目录 0700/服务独占的前提下接受，
/// 差异已记录在 `docs/work/oa4rust/notes/2026-12-21-t985-blob-openat.md`。
#[cfg(not(unix))]
#[async_trait]
impl BlobStorage for FsBlobStorage {
    /// 原子写：同目录唯一临时文件（0600）→ rename 覆盖。
    /// 并发读只会看到旧内容或新内容，绝不看到半截写入。
    async fn put(&self, key: &str, bytes: &[u8]) -> Result<(), String> {
        let path = self.resolve(key)?; // 先词法校验，再碰文件系统
        let root = self.canonical_root()?;
        let parent = path
            .parent()
            .ok_or_else(|| format!("invalid blob key: {key:?}"))?;
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|e| format!("create dir for {key:?}: {e}"))?;
        let parent_real = tokio::fs::canonicalize(parent)
            .await
            .map_err(|e| format!("resolve dir for {key:?}: {e}"))?;
        Self::ensure_within_root(&root, &parent_real)?;
        Self::tighten_dir(&parent_real).await?;

        let file_name = path.file_name().and_then(|s| s.to_str()).unwrap_or("blob");
        let tmp = parent_real.join(format!(
            ".{file_name}.{}.{}.tmp",
            std::process::id(),
            BLOB_TMP_SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        let target = parent_real.join(file_name);
        let result = async {
            let mut opts = tokio::fs::OpenOptions::new();
            opts.write(true).create_new(true);
            let mut f = opts.open(&tmp).await?;
            tokio::io::AsyncWriteExt::write_all(&mut f, bytes).await?;
            f.sync_all().await?;
            drop(f);
            tokio::fs::rename(&tmp, &target).await
        }
        .await;
        if let Err(e) = result {
            let _ = tokio::fs::remove_file(&tmp).await;
            return Err(format!("write blob {key:?}: {e}"));
        }
        Ok(())
    }

    async fn get(&self, key: &str) -> Result<Vec<u8>, String> {
        let path = self.resolve(key)?;
        let Some(root) = self.canonical_root_existing()? else {
            return Err(format!("read blob {key:?}: storage root missing"));
        };
        let real = tokio::fs::canonicalize(&path)
            .await
            .map_err(|e| format!("resolve blob {key:?}: {e}"))?;
        Self::ensure_within_root(&root, &real)?;
        tokio::fs::read(&real)
            .await
            .map_err(|e| format!("read blob {key:?}: {e}"))
    }

    /// 幂等：删除不存在的 key 视为成功。符号链接先 canonicalize 再判定是否在根内，
    /// 根外的链接一律拒绝删除。
    async fn delete(&self, key: &str) -> Result<(), String> {
        let path = self.resolve(key)?;
        let Some(root) = self.canonical_root_existing()? else {
            return Ok(());
        };
        let real = match tokio::fs::canonicalize(&path).await {
            Ok(p) => p,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(format!("resolve blob {key:?}: {e}")),
        };
        Self::ensure_within_root(&root, &real)?;
        match tokio::fs::remove_file(&real).await {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(format!("delete blob {key:?}: {e}")),
        }
    }
}

/// PostgreSQL 后端：字节存于 `x_blob_storage(storage_key PK, content BYTEA)`（迁移 099 建表）。
/// 取代 `DbBlobStorage` 占位——put 幂等 upsert 真实落盘，get 缺失返回 Err，delete 幂等。
/// 相较 FILE_FILE.content 行内 base64，本表以原始字节独立存储，供 BlobStorage 抽象统一存取。
#[derive(Clone)]
pub struct PgBlobStorage {
    pool: deadpool_postgres::Pool,
}

impl PgBlobStorage {
    pub fn new(pool: deadpool_postgres::Pool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl BlobStorage for PgBlobStorage {
    async fn put(&self, key: &str, bytes: &[u8]) -> Result<(), String> {
        if key.is_empty() {
            return Err("empty blob key".to_string());
        }
        let client = self.pool.get().await.map_err(|e| format!("pool: {e}"))?;
        client
            .execute(
                "INSERT INTO x_blob_storage (storage_key, content, create_time) \
                 VALUES ($1, $2, NOW()) \
                 ON CONFLICT (storage_key) DO UPDATE SET content = EXCLUDED.content",
                &[&key, &bytes],
            )
            .await
            .map_err(|e| format!("put blob {key:?}: {e}"))?;
        Ok(())
    }

    async fn get(&self, key: &str) -> Result<Vec<u8>, String> {
        let client = self.pool.get().await.map_err(|e| format!("pool: {e}"))?;
        let row = client
            .query_opt(
                "SELECT content FROM x_blob_storage WHERE storage_key = $1",
                &[&key],
            )
            .await
            .map_err(|e| format!("get blob {key:?}: {e}"))?;
        match row {
            Some(r) => Ok(r.get::<_, Vec<u8>>("content")),
            None => Err(format!("blob not found: {key:?}")),
        }
    }

    async fn delete(&self, key: &str) -> Result<(), String> {
        let client = self.pool.get().await.map_err(|e| format!("pool: {e}"))?;
        client
            .execute("DELETE FROM x_blob_storage WHERE storage_key = $1", &[&key])
            .await
            .map_err(|e| format!("delete blob {key:?}: {e}"))?;
        Ok(())
    }
}

/// 池感知工厂：`STORAGE_BACKEND=fs` → `FsBlobStorage`（需 `STORAGE_ROOT`）；
/// 否则（默认 / db / 未知值）→ `PgBlobStorage`（真实 DB 落盘，取代 `DbBlobStorage` 占位）。
pub fn storage_with_pool(pool: deadpool_postgres::Pool) -> Arc<dyn BlobStorage> {
    let backend = std::env::var("STORAGE_BACKEND").unwrap_or_default();
    match backend.trim().to_ascii_lowercase().as_str() {
        "fs" => {
            let root = std::env::var("STORAGE_ROOT").ok();
            match root.as_deref().map(str::trim).filter(|r| !r.is_empty()) {
                Some(r) => Arc::new(FsBlobStorage::new(r)),
                None => panic!("STORAGE_BACKEND=fs requires STORAGE_ROOT to be set"),
            }
        }
        _ => Arc::new(PgBlobStorage::new(pool)),
    }
}

fn storage_from(backend: &str, storage_root: Option<&str>) -> Arc<dyn BlobStorage> {
    match backend.trim().to_ascii_lowercase().as_str() {
        "fs" => {
            let root = match storage_root.map(str::trim).filter(|r| !r.is_empty()) {
                Some(r) => r,
                None => panic!("STORAGE_BACKEND=fs requires STORAGE_ROOT to be set"),
            };
            Arc::new(FsBlobStorage::new(root))
        }
        // 默认（含未设置 / db / 未知值）：保持现状 = DB 行内存储。
        _ => Arc::new(DbBlobStorage),
    }
}

/// 从环境变量构建存储后端：STORAGE_BACKEND=fs|db（默认 db），fs 时读 STORAGE_ROOT。
pub fn storage_from_env() -> Arc<dyn BlobStorage> {
    let backend = std::env::var("STORAGE_BACKEND").unwrap_or_default();
    let root = std::env::var("STORAGE_ROOT").ok();
    storage_from(&backend, root.as_deref())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "oa4rust_storage_test_{}_{}",
            tag,
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[tokio::test]
    async fn fs_put_get_delete_roundtrip() {
        let root = temp_root("roundtrip");
        let fs = FsBlobStorage::new(&root);
        fs.put("plain.txt", b"hello").await.unwrap();
        assert_eq!(fs.get("plain.txt").await.unwrap(), b"hello");
        assert_eq!(std::fs::read(root.join("plain.txt")).unwrap(), b"hello");
        fs.delete("plain.txt").await.unwrap();
        assert!(fs.get("plain.txt").await.is_err());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn fs_put_creates_nested_dirs() {
        let root = temp_root("nested");
        let fs = FsBlobStorage::new(&root);
        fs.put("bbs/2026/08/pic.png", &[1, 2, 3]).await.unwrap();
        assert!(
            root.join("bbs")
                .join("2026")
                .join("08")
                .join("pic.png")
                .is_file()
        );
        assert_eq!(fs.get("bbs/2026/08/pic.png").await.unwrap(), vec![1, 2, 3]);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn fs_get_missing_is_err_and_delete_is_idempotent() {
        let root = temp_root("missing");
        let fs = FsBlobStorage::new(&root);
        assert!(fs.get("nope.bin").await.is_err());
        assert!(fs.delete("nope.bin").await.is_ok());
        assert!(!root.join("nope.bin").exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn db_placeholder_put_get_delete_semantics() {
        // DbBlobStorage 是占位实现：get 必须显式失败（防止调用方误以为 blob 已落库），
        // put/delete 是 no-op 成功（当前 blob 走 FILE_FILE.content，不经此后端）。
        let db = DbBlobStorage;
        db.put("k", b"v").await.unwrap();
        assert!(db.get("k").await.is_err());
        db.delete("k").await.unwrap();
    }

    #[tokio::test]
    async fn fs_rejects_traversal_keys() {
        let root = temp_root("traversal");
        let fs = FsBlobStorage::new(&root);
        assert!(fs.put("../escape.txt", b"x").await.is_err());
        assert!(fs.put("a/../../escape.txt", b"x").await.is_err());
        assert!(fs.put("/abs.txt", b"x").await.is_err());
        assert!(fs.put("", b"x").await.is_err());
        assert_eq!(std::fs::read_dir(&root).unwrap().count(), 0);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn factory_switches_backend() {
        let root = temp_root("factory");
        let db: Arc<dyn BlobStorage> = storage_from("", None);
        assert!(db.get("k").await.is_err()); // Db 占位 get 必然 Err

        let fs_default: Arc<dyn BlobStorage> = storage_from("FS", Some(root.to_str().unwrap())); // 大小写不敏感
        fs_default.put("f.txt", b"z").await.unwrap();
        assert!(root.join("f.txt").is_file());

        let fallback: Arc<dyn BlobStorage> = storage_from("unknown-backend", None);
        assert!(fallback.get("k").await.is_err());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    #[should_panic(expected = "STORAGE_BACKEND=fs requires STORAGE_ROOT")]
    fn factory_fs_without_root_panics() {
        let _ = storage_from("fs", None);
    }

    /// PgBlobStorage 真实落盘 put/get/delete 往返——仅在有可达 PG 时运行（否则跳过）。
    #[tokio::test]
    async fn pg_blob_put_get_delete_roundtrip_when_db_available() {
        if !crate::testing::is_db_available().await {
            eprintln!("skip: no reachable PG");
            return;
        }
        let pool = crate::testing::test_pool();
        {
            let client = pool.get().await.unwrap();
            client
                .execute(
                    "CREATE TABLE IF NOT EXISTS x_blob_storage (storage_key TEXT PRIMARY KEY, \
                     content BYTEA NOT NULL, create_time TIMESTAMP DEFAULT NOW())",
                    &[],
                )
                .await
                .unwrap();
        }
        let store = PgBlobStorage::new(pool);
        let key = format!("test/{}/blob.bin", uuid::Uuid::new_v4());
        store.put(&key, &[9, 8, 7, 6]).await.unwrap();
        assert_eq!(store.get(&key).await.unwrap(), vec![9, 8, 7, 6]);
        // upsert 覆盖
        store.put(&key, b"xyz").await.unwrap();
        assert_eq!(store.get(&key).await.unwrap(), b"xyz".to_vec());
        store.delete(&key).await.unwrap();
        assert!(store.get(&key).await.is_err());
    }

    // ── 2026-10-29 覆盖率轮：PgBlobStorage 往返与工厂分支 ──
    #[cfg(test)]
    mod pg_blob_tests {
        use super::*;

        async fn pool_or_skip() -> Option<deadpool_postgres::Pool> {
            if !crate::testing::is_db_available().await {
                eprintln!("SKIP: no database available (set DATABASE_URL)");
                return None;
            }
            Some(crate::testing::test_pool())
        }

        #[tokio::test]
        async fn pg_blob_roundtrip_put_get_delete_and_miss() {
            let Some(pool) = pool_or_skip().await else {
                return;
            };
            let storage = PgBlobStorage::new(pool);

            assert!(storage.put("", b"x").await.is_err(), "空 key 必须拒绝");
            storage.put("cov-blob", b"hello bytes").await.unwrap();
            assert_eq!(storage.get("cov-blob").await.unwrap(), b"hello bytes");
            // upsert：同 key 覆盖
            storage.put("cov-blob", b"v2").await.unwrap();
            assert_eq!(storage.get("cov-blob").await.unwrap(), b"v2");
            storage.delete("cov-blob").await.unwrap();
            assert!(
                storage.get("cov-blob").await.is_err(),
                "删除后应报 not found"
            );
            // 删不存在的 key 也是 Ok（幂等）
            storage.delete("cov-blob").await.unwrap();
        }

        #[test]
        fn storage_factory_routes_by_backend_value() {
            // 未知值/缺省 → DB 后端；fs + 有 root → FS 后端（构造成功即可）
            let _ = storage_from("db", None);
            let _ = storage_from("totally-unknown", None);
            let _ = storage_from("fs", Some("./cov-storage-root"));
        }

        #[test]
        #[should_panic(expected = "STORAGE_BACKEND=fs requires STORAGE_ROOT")]
        fn storage_factory_fs_without_root_panics() {
            let _ = storage_from("fs", None);
        }
    }

    // ── 2026-10-29 覆盖率轮第二刀：FsBlobStorage 往返 + 目录穿越防护 ──
    #[tokio::test]
    async fn fs_blob_roundtrip_and_delete() {
        let root = std::env::temp_dir().join("cov-fs-blob-root");
        let storage = FsBlobStorage::new(&root);
        storage.put("dir/nested/a.txt", b"payload").await.unwrap();
        assert_eq!(storage.get("dir/nested/a.txt").await.unwrap(), b"payload");
        storage.put("dir/nested/a.txt", b"v2").await.unwrap();
        assert_eq!(storage.get("dir/nested/a.txt").await.unwrap(), b"v2");
        storage.delete("dir/nested/a.txt").await.unwrap();
        assert!(storage.get("dir/nested/a.txt").await.is_err());
        let _ = std::fs::remove_dir_all(root);
    }

    #[tokio::test]
    async fn fs_blob_rejects_unsafe_keys() {
        let storage = FsBlobStorage::new(std::env::temp_dir().join("cov-fs-blob-root2"));
        assert!(storage.put("", b"x").await.is_err(), "空 key 拒绝");
        assert!(
            storage.put("/etc/passwd", b"x").await.is_err(),
            "绝对 key 拒绝"
        );
        assert!(
            storage.get("a/../../b").await.is_err(),
            ".. 组件拒绝（目录穿越）"
        );
        assert!(storage.delete("C:\\evil").await.is_err(), "盘符 key 拒绝");
    }

    /// t636：Windows 语义下的敌意 key（保留设备名 / 尾点 / 尾空格 / 非法字符）。
    /// 这些在 Windows 上会被文件系统规范化或打开设备，必须在 resolve 阶段拒绝。
    #[tokio::test]
    async fn fs_blob_rejects_windows_hostile_keys() {
        let storage = FsBlobStorage::new(std::env::temp_dir().join("cov-fs-blob-root3"));
        for key in [
            "CON", "a/NUL", "aux/x", "COM1", "lpt9", "foo.", "foo ", "dir./x", "a<b", "a|b",
            "a?.txt",
        ] {
            assert!(
                storage.put(key, b"x").await.is_err(),
                "敌意 key 必须拒绝：{key:?}"
            );
        }
        assert!(
            storage.put("attachment/abc-123.bin", b"x").await.is_ok(),
            "正常 key 必须放行"
        );
        let _ = std::fs::remove_dir_all(std::env::temp_dir().join("cov-fs-blob-root3"));
    }

    #[tokio::test]
    async fn failing_pool_makes_blob_paths_report_pool_error() {
        let storage = PgBlobStorage::new(crate::testing::failing_pool());
        let put_err = storage.put("k", b"v").await.unwrap_err();
        assert!(
            put_err.starts_with("pool:"),
            "put 的池错误必须带 pool: 前缀：{put_err}"
        );
        let get_err = storage.get("k").await.unwrap_err();
        assert!(
            get_err.starts_with("pool:"),
            "get 的池错误必须带 pool: 前缀：{get_err}"
        );
        let del_err = storage.delete("k").await.unwrap_err();
        assert!(
            del_err.starts_with("pool:"),
            "delete 的池错误必须带 pool: 前缀：{del_err}"
        );
    }

    // ── t980：TOCTOU / 符号链接 / 权限 / 并发原子性 ─────────────────────────

    /// 包含判定是 symlink 逃逸兜底的纯逻辑：根外一律拒绝，根内放行。
    /// 注入（把 starts_with 改成恒真）时此用例必须红。
    #[test]
    fn ensure_within_root_rejects_escape() {
        let root = Path::new("/srv/blobs");
        assert!(FsBlobStorage::ensure_within_root(root, Path::new("/srv/blobs/a/b.txt")).is_ok());
        assert!(FsBlobStorage::ensure_within_root(root, root).is_ok());
        // 前缀相似但不在根内
        assert!(FsBlobStorage::ensure_within_root(root, Path::new("/srv/blobs2/x")).is_err());
        assert!(FsBlobStorage::ensure_within_root(root, Path::new("/etc/passwd")).is_err());
    }

    /// 根内 symlink 指向根外：读、写、删都必须拒绝，且绝不能在根外落字节。
    /// 无 symlink 权限的环境（Windows 非开发者模式）跳过。
    #[tokio::test]
    async fn fs_rejects_symlink_escaping_root() {
        let root = temp_root("symlink_root");
        let outside = temp_root("symlink_outside");
        std::fs::write(outside.join("secret.txt"), b"secret").unwrap();
        let link = root.join("link");
        #[cfg(unix)]
        let created = std::os::unix::fs::symlink(&outside, &link);
        #[cfg(windows)]
        let created = std::os::windows::fs::symlink_dir(&outside, &link);
        if created.is_err() {
            eprintln!("skip: symlink not permitted in this environment");
            let _ = std::fs::remove_dir_all(&root);
            let _ = std::fs::remove_dir_all(&outside);
            return;
        }
        let fs = FsBlobStorage::new(&root);
        assert!(
            fs.get("link/secret.txt").await.is_err(),
            "根外 symlink 的读取必须拒绝"
        );
        assert!(
            fs.put("link/evil.txt", b"x").await.is_err(),
            "根外 symlink 的写入必须拒绝"
        );
        assert!(
            !outside.join("evil.txt").exists(),
            "绝不能在存储根之外落字节"
        );
        assert!(
            fs.delete("link/secret.txt").await.is_err(),
            "根外 symlink 的删除必须拒绝"
        );
        assert!(outside.join("secret.txt").exists(), "根外文件不得被删除");
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&outside);
    }

    /// 并发同名写 + 并发读：读者只能看到完整旧值或完整新值，绝不看到半截/混合内容。
    #[tokio::test]
    async fn fs_concurrent_put_get_never_sees_partial_content() {
        let root = temp_root("concurrent");
        let fs = Arc::new(FsBlobStorage::new(&root));
        let a = vec![b'a'; 256 * 1024];
        let b = vec![b'b'; 256 * 1024];

        let mut writers = Vec::new();
        for i in 0..4 {
            let fs = fs.clone();
            let payload = if i % 2 == 0 { a.clone() } else { b.clone() };
            writers.push(tokio::spawn(async move {
                for _ in 0..20 {
                    fs.put("k/blob.bin", &payload).await.unwrap();
                }
            }));
        }
        for _ in 0..40 {
            if let Ok(got) = fs.get("k/blob.bin").await {
                assert!(
                    got == a || got == b,
                    "读到了半截/混合内容：len={}",
                    got.len()
                );
            }
            tokio::task::yield_now().await;
        }
        for w in writers {
            w.await.unwrap();
        }
        // 临时文件必须清理干净（rename 成功即不残留）
        let leftovers: Vec<_> = std::fs::read_dir(root.join("k"))
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(leftovers.is_empty(), "临时文件残留：{leftovers:?}");
        let _ = std::fs::remove_dir_all(root);
    }

    /// 权限收紧：blob 目录 0700、文件 0600（unix 专有；Windows 无 mode 语义）。
    #[cfg(unix)]
    #[tokio::test]
    async fn fs_files_and_dirs_are_private() {
        use std::os::unix::fs::PermissionsExt;
        let root = temp_root("perms");
        let fs = FsBlobStorage::new(&root);
        fs.put("a/b.txt", b"x").await.unwrap();
        let dir_mode = std::fs::metadata(root.join("a"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        let file_mode = std::fs::metadata(root.join("a/b.txt"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(dir_mode, 0o700, "blob 目录必须 0700");
        assert_eq!(file_mode, 0o600, "blob 文件必须 0600");
        let _ = std::fs::remove_dir_all(root);
    }
}
