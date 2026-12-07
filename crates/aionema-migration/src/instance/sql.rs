//! Read fixed projections from ordinary SQLite tables in a private snapshot.
use super::*;
use rusqlite::{Connection, OpenFlags, config::DbConfig, limits::Limit, types::ValueRef};
use std::io::Write;

pub(super) struct Snapshot {
    conn: Connection,
    _dir: tempfile::TempDir,
    tables: BTreeMap<String, bool>,
    remaining_rows: usize,
    remaining_bytes: usize,
}
impl Snapshot {
    pub fn open(bytes: &[u8], out: &mut Intake, max_rows: usize) -> Result<Self> {
        if !bytes.starts_with(b"SQLite format 3\0") || bytes.len() < 100 {
            return Err(bad("invalid MaiBot SQLite snapshot"));
        }
        let size = u16::from_be_bytes([bytes[16], bytes[17]]);
        let page_size = if size == 1 { 65536 } else { usize::from(size) };
        let pages = u32::from_be_bytes(bytes[28..32].try_into().expect("SQLite header")) as usize;
        if !(512..=65536).contains(&page_size)
            || !page_size.is_power_of_two()
            || bytes.len() % page_size != 0
            || bytes[24..28] != bytes[92..96]
            || pages != bytes.len() / page_size
        {
            return Err(bad(
                "incomplete SQLite snapshot or inconsistent database header",
            ));
        }
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("snapshot.db");
        std::fs::File::create(&path)?.write_all(bytes)?;
        let conn = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        conn.set_db_config(DbConfig::SQLITE_DBCONFIG_DEFENSIVE, true)?;
        conn.set_limit(Limit::SQLITE_LIMIT_LENGTH, 4 * 1024 * 1024)?;
        conn.set_limit(Limit::SQLITE_LIMIT_COLUMN, 256)?;
        conn.set_limit(Limit::SQLITE_LIMIT_ATTACHED, 0)?;
        conn.execute_batch(
            "PRAGMA trusted_schema=OFF; PRAGMA query_only=ON; PRAGMA cell_size_check=ON;",
        )?;
        let mut tables = BTreeMap::new();
        let mut stmt = conn.prepare(
            "SELECT name, type='table' AND upper(substr(ltrim(sql),1,13))='CREATE TABLE '
             FROM sqlite_schema WHERE type IN ('table','view') ORDER BY name LIMIT 1025",
        )?;
        let mut rows = stmt.query([])?;
        while let Some(row) = rows.next()? {
            let name: String = row.get(0)?;
            if tables.len() >= 1024 || name.len() > 256 {
                return Err(bad("SQLite inventory exceeds limit"));
            }
            if !TABLES.contains(&name.as_str()) {
                out.note("inventory_only_table", &name);
            }
            tables.insert(name, row.get(1)?);
        }
        drop(rows);
        drop(stmt);
        if !tables.contains_key("mai_messages") && !tables.contains_key("chat_sessions") {
            return Err(bad("unrecognized MaiBot SQLite schema"));
        }
        Ok(Self {
            conn,
            _dir: dir,
            tables,
            remaining_rows: max_rows.min(50_000),
            remaining_bytes: 64 * 1024 * 1024,
        })
    }
    pub fn rows(
        &mut self,
        out: &mut Intake,
        table: &'static str,
        required: &[&str],
        optional: &[&str],
    ) -> Result<Vec<Value>> {
        // Every table and column name supplied by the caller is a literal from this adapter.
        if self.tables.get(table) != Some(&true) {
            out.note("missing_or_unsupported_table", table);
            return Ok(vec![]);
        }
        let mut info = self
            .conn
            .prepare("SELECT name,hidden,pk FROM pragma_table_xinfo(?)")?;
        let mut schema = info.query([table])?;
        let mut cols = BTreeSet::new();
        let mut pk = vec![];
        while let Some(row) = schema.next()? {
            let name: String = row.get(0)?;
            if row.get::<_, i64>(1)? != 0 {
                out.note("unsupported_generated_columns", table);
                return Ok(vec![]);
            }
            if row.get::<_, i64>(2)? > 0 {
                pk.push(name.clone());
            }
            cols.insert(name);
        }
        if pk != [required[0]] || !required.iter().all(|field| cols.contains(*field)) {
            out.note("unsupported_table_schema", table);
            return Ok(vec![]);
        }
        let fields: Vec<_> = required.iter().chain(optional).copied().collect();
        let selected = fields
            .iter()
            .map(|f| {
                if cols.contains(*f) {
                    format!("\"{f}\"")
                } else {
                    "NULL".into()
                }
            })
            .collect::<Vec<_>>()
            .join(",");
        let query = format!(
            "SELECT {selected} FROM \"{table}\" NOT INDEXED ORDER BY \"{}\" LIMIT ?",
            required[0]
        );
        let mut stmt = self.conn.prepare(&query)?;
        let mut rows = stmt.query([self.remaining_rows as i64 + 1])?;
        let mut values = vec![];
        while let Some(row) = rows.next()? {
            self.remaining_rows = self
                .remaining_rows
                .checked_sub(1)
                .ok_or_else(|| bad("SQLite source exceeds adapter row limit"))?;
            let mut item = serde_json::Map::new();
            for (i, &f) in fields.iter().enumerate() {
                let value = row.get_ref(i)?;
                let size = match value {
                    ValueRef::Text(s) | ValueRef::Blob(s) => s.len(),
                    _ => 8,
                };
                self.remaining_bytes = self
                    .remaining_bytes
                    .checked_sub(size)
                    .ok_or_else(|| bad("selected SQLite data exceeds 64 MiB"))?;
                let v = match value {
                    ValueRef::Null => Value::Null,
                    ValueRef::Integer(x) => json!(x),
                    ValueRef::Real(x) => json!(x),
                    ValueRef::Text(s) if f != "raw_content" => {
                        if s.len() > 256 * 1024 {
                            return Err(bad("SQLite text field exceeds 256 KiB"));
                        }
                        json!(std::str::from_utf8(s).map_err(|_| bad("SQLite text must be UTF-8"))?)
                    }
                    ValueRef::Blob(s) if f == "raw_content" => {
                        json!({"sha256":sha(s),"bytes":s.len(),"text":plain::decode(s)})
                    }
                    _ => return Err(bad("unexpected SQLite field type")),
                };
                item.insert(f.into(), v);
            }
            values.push(Value::Object(item));
        }
        Ok(values)
    }
}
