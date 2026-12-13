use rusqlite::Connection;
use std::collections::HashMap;

#[derive(Clone, PartialEq)]
struct Link(Vec<u8>, String);

#[derive(Default)]
struct Track {
    last: usize,
    pending: Option<(usize, Link, Option<i64>)>,
    previous: Option<(usize, Link)>,
    first: Option<usize>,
}

const WINDOW: usize = 512;
const DOCS: [&str; 15] = [
    "pdf", "hwp", "hwpx", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "odt", "ods", "odp", "rtf",
    "txt", "csv",
];
const TOOLS: [&str; 3] = ["sdelete.exe", "sdelete64.exe", "sdelete64a.exe"];

fn matches_tool(name: &str, reason: i64) -> bool {
    TOOLS.contains(&name)
        || reason & 0x107 != 0
            && name
                .strip_suffix(".pf")
                .and_then(|file| file.rsplit_once('-'))
                .is_some_and(|(exe, hash)| {
                    TOOLS.contains(&exe)
                        && hash.len() == 8
                        && hash.bytes().all(|b| b.is_ascii_hexdigit())
                })
}

// Evaluate in physical record order before applying the user's time and text filters.
// Only offsets are retained on this session's temporary SQLite connection.
pub(crate) fn prepare(db: &Connection) -> rusqlite::Result<()> {
    if db.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_temp_master WHERE name='investigation')",
        [],
        |r| r.get::<_, bool>(0),
    )? {
        return Ok(());
    }
    let tx = db.unchecked_transaction()?;
    tx.execute_batch("CREATE TEMP TABLE investigation(kind INTEGER, pos INTEGER, PRIMARY KEY(kind,pos)) WITHOUT ROWID")?;
    {
        let mut add = tx.prepare("INSERT INTO temp.investigation VALUES (?1,?2)")?;
        let mut query = tx.prepare(
            "SELECT pos,usn,stamp,reason,file,parent,name,segment,attr FROM records ORDER BY pos",
        )?;
        let mut rows = query.query([])?;
        let mut previous: Option<(i64, i64, Option<i64>)> = None;
        let mut tracks: HashMap<Vec<u8>, Track> = HashMap::new();
        let mut n = 0usize;
        while let Some(row) = rows.next()? {
            n += 1;
            let pos: i64 = row.get(0)?;
            let usn: i64 = row.get(1)?;
            let stamp = row
                .get::<_, Option<i64>>(2)?
                .filter(|v| (1..=2650467743999999999).contains(v));
            let segment: i64 = row.get(7)?;
            if let Some((last_seg, last_usn, last_time)) = previous {
                if last_seg != segment || last_usn >= usn {
                    tracks.clear();
                } else if let (Some(a), Some(b)) = (last_time, stamp)
                    && a - b >= 600_000_000
                {
                    add.execute((2, pos))?;
                }
            }
            previous = Some((segment, usn, stamp));
            if n.is_multiple_of(WINDOW) {
                tracks.retain(|_, v| n - v.last < WINDOW);
            }
            if row
                .get::<_, Option<i64>>(8)?
                .is_none_or(|attr| attr & 16 != 0)
            {
                continue;
            }
            let reason: i64 = row.get(3)?;
            let name = row.get::<_, Option<String>>(6)?.unwrap_or_default();
            let deleted = reason & 0x200 != 0;
            let lower = name.to_ascii_lowercase();
            if deleted
                && lower
                    .rsplit_once('.')
                    .is_some_and(|(_, ext)| DOCS.contains(&ext))
            {
                add.execute((1, pos))?;
            }
            if matches_tool(&lower, reason) {
                add.execute((4, pos))?;
            }
            if tracks.is_empty() && reason != 0x1000 {
                continue;
            }
            let key: Vec<u8> = row.get(4)?;
            if reason & 0x100 != 0 || tracks.get(&key).is_some_and(|t| n - t.last >= WINDOW) {
                tracks.remove(&key);
            }
            if reason == 0x1000 {
                let track = tracks.entry(key).or_default();
                track.pending = Some((n, Link(row.get(5)?, name), stamp));
                track.last = n;
            } else if let Some(track) = tracks.get_mut(&key) {
                let old = track.pending.take();
                if reason == 0x2000
                    && let Some((start, before, when)) = old
                    && before.1 != name
                    && stamp.is_some()
                    && when == stamp
                {
                    track.first = track
                        .previous
                        .as_ref()
                        .filter(|(_, link)| *link == before)
                        .map(|(start, _)| *start);
                    track.previous = Some((start, Link(row.get(5)?, name)));
                    track.last = n;
                } else if deleted {
                    let end = Link(row.get(5)?, name);
                    if track.first.is_some_and(|i| n - i < WINDOW)
                        && track
                            .previous
                            .as_ref()
                            .is_some_and(|(_, link)| *link == end)
                    {
                        add.execute((3, pos))?;
                    }
                    tracks.remove(&key);
                } else if reason & 0x3000 != 0 && reason & 0x80000000 == 0 {
                    tracks.remove(&key);
                }
            }
        }
    }
    tx.commit()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lead_offsets_ignore_directories_and_do_not_cross_segments() -> rusqlite::Result<()> {
        let db = Connection::open_in_memory()?;
        db.execute_batch(
            "CREATE TABLE records(pos,usn,stamp,reason,file,parent,name,segment,attr);
        INSERT INTO records VALUES
        (1,1,700000000,4096,X'01',X'02','file.doc',1,0),
        (2,2,700000000,8192,X'01',X'02','changed',1,0),
        (3,3,1,4096,X'01',X'02','changed',1,0),
        (4,4,1,8192,X'01',X'02','final.PDF',1,0),
        (5,5,2,512,X'01',X'02','final.PDF',1,0),
        (6,6,800000000,256,X'01',X'02','SDELETE64.EXE-A012BCDE.pf',1,0),
        (7,7,1,512,X'01',X'02','ignore.pdf',2,16),
        (8,8,1,256,X'01',X'02','SDELETE.EXE-bad.pf',2,0);",
        )?;
        prepare(&db)?;
        prepare(&db)?;
        let values = db
            .prepare("SELECT pos FROM investigation ORDER BY kind")?
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<Vec<i64>>>()?;
        assert_eq!(values, [5, 3, 5, 6]);
        Ok(())
    }
}
