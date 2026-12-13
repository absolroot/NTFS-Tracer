use super::{Manifest, Query, save_new};
use anyhow::{Result, ensure};
use forensic_locale::tr;
use serde::{Deserialize, Serialize};
use std::{
    fs::File,
    io::{Read, Write},
    path::{Path, PathBuf},
};

#[derive(Serialize, Deserialize)]
pub struct Investigation {
    version: u32,
    sources: Vec<(PathBuf, String)>,
    pub query: Query,
    pub selected: Option<usize>,
    pub position: Option<u64>,
    pub history: bool,
    pub tab: u8,
}

const MAX_SIZE: usize = 1024 * 1024;

impl Investigation {
    pub fn new(
        info: &Manifest,
        query: Query,
        selected: Option<usize>,
        position: Option<u64>,
        history: bool,
        tab: u8,
    ) -> Result<Self> {
        let sources = info
            .sources
            .iter()
            .map(|s| Ok((std::path::absolute(&s.path)?, s.sha256.clone())))
            .collect::<Result<_>>()?;
        let saved = Self {
            version: 1,
            sources,
            query,
            selected,
            position,
            history,
            tab,
        };
        saved.validate()?;
        Ok(saved)
    }

    fn validate(&self) -> Result<()> {
        let q = &self.query;
        ensure!(self.version == 1 && (1..=2).contains(&self.sources.len())
            && self.sources.iter().all(|(p, hash)| {
                matches!(p.components().next(), Some(std::path::Component::Prefix(c)) if matches!(c.kind(), std::path::Prefix::Disk(_)))
                && p.is_absolute() && hash.len()==64 && hash.bytes().all(|b|b.is_ascii_hexdigit())
            })
            && (1..=10000).contains(&q.limit) && q.start.checked_add(q.limit).is_some()
            && q.start <= i64::MAX as usize && self.selected.is_none_or(|v|v < q.limit)
            && q.conditions.offset_minutes.unsigned_abs() <= 14*60
            && q.sort.len() <= 64 && self.tab <= 3 && (!self.history || self.position.is_some()),
            tr("조사 파일과 로컬 원본 경로를 확인하세요.", "Check the case file and local source paths."));
        Ok(())
    }

    pub fn paths(&self) -> Vec<PathBuf> {
        self.sources.iter().map(|(p, _)| p.clone()).collect()
    }

    pub fn verify(&self, info: &Manifest) -> Result<()> {
        ensure!(
            self.sources.len() == info.sources.len()
                && self
                    .sources
                    .iter()
                    .zip(&info.sources)
                    .all(|((path, hash), source)| *path == source.path
                        && hash.eq_ignore_ascii_case(&source.sha256)),
            tr(
                "저장한 조사와 원본 해시가 다릅니다.",
                "The source hash differs from the saved investigation."
            )
        );
        Ok(())
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        let data = serde_json::to_vec(self)?;
        ensure!(data.len() <= MAX_SIZE, "Case file exceeds 1 MiB.");
        save_new(path, |f| Ok(f.write_all(&data)?))
    }

    pub fn load(path: &Path) -> Result<Self> {
        let mut data = Vec::new();
        File::open(path)?
            .take(MAX_SIZE as u64 + 1)
            .read_to_end(&mut data)?;
        ensure!(data.len() <= MAX_SIZE, "Case file exceeds 1 MiB.");
        let state: Self = serde_json::from_slice(&data)?;
        state.validate()?;
        Ok(state)
    }
}
