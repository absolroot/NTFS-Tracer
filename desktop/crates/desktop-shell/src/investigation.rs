use super::{
    Cancel, Case, Context, Desktop, Op, Product, Result, Tab, View, Window, locations, tr,
};
use anyhow::{Context as _, ensure};
use std::{
    fs,
    path::{Path, PathBuf},
};
use view_logic::{IndexPlan, Investigation};

#[derive(Clone, Copy)]
pub(super) enum Command {
    Save,
    Open,
    Resume,
    Leads,
}

pub(super) fn last_file() -> Option<PathBuf> {
    Some(
        PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
            .join("Absolroot/NtfsTracer/Desktop/last-case.txt"),
    )
}

pub(super) fn remember(path: &Path) {
    if let Some(file) = last_file()
        && let Some(parent) = file.parent()
        && fs::create_dir_all(parent).is_ok()
    {
        let _ = fs::write(file, path.to_string_lossy().as_bytes());
    }
}

fn snapshot(case: &Case) -> Result<Investigation> {
    let v = &case.view;
    let tab = match v.tab {
        Tab::Fields => 1,
        Tab::Hex => 2,
        Tab::Json => 3,
        _ => 0,
    };
    let pos = if v.comparison.is_some() {
        v.history
            .as_ref()
            .and_then(|h| h.get(v.active.0))
            .and_then(|a| a.sources.get(v.active.1))
            .map(|r| r.pos)
    } else {
        v.record().map(|r| r.pos)
    };
    Investigation::new(
        &case.info,
        v.query.clone(),
        v.selected,
        pos,
        v.history.is_some(),
        tab,
    )
}

pub(super) fn restore(saved: &Investigation, plan: &IndexPlan, cancel: &Cancel) -> Result<Case> {
    let paths = locations::source_slots(Product::Ntfs, saved.paths());
    let mut case = Case::open_plan(Product::Ntfs, &paths, plan, None, cancel)?;
    saved.verify(&case.info)?;
    case.view = View::default();
    case.update(Op::Query(saved.query.clone()))?;
    if let Some(row) = saved.selected {
        ensure!(row < case.view.len(), "Saved row unavailable.");
        case.update(Op::Select(row))?;
        if saved.history {
            case.update(Op::History)?;
            let (i, k) = case
                .view
                .history
                .as_ref()
                .and_then(|entries| {
                    entries.iter().enumerate().find_map(|(i, a)| {
                        a.sources
                            .iter()
                            .position(|s| Some(s.pos) == saved.position)
                            .map(|k| (i, k))
                    })
                })
                .context("Saved activity unavailable.")?;
            case.update(Op::Activity(i, k))?;
        }
        ensure!(
            case.view.record().map(|r| r.pos) == saved.position,
            "Saved offset mismatch."
        );
        case.update(Op::Tab(match saved.tab {
            1 => Tab::Fields,
            2 => Tab::Hex,
            3 => Tab::Json,
            _ => Tab::Overview,
        }))?;
    }
    cancel.check()?;
    Ok(case)
}

impl Desktop {
    pub(super) fn investigation(
        &mut self,
        command: Command,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<()> {
        if self.busy.is_some() {
            return Ok(());
        }
        if matches!(command, Command::Leads) {
            return self.classic_window(true, true, None);
        }
        let picker = rfd::FileDialog::new().set_parent(&*w);
        if matches!(command, Command::Save) {
            let Some(case) = self.case.as_ref() else {
                return Ok(());
            };
            let saved = snapshot(case)?;
            if let Some(path) = picker
                .add_filter("NTFS Tracer", &["ntfs-case"])
                .set_file_name("Investigation.ntfs-case")
                .save_file()
            {
                saved.save(&path)?;
                remember(&path);
                self.message = tr("조사를 저장했습니다.", "Investigation saved.").into();
            }
            return Ok(());
        }
        let path = match command {
            Command::Resume => last_file()
                .and_then(|p| fs::read_to_string(p).ok())
                .map(PathBuf::from)
                .context(tr(
                    "조사 파일을 선택하세요.",
                    "Select an investigation file.",
                ))?,
            _ => {
                let Some(path) = picker
                    .add_filter("NTFS Tracer", &["ntfs-case", "ntfs-tracer-case"])
                    .pick_file()
                else {
                    return Ok(());
                };
                path
            }
        };
        if path
            .extension()
            .is_some_and(|v| v.eq_ignore_ascii_case("ntfs-tracer-case"))
        {
            return self.classic_window(false, false, Some(&path));
        }
        let saved = Investigation::load(&path)?;
        self.work_with_case(None, Some((path, saved)), w, cx);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn journal_case_restores_the_selected_activity_and_rejects_changed_sources() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let path = tmp.path().join("$J");
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/fixture.py");
        assert!(
            std::process::Command::new("python")
                .arg(fixture)
                .arg(&path)
                .status()?
                .success()
        );
        let cancel = Cancel::default();
        let mut case = Case::open(Product::Ntfs, std::slice::from_ref(&path), &cancel)?;
        let mut q = case.view.query.clone();
        q.text = "report".into();
        q.files = true;
        case.update(Op::Query(q))?;
        case.update(Op::Select(0))?;
        case.update(Op::History)?;
        case.update(Op::Activity(0, 0))?;
        case.update(Op::Tab(Tab::Json))?;
        let state = tmp.path().join("test.ntfs-case");
        snapshot(&case)?.save(&state)?;
        assert!(snapshot(&case)?.save(&state).is_err());
        let saved = Investigation::load(&state)?;
        let restored = restore(&saved, &IndexPlan::default(), &cancel)?;
        assert_eq!(restored.view.query, case.view.query);
        assert_eq!(restored.view.tab, Tab::Json);
        assert_eq!(
            restored.view.record().unwrap().pos,
            case.view.record().unwrap().pos
        );
        assert_eq!(restored.view.active, case.view.active);
        drop(restored);
        drop(case);
        let mut data = fs::read(&path)?;
        let last = data.len() - 1;
        data[last] ^= 1;
        fs::write(&path, data)?;
        assert!(restore(&saved, &IndexPlan::default(), &cancel).is_err());
        Ok(())
    }
}
