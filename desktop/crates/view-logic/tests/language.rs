use anyhow::Result;
use forensic_locale::set_english;
use std::{path::Path, process::Command};
use view_logic::{Cancel, Product, Query, Session};

// Separate test process: language is shared by the UI and its workers.
#[test]
fn switching_language_preserves_evidence_and_export_order() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let folder = tmp.path().join("설정");
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/snapshot_fixture.py");
    assert!(
        Command::new("python")
            .arg("-B")
            .arg(fixture)
            .arg(&folder)
            .arg("matching")
            .status()?
            .success()
    );
    let paths = [folder.join("$J"), folder.join("$MFT")];
    let Session::Ntfs(journal) = Session::open(Product::Ntfs, &paths, &Cancel::default())? else {
        unreachable!()
    };
    let q = Query {
        text: "report".into(),
        ..Query::default()
    };
    let page = journal.search(&q)?;
    let row = page.rows.iter().find(|r| r.usn == 38944).unwrap();
    let saved = row.json();
    let export = |english: bool| -> Result<Vec<csv::StringRecord>> {
        let file = tmp.path().join(if english {
            "english.csv"
        } else {
            "한국어.csv"
        });
        journal.export(&q, None, &file)?;
        Ok(csv::Reader::from_path(file)?
            .records()
            .collect::<csv::Result<_>>()?)
    };
    let original = export(false)?;
    set_english(true);
    assert_eq!(row.path(), r"\검토 자료\report-final.docx");
    assert_eq!(&*row.resolved.basis, "USN + MFT");
    assert_eq!(&*journal.info.sources[0].rule, "USN index format 3");
    assert!(row.json().contains("USN + MFT"));
    let translated = export(true)?;
    assert!(translated.len() > 1 && translated.len() == original.len());
    assert!(translated.iter().any(|r| &r[12] == "USN + MFT"));
    for (a, b) in original.iter().zip(&translated) {
        for n in (0..12).chain(14..16) {
            assert_eq!(a[n], b[n]);
        }
    }
    set_english(false);
    assert_eq!(saved, row.json());
    assert_eq!(&*row.resolved.basis, "USN + MFT 추정");
    Ok(())
}
