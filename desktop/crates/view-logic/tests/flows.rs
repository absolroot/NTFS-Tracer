use anyhow::Result;
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};
use view_logic::*;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}
fn fixture(dir: &Path) -> PathBuf {
    let path = dir.join("$J");
    assert!(
        Command::new("python")
            .arg(root().join("tools/fixture.py"))
            .arg(&path)
            .status()
            .unwrap()
            .success()
    );
    path
}
#[test]
fn period_reference_path_and_export_share_one_filter() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let j = Journal::open(&fixture(tmp.path()), &Cancel::default())?;
    let b = Boundary {
        day: "2026-01-15".into(),
        time: "22:00:04".into(),
    };
    let mut c = Conditions {
        bounds: [b.clone(), b],
        offset_minutes: 540,
        file: reference_number("0x100000000002A")?,
        parent: reference_number("281474976710661")?,
        path: "/REPORT".into(),
        ..Default::default()
    };
    let mut q = Query {
        conditions: c.clone().into(),
        limit: 1,
        ..Default::default()
    };
    let first = j.search(&q)?;
    assert_eq!(first.total, 2);
    assert_eq!(first.rows[0].usn, 38944);
    q.order("usn");
    let last = j.anchored(&q, Some(first.rows[0].pos))?;
    assert_eq!((last.start, last.rows[0].usn), (1, 38944));
    let csv = tmp.path().join("matching.csv");
    j.export(&q, None, &csv)?;
    let usns = csv::Reader::from_path(csv)?
        .records()
        .map(|r| r.unwrap()[3].to_owned())
        .collect::<Vec<_>>();
    assert_eq!(usns, ["38848", "38944"]);
    c.path = "report-final.docx".into();
    q.conditions = c.clone().into();
    assert_eq!(j.search(&q)?.total, 1);
    c.bounds[0].time = "22:00:04.0000001".into();
    q.conditions = c.into();
    assert_eq!(j.search(&q)?.total, 0);
    Ok(())
}

#[test]
fn nearby_csv_includes_the_start_and_excludes_the_end() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let j = Journal::open(&fixture(dir.path()), &Cancel::default())?;
    let q = Query {
        nearby: Some(Neighborhood {
            position: 0x9820,
            radius: 1,
        }),
        limit: 2,
        ..Default::default()
    };
    let page = j.anchored(&q, Some(0x9820))?;
    assert_eq!(
        (
            page.total,
            page.distinct_files,
            page.start,
            page.rows[0].usn
        ),
        (3, Some(2), 2, 38944)
    );
    let dest = dir.path().join("nearby.csv");
    j.export(
        &Query {
            start: page.start,
            ..q.clone()
        },
        None,
        &dest,
    )?;
    let usns = csv::Reader::from_path(dest)?
        .records()
        .map(|r| r.unwrap()[3].to_owned())
        .collect::<Vec<_>>();
    assert_eq!(usns, ["38760", "38848", "38944"]);
    assert!(
        j.search(&Query {
            nearby: Some(Neighborhood {
                position: 0x9820,
                radius: 25
            }),
            ..q
        })
        .is_err()
    );
    Ok(())
}

#[test]
fn journal_round_trip() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let path = fixture(tmp.path());
    let before = fs::read(&path)?;
    let mut nt = Journal::open(&path, &Cancel::default())?;
    assert_eq!(nt.info.total, 393);
    assert_eq!(
        nt.info.sources[0].sha256,
        format!("{:x}", Sha256::digest(&before))
    );
    let mut q = Query {
        text: "report".into(),
        ..Default::default()
    };
    let page = nt.search(&q)?;
    assert_eq!(page.total, 29);
    let x = page.rows.iter().find(|r| r.usn == 38944).unwrap();
    let h = nt.history(x)?;
    assert_eq!(h.len(), 4);
    assert_eq!(h.iter().map(|a| a.sources.len()).sum::<usize>(), 5);
    let changes = nt.comparison(&h[2])?;
    assert_eq!(changes.fields[0].key, "FileName");
    assert_eq!(changes.fields[0].equal, Some(false));
    assert_eq!(changes.fields[1].equal, Some(true));
    assert_eq!(changes.fields[2].equal, Some(false));
    assert_eq!(changes.selected(0, 0).unwrap().offset(), 0x97fc);
    assert_eq!(changes.selected(0, 1).unwrap().offset(), 0x985c);
    assert_eq!(
        changes.selected(1, 0).unwrap().selected(),
        changes.selected(1, 1).unwrap().selected()
    );
    assert!(nt.comparison(&h[0]).is_err());
    let mut wrong = h[2].clone();
    wrong.sources[0].file[0] ^= 1;
    assert!(nt.comparison(&wrong).is_err());
    let pair = &h[2].sources;
    assert_eq!(pair[0].usn, 38848);
    assert_eq!(pair[0].pos, 0x97c0);
    assert_eq!(pair[1].pos, 0x9820);
    let mut e = nt.evidence(&pair[1])?;
    assert_eq!((e.offset(), e.length), (0x985c, 34));
    assert_eq!(
        e.selected(),
        "report-final.docx"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect::<Vec<_>>()
    );
    assert!(e.select(0x981f, 1).is_err() && e.select(0x985c, 35 + 2).is_err());
    assert_eq!(nt.evidence(&pair[0])?.offset(), 0x97fc);
    let mut bad = pair.clone();
    bad[1].segment += 1;
    assert_eq!(group(bad).len(), 2);
    let csv = tmp.path().join("all.csv");
    nt.export(&q, None, &csv)?;
    assert!(nt.export(&q, None, &csv).is_err());
    let positions = csv::Reader::from_path(&csv)?
        .records()
        .map(|r| r.unwrap()[1].parse::<u64>().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(
        positions,
        page.rows.iter().map(|r| r.pos).collect::<Vec<_>>()
    );
    let history = tmp.path().join("file.csv");
    nt.export(&q, Some(x), &history)?;
    assert_eq!(csv::Reader::from_path(history)?.records().count(), 5);
    q.text = "draft".into();
    q.files = true;
    let matched = nt.search(&q)?;
    assert_eq!(matched.rows[0].file, x.file);
    q.aliases = false;
    assert_eq!(nt.search(&q)?.total, 0);
    assert_eq!(fs::read(path)?, before);
    Ok(())
}

#[test]
fn page_order_does_not_change_csv_scope() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let mut journal = Journal::open(&fixture(tmp.path()), &Cancel::default())?;
    let mut q = Query {
        text: "report".into(),
        limit: 5,
        start: 5,
        ..Default::default()
    };
    let page = journal.search(&q)?;
    let selected = &page.rows[1];
    for order in ["usn+", "usn-", ""] {
        q.order("usn");
        assert_eq!(q.sort, order);
        let page = journal.anchored(&q, Some(selected.pos))?;
        assert!(page.rows.iter().any(|r| r.pos == selected.pos));
        assert_eq!(journal.evidence(selected)?.base, selected.pos);
        let output = tmp.path().join(format!("records-{order}.csv"));
        journal.export(&q, None, &output)?;
        let mut csv = csv::Reader::from_path(output)?;
        let saved = csv
            .records()
            .map(|row| row.unwrap()[1].parse::<u64>().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(saved.len(), 29);
        assert_eq!(
            &saved[page.start..page.start + page.rows.len()],
            page.rows.iter().map(|r| r.pos).collect::<Vec<_>>()
        );
    }
    Ok(())
}

#[test]
fn raw_reference_is_not_a_path_when_parent_history_conflicts() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let path = fixture(tmp.path());
    let mut b = fs::read(&path)?;
    let parent = ((1u64 << 48) + 100).to_le_bytes();
    let mut offset = 0;
    let mut dir_offsets = Vec::new();
    while offset < b.len() {
        let len = u32::from_le_bytes(b[offset..offset + 4].try_into()?) as usize;
        if b[offset + 8..offset + 16] == parent {
            b[offset + 52..offset + 56].copy_from_slice(&16u32.to_le_bytes());
            dir_offsets.push(offset);
        }
        if offset == 0x9820 {
            b[offset + 16..offset + 24].copy_from_slice(&parent);
        }
        offset += len;
    }
    fs::write(&path, &b)?;
    let query = Query {
        usn: Some(38944),
        reasons: 0x3000,
        ..Query::default()
    };
    {
        let j = Journal::open(&path, &Cancel::default())?;
        let found = j.search(&query)?;
        assert_eq!(found.total, 1);
        assert_eq!(found.rows[0].path(), r"\report-001.xlsx\report-final.docx");
        assert_eq!(found.rows[0].resolved.directory_offsets.len(), 1);
        assert_eq!(
            j.search(&Query {
                reasons: 0x200,
                ..query.clone()
            })?
            .total,
            0
        );
    }
    let pos = dir_offsets[2];
    b[pos + 24..pos + 32].copy_from_slice(&39040i64.to_le_bytes());
    b[pos + 60] = b'Q';
    fs::write(&path, b)?;
    let j = Journal::open(&path, &Cancel::default())?;
    let row = &j.search(&query)?.rows[0];
    assert_eq!(&*row.resolved.basis, "상위 폴더 미상");
    assert!(row.resolved.notes[0].contains("서로 다릅니다"));
    let document = row.json();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&document)?,
        serde_json::to_value(row)?
    );
    assert!(document.contains(&format!(r#""file": {:?}"#, row.file)));
    Ok(())
}

#[test]
fn tracker_storage_sort_search_order_and_export() -> Result<()> {
    let dir = tempfile::tempdir()?;
    assert!(
        Command::new("python")
            .arg("-B")
            .arg(root().join("tools/tracker_fixture.py"))
            .arg(dir.path())
            .status()?
            .success()
    );
    let file = dir.path().join("Tracker.db");
    let before = fs::read(&file)?;
    let cancel = Cancel::default();
    let db = LogIndex::open(&file, Analysis::Tracker, &cancel)?;
    assert_eq!(db.tables.len(), 2);
    let mut q = LogQuery {
        column: 1,
        by_value: true,
        order: -1,
        text: "abcd".into(),
        ..Default::default()
    };
    db.locate_tracker(&mut q, 103)?;
    assert_eq!(q.start, 100);
    let page = db.page(&q)?;
    assert_eq!(page.total, 203);
    assert_eq!(page.rows[0].at, 103);
    assert_eq!(
        page.rows[0].types,
        ["TEXT", "INTEGER", "NULL", "TEXT", "BLOB", "REAL"]
    );
    assert!(page.rows[0].fields[3].1.is_empty());
    assert_eq!(view_logic::tracker_display("TEXT", ""), "빈 문자열");
    let out = dir.path().join("all.csv");
    assert_eq!(db.csv(&q, &out, &cancel)?, 203);
    assert!(db.csv(&q, &out, &cancel).is_err());
    let mut csv = csv::Reader::from_path(&out)?;
    let rows = csv.records().collect::<csv::Result<Vec<_>>>()?;
    assert_eq!(&rows[100][1], "103");
    assert_eq!(&rows[202][1], "1");
    assert_eq!(&rows[100][2], "");
    assert_eq!(&rows[100][3], "");
    assert_eq!(&rows[100][4], "ABCD");
    let other = db.page(&LogQuery {
        table: 1,
        ..Default::default()
    })?;
    assert!(other.rows[0].fields[1].1.is_empty());
    assert_eq!(view_logic::tracker_display("BLOB", ""), "0바이트");
    assert_eq!(fs::read(file)?, before);
    let text = LogIndex::open(&dir.path().join("Tracker.csv"), Analysis::Tracker, &cancel)?;
    assert_eq!(text.tables[0].labels[2], "Path (열 3)");
    assert_eq!(text.tables[0].labels[3], "열 4 (이름 없음)");
    let results = text.page(&LogQuery::default())?;
    assert_eq!(results.rows[0].fields[3].1, "notes\narchive");
    assert_eq!(results.rows[1].types[2], "TEXT");
    let tsv = dir.path().join("case.tsv");
    fs::write(&tsv, "이름\t숫자\n가\t12\n")?;
    let tab = LogIndex::open(&tsv, Analysis::Tracker, &cancel)?;
    assert_eq!(tab.page(&LogQuery::default())?.rows[0].fields[1].1, "12");
    fs::write(dir.path().join("Tracker.db-wal"), b"pending")?;
    assert!(LogIndex::open(&dir.path().join("Tracker.db"), Analysis::Tracker, &cancel).is_err());
    Ok(())
}

#[test]
fn physical_log_coordinates_filter_and_export_are_stable() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("$LogFile");
    assert!(
        Command::new("python")
            .arg(root().join("tools/tx_fixture.py"))
            .arg(&path)
            .status()?
            .success()
    );
    let journal = fixture(dir.path());
    let cancel = Cancel::default();
    let clock = LogIndex::open(
        &path.with_file_name("Clock.usn"),
        Analysis::JournalTime,
        &cancel,
    )?;
    assert_eq!(clock.total, 1);
    for text in ["note-0.txt", "note-1.txt", "0x0", "0x50"] {
        let q = LogQuery {
            text: text.into(),
            ..Default::default()
        };
        let matches = clock.page(&q)?;
        assert_eq!(matches.total, 1);
        let row = &matches.rows[0];
        assert_eq!(row.at, 80);
        assert_eq!(row.key, "−60.0000000초");
        let spans = clock.spans(row)?;
        assert_eq!(spans[0].bytes.base, 32);
        assert_eq!(spans[1].bytes.base, 112);
    }
    let saved = dir.path().join("time.csv");
    assert_eq!(clock.csv(&LogQuery::default(), &saved, &cancel)?, 1);
    assert!(fs::read_to_string(saved)?.contains("-600000000"));
    for kind in [
        Analysis::Transactions,
        Analysis::LogPages,
        Analysis::JournalFragments,
    ] {
        let input = if kind == Analysis::JournalFragments {
            &journal
        } else {
            &path
        };
        let db = LogIndex::open(input, kind, &cancel)?;
        let mut q = LogQuery::default();
        let first = db.page(&q)?;
        let expected = if kind == Analysis::JournalFragments {
            // The fixture starts with USN zero, valid for indexing but excluded by the carver.
            assert!(first.rows.iter().all(|r| r.key != "0" && r.at != 0));
            392
        } else {
            2
        };
        assert_eq!(first.total, expected);
        let first_entry = &first.rows[0];
        if kind == Analysis::Transactions {
            let saved = dir.path().join("tx.ntfs-case");
            Investigation::log(&db, &q, Some(first_entry.at), true)?.save(&saved)?;
            let state = Investigation::load(&saved)?;
            let (kind, query) = state.log.as_ref().unwrap();
            let restored = LogIndex::open(&state.paths()[0], *kind, &cancel)?;
            assert_eq!(restored.hash, state.digest());
            assert_eq!(restored.page(query)?.rows[0].at, state.position.unwrap());
            assert_eq!(state.tab, 2);
        }
        let bytes = fs::read(input)?;
        assert_eq!(format!("{:x}", Sha256::digest(&bytes)), db.hash);
        if kind != Analysis::JournalFragments {
            let head = kind == Analysis::LogPages;
            if head {
                assert_eq!(first_entry.at, 34 * 4096);
                assert_eq!(first_entry.title, "usa_ok");
                assert_eq!(&db.raw(first_entry, 0)?.bytes[..4], b"RCRD");
                q.headers = true;
            } else {
                assert_eq!(first_entry.title, "SetNewAttributeSizes");
                let mut changes = db.page(&LogQuery {
                    headers: true,
                    ..Default::default()
                })?;
                assert_eq!(changes.total, 1);
                let row = &mut changes.rows[0];
                let fragments = db.spans(row)?;
                assert_eq!(fragments.len(), 2);
                assert_eq!(fragments[0].bytes.offset(), 0x23098);
                assert_eq!(fragments[1].bytes.offset(), 0x23090);
                assert_eq!(
                    fragments[1].bytes.selected(),
                    &133537680000000000u64.to_le_bytes()
                );
                row.times.as_mut().unwrap().positions[0][0] ^= 8;
                assert!(db.spans(row).is_err());
            }
            q.text = "0000000000024408".into();
            let filtered = db.page(&q)?;
            assert_eq!(filtered.total, 1);
            let item = &filtered.rows[0];
            assert_eq!(item.at, 34 * 4096 + 64);
            assert_eq!(&db.raw(item, 0)?.bytes[..8], &0x24408u64.to_le_bytes());
            assert!(!db.detail(item)?.is_empty());
            q.text.clear();
        }
        q.order = -1;
        let out = dir.path().join(format!("{kind:?}.csv"));
        assert_eq!(db.csv(&q, &out, &cancel)?, expected);
        let rows = csv::Reader::from_path(&out)?
            .records()
            .collect::<std::result::Result<Vec<_>, _>>()?;
        assert_eq!(rows.len(), expected);
        if expected > 100 {
            q.start = LOG_LIMIT;
        }
        let page = db.page(&q)?;
        for (i, item) in page.rows.iter().enumerate() {
            assert_eq!(rows[q.start + i][3].parse::<u64>()?, item.at);
            assert_eq!(&rows[q.start + i][1], db.hash);
            let raw = db.raw(item, 0)?;
            assert_eq!(raw.bytes, bytes[item.at as usize..][..raw.bytes.len()]);
        }
        assert!(db.csv(&q, &out, &cancel).is_err());
        let saved = fs::read(&out)?;
        let abort = Cancel::default();
        abort.stop();
        assert!(LogIndex::open(input, kind, &abort).is_err());
        assert_eq!(fs::read(out)?, saved);
    }
    Ok(())
}

#[test]
fn index_modes_preserve_sources_and_refuse_stale_reuse() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    assert!(
        Command::new("python")
            .arg("-B")
            .arg(root().join("tools/snapshot_fixture.py"))
            .arg(tmp.path())
            .status()?
            .success()
    );
    let paths = vec![tmp.path().join("$J"), tmp.path().join("$MFT")];
    let target = tmp.path().join("indices");
    fs::create_dir(&target)?;
    let mut old: Option<Vec<Source>> = None;
    let cancel = Cancel::default();
    let mut plan = IndexPlan {
        mode: IndexMode::Sequential,
        folder: Some(target.clone()),
    };
    for mode in [IndexMode::Sequential, IndexMode::Parallel, IndexMode::Auto] {
        plan.mode = mode;
        let db = Session::open_with_plan(Product::Ntfs, &paths, &plan, &cancel)?;
        let info = db.manifest();
        assert!(plan.same_inputs(&paths, &info.sources, &cancel)?);
        assert!(!plan.same_inputs(&paths[..1], &info.sources, &cancel)?);
        if let Some(previous) = &old {
            assert!(plan.same_inputs(&paths, previous, &cancel)?);
        }
        old = Some(info.sources.clone());
        let mut dirs = fs::read_dir(&target)?;
        let dir = dirs.next().unwrap()?.path();
        assert!(dir.join("usn.db").exists() && dir.join("mft.db").exists());
        assert!(dirs.next().is_none());
        drop(db);
        assert_eq!(fs::read_dir(&target)?.count(), 0);
    }
    let mut bytes = fs::read(&paths[0])?;
    bytes[27] ^= 1;
    fs::write(&paths[0], bytes)?;
    assert!(!plan.same_inputs(&paths, &old.unwrap(), &cancel)?);
    Ok(())
}

#[test]
fn standalone_mft_retains_aliases_offsets_sort_and_export() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    assert!(
        Command::new("python")
            .arg("-B")
            .arg(root().join("tools/snapshot_fixture.py"))
            .arg(tmp.path())
            .status()?
            .success()
    );
    let path = tmp.path().join("$MFT");
    let input = fs::read(&path)?;
    let Session::Mft(mut m) = Session::open(
        Product::Ntfs,
        std::slice::from_ref(&path),
        &Cancel::default(),
    )?
    else {
        unreachable!()
    };
    assert_eq!((m.info.total, m.info.issues), (2, 0));
    let mut q = Query::default();
    let page = m.search(&q, None)?;
    assert_eq!(page.total, 3);
    let long = &page.rows[1];
    let short = &page.rows[2];
    assert_eq!((long.path.as_str(), short.scope()), (r"\검토 자료", "DOS"));
    assert_eq!(long.id, short.id);
    assert_ne!(long.location(), short.location());
    assert_eq!(m.evidence(long)?.offset(), 0x2438);
    assert_eq!(m.evidence(short)?.hex(), "30 00 00 00");
    q.limit = 1;
    for _ in 0..3 {
        q.order("name");
        let anchored = m.search(&q, Some(short))?;
        assert_eq!(anchored.rows[0].location(), short.location());
        let file = tmp.path().join(format!("order{}.csv", q.sort));
        m.export(&q, &file)?;
        let records = csv::Reader::from_path(&file)?
            .records()
            .collect::<csv::Result<Vec<_>>>()?;
        assert_eq!(records.len(), 3);
        assert_eq!(&records[anchored.start][11], "DOCUME~1");
        assert_eq!(&records[anchored.start][4], short.attr.unwrap().to_string());
        assert!(m.export(&q, &file).is_err());
    }
    q.text = "docu".into();
    assert_eq!(m.search(&q, None)?.total, 1);
    q.text = "없는 자료".into();
    assert_eq!(m.search(&q, None)?.total, 0);
    assert_eq!(input, fs::read(path)?);
    Ok(())
}

#[test]
fn mft_is_a_snapshot_and_does_not_resolve_reuse_or_ambiguity() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    for variant in ["matching", "multiple", "reused"] {
        let folder = tmp.path().join(variant);
        assert!(
            Command::new("python")
                .arg("-B")
                .arg(root().join("tools/snapshot_fixture.py"))
                .arg(&folder)
                .arg(variant)
                .status()?
                .success()
        );
        let paths = [folder.join("$J"), folder.join("$MFT")];
        let Session::Ntfs(mut j) = Session::open(Product::Ntfs, &paths, &Cancel::default())? else {
            unreachable!()
        };
        assert_eq!(j.info.sources.len(), 2);
        let page = j.search(&Query {
            usn: Some(38944),
            ..Query::default()
        })?;
        let r = &page.rows[0];
        if variant == "matching" {
            assert_eq!(r.path(), r"\검토 자료\report-final.docx");
            assert_eq!(&*r.resolved.basis, "USN + MFT 추정");
            let e = j.mft_evidence(&r.resolved.snapshot[0])?;
            assert_eq!(e.offset(), 0x2438);
            assert_eq!(e.hex(), "30 00 00 00");
            assert!(matches!(e.origin, Origin::Mft { .. }));
        } else {
            assert_eq!(&*r.resolved.basis, "상위 폴더 미상");
            assert!(r.resolved.snapshot.is_empty());
            assert!(
                r.resolved
                    .notes
                    .join(" ")
                    .contains(if variant == "multiple" {
                        "서로 다른"
                    } else {
                        "사용 회차"
                    })
            );
        }
    }
    Ok(())
}
