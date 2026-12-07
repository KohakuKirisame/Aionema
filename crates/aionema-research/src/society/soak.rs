//! Paced, restartable wall-clock experiments on dedicated synthetic ledgers.
use super::{
    DAY, FIXTURE, LabResult, LifeId, policy,
    world::{Arena, StepClock, wall_ms},
};
use rusqlite::{Connection, OpenFlags, params};
use serde::Serialize;
use std::io::ErrorKind;
use std::path::Path;
use std::time::{Duration, Instant};

const APP: i64 = 0x41534f43;
fn journal(dir: &Path, read_only: bool) -> LabResult<Connection> {
    let file = dir.join("society-run.db");
    let flags = if read_only {
        OpenFlags::SQLITE_OPEN_READ_ONLY
    } else {
        OpenFlags::SQLITE_OPEN_READ_WRITE
    };
    let db = Connection::open_with_flags(file, flags)?;
    db.busy_timeout(Duration::from_secs(5))?;
    let app: i64 = db.pragma_query_value(None, "application_id", |r| r.get(0))?;
    if app != APP {
        return Err("directory does not contain a society experiment".into());
    }
    Ok(db)
}
fn exclusive(dir: &Path) -> LabResult<Connection> {
    let conn = Connection::open(dir.join("runner.lock"))?;
    conn.busy_timeout(Duration::ZERO)?;
    conn.execute_batch("BEGIN IMMEDIATE")
        .map_err(|_| "another runner owns this experiment")?;
    Ok(conn)
}
#[derive(Serialize)]
pub struct Status {
    pub fixture: String,
    pub phase: String,
    pub started_unix_ms: i64,
    pub duration_seconds: i64,
    pub cycle_seconds: i64,
    pub last_sample_unix_ms: i64,
    pub measured_process_ms: i64,
    pub longest_sample_gap_ms: i64,
    pub launches: i64,
    pub completed_cycles: i64,
    pub inflight_cycles: i64,
    pub interrupted_cycles: i64,
    pub missed_slots: i64,
    pub reconciled_receipts: i64,
    pub unresolved_receipts: i64,
    pub life_ids: Option<[LifeId; 2]>,
    pub latest_cycle: Option<serde_json::Value>,
    pub resource_samples: i64,
    pub wall_window_ms: i64,
    pub uninterrupted_window_observed: bool,
}
fn read(db: &Connection) -> LabResult<Status> {
    let sql = "SELECT run.*,
        (SELECT count(*) FROM cycles WHERE phase='complete') AS completed,
        (SELECT count(*) FROM cycles WHERE phase='interrupted') AS interrupted,
        (SELECT count(*) FROM cycles WHERE phase='started') AS inflight,
        (SELECT result FROM cycles WHERE phase='complete' ORDER BY number DESC LIMIT 1) AS latest,
        (SELECT count(*) FROM resources) AS samples
        FROM run WHERE id=1";
    let (mut measured, ids, latest) = db.query_row(sql, [], |row| {
        let status = Status {
            fixture: row.get("fixture")?,
            phase: row.get("phase")?,
            started_unix_ms: row.get("started")?,
            duration_seconds: row.get("duration")?,
            cycle_seconds: row.get("cadence")?,
            last_sample_unix_ms: row.get("last_sample")?,
            measured_process_ms: row.get("observed")?,
            longest_sample_gap_ms: row.get("longest_gap")?,
            launches: row.get("launches")?,
            completed_cycles: row.get("completed")?,
            interrupted_cycles: row.get("interrupted")?,
            inflight_cycles: row.get("inflight")?,
            reconciled_receipts: row.get("reconciled")?,
            unresolved_receipts: row.get("unresolved")?,
            missed_slots: row.get("missed")?,
            resource_samples: row.get("samples")?,
            wall_window_ms: 0,
            uninterrupted_window_observed: false,
            life_ids: None,
            latest_cycle: None,
        };
        Ok((
            status,
            row.get::<_, Option<String>>("ids")?,
            row.get::<_, Option<String>>("latest")?,
        ))
    })?;
    measured.life_ids = ids.as_deref().map(serde_json::from_str).transpose()?;
    measured.latest_cycle = latest.as_deref().map(serde_json::from_str).transpose()?;
    measured.wall_window_ms = measured
        .last_sample_unix_ms
        .saturating_sub(measured.started_unix_ms)
        .max(0);
    measured.uninterrupted_window_observed = measured.phase == "complete"
        && measured.launches == 1
        && measured.missed_slots == 0
        && measured.interrupted_cycles == 0
        && measured.longest_sample_gap_ms <= 62_000
        && measured.measured_process_ms + 100 >= measured.duration_seconds * 1000;
    Ok(measured)
}

pub fn status(dir: &Path) -> LabResult<Status> {
    read(&journal(dir, true)?)
}
pub fn stop(dir: &Path) -> LabResult<Status> {
    let db = journal(dir, false)?;
    // The durable stop request also fences both native ledgers, including a decision already in flight.
    db.execute(
        "UPDATE run SET phase='stopped' WHERE id=1 AND phase IN ('ready','running')",
        [],
    )?;
    let st = read(&db)?;
    if st.phase == "stopped" {
        if let Some(ids) = st.life_ids {
            Arena::open(dir, ids)?.stop(StepClock::wall())?;
        }
    }
    read(&db)
}
fn manifest() -> LabResult<String> {
    Ok(serde_json::to_string(&(
        super::fingerprint(),
        policy::fit().policy,
        41,
    ))?)
}
fn create_schema(db: &Connection, duration: i64, cadence: i64) -> LabResult<()> {
    db.execute_batch("BEGIN IMMEDIATE;
      CREATE TABLE run(id INTEGER PRIMARY KEY,fixture TEXT NOT NULL,manifest TEXT NOT NULL,phase TEXT NOT NULL,started INTEGER NOT NULL,duration INTEGER NOT NULL,cadence INTEGER NOT NULL,
        next_at INTEGER NOT NULL,seq INTEGER NOT NULL DEFAULT 0,observed INTEGER NOT NULL DEFAULT 0,last_sample INTEGER NOT NULL,longest_gap INTEGER NOT NULL DEFAULT 0,
        launches INTEGER NOT NULL DEFAULT 0,missed INTEGER NOT NULL DEFAULT 0,reconciled INTEGER NOT NULL DEFAULT 0,unresolved INTEGER NOT NULL DEFAULT 0,ids TEXT);
      CREATE TABLE cycles(number INTEGER PRIMARY KEY,scheduled INTEGER NOT NULL,started INTEGER NOT NULL,phase TEXT NOT NULL,result TEXT);
      CREATE TABLE resources(n INTEGER PRIMARY KEY,recorded INTEGER NOT NULL,rss_bytes INTEGER,storage TEXT NOT NULL);")?;
    let at = wall_ms();
    db.pragma_update(None, "application_id", APP)?;
    db.execute("INSERT INTO run(id,fixture,phase,started,duration,cadence,next_at,last_sample,manifest)VALUES(1,?1,'ready',?2,?3,?4,?2,?2,?5)",params![FIXTURE,at,duration,cadence,manifest()?])?;
    db.execute_batch("COMMIT")?;
    Ok(())
}
pub fn start(dir: &Path, duration: i64, cadence: i64) -> LabResult<Status> {
    if duration <= 0 || duration > 365 * 86_400 || cadence <= 0 || cadence > duration {
        return Err(
            "choose a positive duration up to a year and a cycle interval within that duration"
                .into(),
        );
    }
    match std::fs::create_dir(dir) {
        Ok(()) => {}
        Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
        Err(e) => return Err(e.into()),
    };
    // A new run cannot absorb unrelated databases. An interrupted initialization may leave the owner file and an empty journal.
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        if !matches!(
            entry.file_name().to_str(),
            Some("runner.lock" | "society-run.db" | "society-run.db-journal")
        ) {
            return Err(
                "choose a new run directory; use --soak-resume for an existing experiment".into(),
            );
        }
    }
    let guard = exclusive(dir)?;
    let path = dir.join("society-run.db");
    let db = Connection::open(path)?;
    if db.query_row("SELECT count(*) FROM sqlite_schema", [], |r| {
        r.get::<_, i64>(0)
    })? != 0
    {
        return Err("experiment already exists; use --soak-resume".into());
    }
    create_schema(&db, duration, cadence)?;
    drive(dir, db, guard)
}
pub fn resume(dir: &Path) -> LabResult<Status> {
    let db = journal(dir, false)?;
    let guard = exclusive(dir)?;
    let state = read(&db)?;
    if state.phase == "complete" || state.phase == "stopped" {
        return Ok(state);
    }
    drive(dir, db, guard)
}
fn sample(db: &Connection, arena: &Arena, since: &mut Instant) -> LabResult<()> {
    let now = wall_ms();
    let raw_elapsed = since.elapsed().as_millis() as u64;
    let elapsed = raw_elapsed.min(62_000) as i64;
    let storage = serde_json::to_string(&arena.verify()?)?;
    let tx = db.unchecked_transaction()?;
    tx.execute(
        "INSERT INTO resources(recorded,rss_bytes,storage) VALUES(?1,?2,?3)",
        params![
            now,
            super::rss().and_then(|v| i64::try_from(v).ok()),
            storage
        ],
    )?;
    tx.execute("UPDATE run SET observed=observed+?1,longest_gap=max(longest_gap,?2-last_sample),last_sample=max(last_sample,?2) WHERE id=1",params![elapsed,now])?;
    tx.commit()?;
    *since += Duration::from_millis(raw_elapsed);
    Ok(())
}
fn drive(dir: &Path, db: Connection, _guard: Connection) -> LabResult<Status> {
    let now = wall_ms();
    let begin = read(&db)?;
    let frozen: String = db.query_row("SELECT manifest FROM run WHERE id=1", [], |r| r.get(0))?;
    if begin.fixture != FIXTURE || frozen != manifest()? {
        return Err("the recorded workload differs from this build".into());
    }
    let end = begin.started_unix_ms + begin.duration_seconds * 1000;
    let cadence = begin.cycle_seconds * 1000;
    if now < begin.last_sample_unix_ms {
        return Err("wall clock precedes the last recorded sample".into());
    }
    // Reserve a new process epoch before any observations. An interrupted cycle is never rerun.
    db.execute(
        "UPDATE cycles SET phase='interrupted' WHERE phase='started'",
        [],
    )?;
    if db.execute("UPDATE run SET phase='running',launches=launches+1 WHERE id=1 AND phase IN ('ready','running')",[])?==0{return read(&db);}
    let mut arena = if let Some(ids) = begin.life_ids {
        Arena::open(dir, ids)?
    } else {
        let arena = Arena::birth(dir, &policy::fit().policy, now)?;
        db.execute(
            "UPDATE run SET ids=?1 WHERE id=1",
            [serde_json::to_string(&arena.ids())?],
        )?;
        arena
    };
    if begin.phase == "running" && begin.life_ids.is_some() {
        let (confirmed, unresolved) = arena.fence_interrupted(StepClock::wall())?;
        db.execute(
            "UPDATE run SET reconciled=reconciled+?1,unresolved=?2 WHERE id=1",
            params![confirmed, unresolved],
        )?;
    }
    let mut since = Instant::now();
    sample(&db, &arena, &mut since)?;
    loop {
        let now = wall_ms();
        let (phase, due, seq, last): (String, i64, u32, i64) = db.query_row(
            "SELECT phase,next_at,seq,last_sample FROM run WHERE id=1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )?;
        if phase == "stopped" || now >= end {
            arena.stop(StepClock::wall())?;
            sample(&db, &arena, &mut since)?;
            let unsampled = if due < end {
                (end - due + cadence - 1) / cadence
            } else {
                0
            };
            db.execute(
                "UPDATE run SET phase='complete',missed=missed+?1 WHERE id=1 AND phase='running'",
                [unsampled],
            )?;
            return read(&db);
        }
        if now < last {
            return Err("wall clock moved behind the last recorded sample".into());
        }
        if now >= due {
            let skipped = (now - due) / cadence;
            let slot = due + skipped * cadence;
            let tx = db.unchecked_transaction()?;
            if tx.execute("UPDATE run SET next_at=?1,seq=seq+1,missed=missed+?2 WHERE id=1 AND phase='running'",params![slot+cadence,skipped])?==0{continue;}
            tx.execute(
                "INSERT INTO cycles(number,scheduled,started,phase)VALUES(?1,?2,?3,'started')",
                params![seq, slot, now],
            )?;
            tx.commit()?;
            let result = arena.cycle(
                seq,
                ((now - begin.started_unix_ms) / DAY) as u32,
                41,
                StepClock::wall(),
            );
            let state: String =
                db.query_row("SELECT phase FROM run WHERE id=1", [], |r| r.get(0))?;
            if state == "stopped" {
                db.execute(
                    "UPDATE cycles SET phase='interrupted' WHERE number=?1",
                    [seq],
                )?;
                continue;
            }
            let row = result?;
            db.execute(
                "UPDATE cycles SET phase='complete',result=?1 WHERE number=?2",
                params![serde_json::to_string(&row)?, seq],
            )?;
            sample(&db, &arena, &mut since)?;
        } else {
            if since.elapsed() >= Duration::from_secs(60) {
                sample(&db, &arena, &mut since)?;
            }
            let ms = (due.min(end) - now).clamp(1, 1000);
            std::thread::sleep(Duration::from_millis(ms as u64));
        }
    }
}
