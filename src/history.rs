use std::{
    ffi::{CStr, CString, c_char, c_int, c_void},
    fs::{self, File, OpenOptions},
    io::Write,
    os::unix::{
        ffi::OsStrExt,
        fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt},
    },
    path::{Path, PathBuf},
    ptr,
    time::{SystemTime, UNIX_EPOCH},
};

pub type Result<T> = std::result::Result<T, String>;
pub const MAX_TEXT: usize = 1_048_576;
pub const MAX_IMAGE: usize = 15 * 1_048_576;

#[derive(Clone, Debug)]
pub struct Item {
    pub id: i64,
    pub kind: String,
    pub preview: String,
    pub source: String,
    pub remote: bool,
    pub pinned: bool,
    pub alias: String,
    pub detail: String,
}

pub struct Clip<'a> {
    pub text: &'a str,
    pub source: &'a str,
    pub kind: &'a str,
    pub data: &'a [u8],
    pub format: &'a str,
    pub remote: bool,
    pub width: u32,
    pub height: u32,
}

pub struct Payload {
    pub kind: String,
    pub text: String,
    pub format: String,
    pub data: Vec<u8>,
}
pub struct Store {
    db: *mut c_void,
    asset_dir: PathBuf,
}
struct Stmt<'a> {
    raw: *mut c_void,
    db: &'a Store,
}

unsafe extern "C" {
    fn sqlite3_open_v2(
        name: *const c_char,
        db: *mut *mut c_void,
        flags: c_int,
        vfs: *const c_char,
    ) -> c_int;
    fn sqlite3_close(db: *mut c_void) -> c_int;
    fn sqlite3_busy_timeout(db: *mut c_void, ms: c_int) -> c_int;
    fn sqlite3_errmsg(db: *mut c_void) -> *const c_char;
    fn sqlite3_exec(
        db: *mut c_void,
        sql: *const c_char,
        cb: *const c_void,
        arg: *mut c_void,
        err: *mut *mut c_char,
    ) -> c_int;
    fn sqlite3_prepare_v2(
        db: *mut c_void,
        sql: *const c_char,
        len: c_int,
        stmt: *mut *mut c_void,
        tail: *mut *const c_char,
    ) -> c_int;
    fn sqlite3_finalize(stmt: *mut c_void) -> c_int;
    fn sqlite3_bind_int64(stmt: *mut c_void, i: c_int, n: i64) -> c_int;
    fn sqlite3_bind_text(
        stmt: *mut c_void,
        i: c_int,
        s: *const u8,
        len: c_int,
        dtor: *const c_void,
    ) -> c_int;
    fn sqlite3_bind_blob(
        stmt: *mut c_void,
        i: c_int,
        s: *const u8,
        len: c_int,
        dtor: *const c_void,
    ) -> c_int;
    fn sqlite3_step(stmt: *mut c_void) -> c_int;
    fn sqlite3_column_int64(stmt: *mut c_void, col: c_int) -> i64;
    fn sqlite3_column_text(stmt: *mut c_void, col: c_int) -> *const u8;
    fn sqlite3_column_blob(stmt: *mut c_void, col: c_int) -> *const u8;
    fn sqlite3_column_bytes(stmt: *mut c_void, col: c_int) -> c_int;
    fn CC_SHA256(data: *const u8, len: u32, hash: *mut u8) -> *mut u8;
}

const TRANSIENT: *const c_void = usize::MAX as *const c_void;
const ROW: c_int = 100;
const DONE: c_int = 101;

fn os<T>(result: std::io::Result<T>) -> Result<T> {
    result.map_err(|e| e.to_string())
}

pub fn data_path() -> Result<PathBuf> {
    let home = std::env::var_os("HOME").ok_or("HOME is unset")?;
    Ok(PathBuf::from(home).join("Library/Application Support/ClipPulse"))
}

fn make_private_dir(path: &Path) -> Result<()> {
    match fs::symlink_metadata(path) {
        Ok(meta) if !meta.file_type().is_dir() => {
            return Err(format!("{} is not a directory", path.display()));
        }
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            os(fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(path))?;
        }
        Err(e) => return Err(e.to_string()),
    }
    os(fs::set_permissions(path, fs::Permissions::from_mode(0o700)))
}

impl Drop for Store {
    fn drop(&mut self) {
        unsafe { sqlite3_close(self.db) };
    }
}
impl Drop for Stmt<'_> {
    fn drop(&mut self) {
        unsafe { sqlite3_finalize(self.raw) };
    }
}

impl Store {
    pub fn open() -> Result<Self> {
        Self::at(&data_path()?)
    }
    pub fn at(path: &Path) -> Result<Self> {
        make_private_dir(path)?;
        let path = os(fs::canonicalize(path))?;
        let asset_dir = path.join("assets");
        make_private_dir(&asset_dir)?;
        let file_path = path.join("history.sqlite3");
        let file = os(OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .mode(0o600)
            .custom_flags(0x100)
            .open(&file_path))?; // Darwin O_NOFOLLOW
        os(file.set_permissions(fs::Permissions::from_mode(0o600)))?;
        let name = CString::new(file_path.as_os_str().as_bytes()).map_err(|e| e.to_string())?;
        let mut db = ptr::null_mut();
        let code = unsafe { sqlite3_open_v2(name.as_ptr(), &mut db, 2 | 0x01000000, ptr::null()) };
        if db.is_null() {
            return Err(format!("Could not open database ({code})"));
        }
        let store = Self { db, asset_dir };
        store.status(code)?;
        store.status(unsafe { sqlite3_busy_timeout(db, 2500) })?;
        store.exec(
            "PRAGMA secure_delete=ON;
             CREATE TABLE IF NOT EXISTS clips (
                id INTEGER PRIMARY KEY AUTOINCREMENT, hash TEXT UNIQUE NOT NULL, kind TEXT NOT NULL,
                preview TEXT NOT NULL, source TEXT NOT NULL, remote INTEGER NOT NULL, pinned INTEGER NOT NULL DEFAULT 0,
                alias TEXT NOT NULL DEFAULT '', detail TEXT NOT NULL, text TEXT NOT NULL,
                format TEXT NOT NULL, rich BLOB, created INTEGER NOT NULL, used INTEGER NOT NULL,
                position INTEGER NOT NULL);
             CREATE INDEX IF NOT EXISTS clip_order ON clips(pinned DESC,position DESC);
             CREATE TABLE IF NOT EXISTS config (name TEXT PRIMARY KEY, value INTEGER NOT NULL);",
        )?;
        Ok(store)
    }

    fn error(&self) -> String {
        unsafe {
            CStr::from_ptr(sqlite3_errmsg(self.db))
                .to_string_lossy()
                .into_owned()
        }
    }
    fn status(&self, code: c_int) -> Result<()> {
        if code == 0 { Ok(()) } else { Err(self.error()) }
    }
    fn exec(&self, sql: &str) -> Result<()> {
        let sql = CString::new(sql).map_err(|e| e.to_string())?;
        self.status(unsafe {
            sqlite3_exec(
                self.db,
                sql.as_ptr(),
                ptr::null(),
                ptr::null_mut(),
                ptr::null_mut(),
            )
        })
    }
    fn stmt(&self, sql: &str) -> Result<Stmt<'_>> {
        let sql = CString::new(sql).map_err(|e| e.to_string())?;
        let mut raw = ptr::null_mut();
        self.status(unsafe {
            sqlite3_prepare_v2(self.db, sql.as_ptr(), -1, &mut raw, ptr::null_mut())
        })?;
        Ok(Stmt { raw, db: self })
    }
    fn transaction<T>(&self, action: impl FnOnce() -> Result<T>) -> Result<T> {
        self.exec("BEGIN IMMEDIATE")?;
        let result = action().and_then(|value| {
            self.exec("COMMIT")?;
            Ok(value)
        });
        if result.is_err() {
            let _ = self.exec("ROLLBACK");
        }
        result
    }

    pub fn get(&self, name: &str, default: i64) -> Result<i64> {
        let q = self.stmt("SELECT value FROM config WHERE name=?1")?;
        q.text(1, name)?;
        Ok(if q.step()? { q.number(0) } else { default })
    }

    pub fn set(&self, name: &str, value: i64) -> Result<()> {
        match (name, value) {
            ("max-items", 1..=100_000)
            | ("retention-days", 0 | 7 | 30)
            | ("always-plain", 0 | 1)
            | ("pause", _) => {}
            _ => {
                return Err(
                    "Settings: max-items (1–100000), retention-days (0/7/30), always-plain (0/1)"
                        .into(),
                );
            }
        }
        let q = self.stmt("INSERT INTO config(name,value) VALUES (?1,?2) ON CONFLICT(name) DO UPDATE SET value=excluded.value")?;
        q.text(1, name)?;
        q.int(2, value)?;
        q.step()?;
        if matches!(name, "max-items" | "retention-days") {
            self.maintain()?;
        }
        Ok(())
    }

    pub fn add(&self, clip: Clip<'_>) -> Result<()> {
        let image = clip.kind == "image";
        let limit = if image { MAX_IMAGE } else { MAX_TEXT };
        if clip.data.len() > limit
            || clip.text.len() > MAX_TEXT
            || (image && clip.data.is_empty())
            || (!image && clip.text.is_empty())
        {
            return Ok(());
        }
        let (kind, detail) = match clip.kind {
            "image" => ("image", format!("{} × {} px", clip.width, clip.height)),
            "file" => ("file", String::new()),
            _ => classify(clip.text),
        };
        let preview = if image {
            format!("Image · {detail}")
        } else {
            clip.text
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .chars()
                .take(140)
                .collect()
        };
        let hash = digest(
            kind,
            if image {
                clip.data
            } else {
                clip.text.as_bytes()
            },
        );
        let file = self.asset_dir.join(format!("{hash}.png"));
        let time = now();
        self.transaction(|| {
            if paused(self.get("pause", 0)?) { return Ok(()); }
            if image && !file.exists() { write_asset(&file, clip.data)?; }
            let q = self.stmt(
                "INSERT INTO clips(hash,kind,preview,source,remote,detail,text,format,rich,created,used,position)
                 VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?10,(SELECT COALESCE(MAX(position),0)+1 FROM clips))
                 ON CONFLICT(hash) DO UPDATE SET source=excluded.source,remote=excluded.remote,format=excluded.format,
                   rich=excluded.rich,used=excluded.used,position=excluded.position",
            )?;
            for (index, value) in [(1, hash.as_str()), (2, kind), (3, preview.as_str()), (4, clip.source), (6, detail.as_str()), (7, clip.text), (8, clip.format)] { q.text(index, value)?; }
            q.int(5, i64::from(clip.remote))?;
            if !image && !clip.data.is_empty() { q.blob(9, clip.data)?; }
            q.int(10, time)?;
            q.step()?;
            self.evict()
        })?;
        self.prune_assets()
    }

    fn evict(&self) -> Result<()> {
        let days = self.get("retention-days", 30)?;
        if days > 0 {
            let q = self.stmt("DELETE FROM clips WHERE pinned=0 AND used < ?1")?;
            q.int(1, now() - days * 86_400)?;
            q.step()?;
        }
        let q = self.stmt("DELETE FROM clips WHERE id IN (SELECT id FROM clips WHERE pinned=0 ORDER BY position DESC LIMIT -1 OFFSET ?1)")?;
        q.int(
            1,
            (self.get("max-items", 500)? - self.count_pinned()?).max(0),
        )?;
        q.step()?;
        Ok(())
    }

    fn count_pinned(&self) -> Result<i64> {
        let q = self.stmt("SELECT COUNT(*) FROM clips WHERE pinned=1")?;
        q.step()?;
        Ok(q.number(0))
    }

    fn prune_assets(&self) -> Result<()> {
        self.transaction(|| {
            for entry in os(fs::read_dir(&self.asset_dir))? {
                let entry = os(entry)?;
                let name = entry.file_name();
                let Some(name) = name.to_str() else { continue };
                let Some(hash) = name
                    .strip_suffix(".png")
                    .or_else(|| name.strip_suffix(".tmp"))
                else {
                    continue;
                };
                if !valid_hash(hash) || !os(entry.file_type())?.is_file() {
                    continue;
                }
                let q = self.stmt("SELECT 1 FROM clips WHERE hash=?1 AND kind='image'")?;
                q.text(1, hash)?;
                if name.ends_with(".tmp") || !q.step()? {
                    os(fs::remove_file(entry.path()))?;
                }
            }
            Ok(())
        })
    }

    pub fn maintain(&self) -> Result<()> {
        self.transaction(|| self.evict())?;
        self.prune_assets()
    }

    pub fn list(&self, query: &str, filter: &str, limit: usize) -> Result<Vec<Item>> {
        let condition = match filter {
            "all" => "",
            "pinned" => " WHERE pinned=1",
            "iphone" => " WHERE remote=1",
            "links" => " WHERE kind='url'",
            "images" => " WHERE kind='image'",
            "code" => " WHERE kind='code'",
            _ => return Err("Filters: all, pinned, iphone, links, images, code".into()),
        };
        let query = query.trim().to_lowercase();
        let sql = format!(
            "SELECT id,kind,preview,source,remote,pinned,alias,detail{} FROM clips{condition} ORDER BY pinned DESC,position DESC{}",
            if query.is_empty() {
                ""
            } else {
                ",CASE WHEN instr(lower(text),?1)>0 THEN 1 ELSE 0 END"
            },
            if query.is_empty() { " LIMIT ?1" } else { "" }
        );
        let q = self.stmt(&sql)?;
        if query.is_empty() {
            q.int(1, limit as i64)?;
        } else {
            q.text(1, &query)?;
        }
        let mut items = Vec::new();
        while q.step()? {
            let item = Item {
                id: q.number(0),
                kind: q.string(1),
                preview: q.string(2),
                source: q.string(3),
                remote: q.number(4) != 0,
                pinned: q.number(5) != 0,
                alias: q.string(6),
                detail: q.string(7),
            };
            let index = if query.is_empty()
                || q.number(8) != 0
                || item.alias.to_lowercase().contains(&query)
                || item.preview.to_lowercase().contains(&query)
            {
                0
            } else if fuzzy(&item.alias, &query) || fuzzy(&item.preview, &query) {
                1
            } else {
                continue;
            };
            items.push((item, index));
        }
        items.sort_by_key(|(item, rank)| (!item.pinned, *rank));
        Ok(items
            .into_iter()
            .take(limit)
            .map(|(item, _)| item)
            .collect())
    }

    pub fn payload(&self, id: i64) -> Result<Payload> {
        let q = self.stmt("SELECT kind,text,format,rich,hash FROM clips WHERE id=?1")?;
        q.int(1, id)?;
        if !q.step()? {
            return Err("Item not found".into());
        }
        let kind = q.string(0);
        let data = if kind == "image" {
            let hash = q.string(4);
            if !valid_hash(&hash) {
                return Err("Invalid asset reference".into());
            }
            os(fs::read(self.asset_dir.join(format!("{hash}.png"))))?
        } else {
            q.bytes(3).to_vec()
        };
        Ok(Payload {
            kind,
            text: q.string(1),
            format: q.string(2),
            data,
        })
    }

    pub fn touch(&self, id: i64) -> Result<()> {
        let q = self.stmt("UPDATE clips SET used=?2,position=(SELECT COALESCE(MAX(position),0)+1 FROM clips) WHERE id=?1")?;
        q.int(1, id)?;
        q.int(2, now())?;
        q.step()?;
        Ok(())
    }

    pub fn change(&self, id: i64, action: &str, alias: &str) -> Result<()> {
        let sql = match action {
            "pin" => "UPDATE clips SET pinned=1 WHERE id=?1 RETURNING id",
            "unpin" => "UPDATE clips SET pinned=0,alias='' WHERE id=?1 RETURNING id",
            "toggle-pin" => {
                "UPDATE clips SET pinned=1-pinned,alias=CASE WHEN pinned=1 THEN '' ELSE alias END WHERE id=?1 RETURNING id"
            }
            "alias" => "UPDATE clips SET alias=?2,pinned=1 WHERE id=?1 RETURNING id",
            "delete" => "DELETE FROM clips WHERE id=?1 RETURNING id",
            _ => return Err("Unknown item action".into()),
        };
        self.transaction(|| {
            let q = self.stmt(sql)?;
            q.int(1, id)?;
            if action == "alias" {
                q.text(2, &alias.chars().take(80).collect::<String>())?;
            }
            if !q.step()? {
                return Err("Item not found".into());
            }
            q.step()?;
            if action != "delete" {
                self.evict()?;
            }
            Ok(())
        })?;
        self.prune_assets()
    }
}

impl Stmt<'_> {
    fn int(&self, i: i32, n: i64) -> Result<()> {
        self.db
            .status(unsafe { sqlite3_bind_int64(self.raw, i, n) })
    }
    fn text(&self, i: i32, s: &str) -> Result<()> {
        self.db.status(unsafe {
            sqlite3_bind_text(self.raw, i, s.as_ptr(), s.len() as i32, TRANSIENT)
        })
    }
    fn blob(&self, i: i32, data: &[u8]) -> Result<()> {
        self.db.status(unsafe {
            sqlite3_bind_blob(self.raw, i, data.as_ptr(), data.len() as i32, TRANSIENT)
        })
    }
    fn number(&self, col: i32) -> i64 {
        unsafe { sqlite3_column_int64(self.raw, col) }
    }
    fn step(&self) -> Result<bool> {
        match unsafe { sqlite3_step(self.raw) } {
            ROW => Ok(true),
            DONE => Ok(false),
            _ => Err(self.db.error()),
        }
    }
    fn string(&self, col: i32) -> String {
        let bytes = unsafe { sqlite3_column_text(self.raw, col) };
        let n = unsafe { sqlite3_column_bytes(self.raw, col) } as usize;
        if bytes.is_null() {
            String::new()
        } else {
            String::from_utf8_lossy(unsafe { std::slice::from_raw_parts(bytes, n) }).into_owned()
        }
    }
    fn bytes(&self, col: i32) -> &[u8] {
        let bytes = unsafe { sqlite3_column_blob(self.raw, col) };
        let n = unsafe { sqlite3_column_bytes(self.raw, col) } as usize;
        if bytes.is_null() {
            &[]
        } else {
            unsafe { std::slice::from_raw_parts(bytes, n) }
        }
    }
}

pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}
pub fn paused(value: i64) -> bool {
    value == -1 || value > now()
}

fn write_asset(path: &Path, data: &[u8]) -> Result<()> {
    let temp = path.with_extension("tmp");
    let mut file = os(OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .mode(0o600)
        .custom_flags(0x100)
        .open(&temp))?;
    os(file.write_all(data))?;
    os(file.sync_all())?;
    os(fs::rename(temp, path))?;
    if let Some(dir) = path.parent() {
        os(os(File::open(dir))?.sync_all())?;
    }
    Ok(())
}

fn valid_hash(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit())
}

fn digest(kind: &str, bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let data = [kind.as_bytes(), b"\0", bytes].concat();
    let mut hash = [0; 32];
    unsafe { CC_SHA256(data.as_ptr(), data.len() as u32, hash.as_mut_ptr()) };
    let mut output = String::with_capacity(64);
    for b in hash {
        let _ = write!(output, "{b:02x}");
    }
    output
}

fn fuzzy(text: &str, query: &str) -> bool {
    let lowered = text.to_lowercase();
    let mut candidate = lowered.chars();
    query.chars().all(|letter| candidate.any(|c| c == letter))
}

fn classify(text: &str) -> (&'static str, String) {
    let t = text.trim();
    if let Some(host) = t
        .strip_prefix("https://")
        .or_else(|| t.strip_prefix("http://"))
        .filter(|s| !s.is_empty() && !s.contains(char::is_whitespace))
    {
        let domain = host
            .split(['/', '?', '#'])
            .next()
            .unwrap_or("")
            .rsplit('@')
            .next()
            .unwrap_or("");
        if !domain.is_empty() {
            return ("url", domain.into());
        }
    }
    if let Some(hex) = t
        .strip_prefix('#')
        .filter(|s| matches!(s.len(), 3 | 6) && s.bytes().all(|b| b.is_ascii_hexdigit()))
    {
        let color = if hex.len() == 3 {
            hex.chars().flat_map(|c| [c, c]).collect::<String>()
        } else {
            hex.to_owned()
        };
        return ("color", format!("#{}", color.to_ascii_uppercase()));
    }
    if let Some(body) = t.strip_prefix("rgb(").and_then(|s| s.strip_suffix(')')) {
        let values = body
            .split(',')
            .map(|s| s.trim().parse::<u8>())
            .collect::<std::result::Result<Vec<_>, _>>();
        if let Ok(v) = values {
            if let [r, g, b] = v[..] {
                return ("color", format!("#{r:02X}{g:02X}{b:02X}"));
            }
        }
    }
    if t.contains('\n')
        || ["fn ", "impl ", "const ", "=>", "SELECT ", "curl ", "git "]
            .iter()
            .any(|needle| t.contains(needle))
    {
        return ("code", String::new());
    }
    ("text", String::new())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn history_persists_deduplicates_and_preserves_pins() {
        let path = std::env::temp_dir().join(format!(
            "clippulse-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let store = Store::at(&path).unwrap();
        let add = |text| {
            store
                .add(Clip {
                    text,
                    source: "test",
                    kind: "text",
                    data: &[],
                    format: "",
                    remote: false,
                    width: 0,
                    height: 0,
                })
                .unwrap()
        };
        add("first long query");
        add("first long query");
        let list = store.list("flq", "all", 50).unwrap();
        assert_eq!(list.len(), 1);
        store.change(list[0].id, "alias", "snippet").unwrap();
        store.set("max-items", 2).unwrap();
        add("https://example.test/a");
        add("rgb(255, 0, 3)");
        drop(store);
        let store = Store::at(&path).unwrap();
        let list = store.list("", "all", 50).unwrap();
        assert_eq!(list.len(), 2);
        assert!(list[0].pinned);
        assert_eq!(store.payload(list[0].id).unwrap().text, "first long query");
        assert_eq!(list[1].detail, "#FF0003");
        let mode = fs::metadata(path.join("history.sqlite3"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
        drop(store);
        fs::remove_dir_all(path).unwrap();
    }
}
