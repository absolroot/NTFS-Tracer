use super::{Analysis, LogIndex, LogQuery, Manifest, Query, save_new};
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
    #[serde(default)]
    pub log: Option<(Analysis, LogQuery)>,
    #[serde(skip)]
    pub imported: bool,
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
            log: None,
            imported: false,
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
            && q.lead <= 4 && q.conditions.offset_minutes.unsigned_abs() <= 14*60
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

    pub fn log(
        index: &LogIndex,
        query: &LogQuery,
        position: Option<u64>,
        hex: bool,
    ) -> Result<Self> {
        let state = Self {
            version: 1,
            sources: vec![(std::path::absolute(&index.path)?, index.hash.clone())],
            query: Query::default(),
            selected: None,
            position,
            history: false,
            tab: if hex { 2 } else { 0 },
            log: Some((index.kind, query.clone())),
            imported: false,
        };
        state.validate()?;
        Ok(state)
    }
    pub fn digest(&self) -> &str {
        &self.sources[0].1
    }

    fn from_v1(doc: serde_json::Value) -> Result<Self> {
        use super::{Boundary, Conditions, reference_number};
        use anyhow::Context;
        use std::sync::Arc;
        let source = |name: &str| -> Result<(PathBuf, String)> {
            let f = &doc[name];
            Ok((
                PathBuf::from(f["Path"].as_str().context("Missing source path")?),
                f["Sha256"].as_str().context("Missing SHA-256")?.to_owned(),
            ))
        };
        ensure!(doc["Version"] == 1, "Unknown case version.");
        let view = doc["View"].as_str().context("Missing case view")?;
        ensure!(
            matches!(
                view,
                "records" | "history" | "transactions" | "leads" | "log-leads"
            ),
            "Unknown case view"
        );
        let history = view == "history";
        let text = doc["Search"].as_str().unwrap_or_default().to_owned();
        let mut state = Self {
            version: 1,
            sources: Vec::new(),
            query: Query::default(),
            selected: None,
            position: doc["Position"].as_u64(),
            history,
            tab: 0,
            log: None,
            imported: true,
        };
        if matches!(view, "transactions" | "log-leads") {
            state.sources.push(source("Log")?);
            let mut q = LogQuery {
                text,
                headers: view == "log-leads",
                ..Default::default()
            };
            if let Some(lsn) = doc["Lsn"].as_str().filter(|s| !s.is_empty()) {
                q.text = lsn.to_owned();
            }
            state.position = None;
            state.log = Some((Analysis::Transactions, q));
            return Ok(state);
        }
        state.sources.push(source("Journal")?);
        if !doc["Mft"].is_null() {
            state.sources.push(source("Mft")?);
        }
        let global = &doc["GlobalFilters"];
        let field = |key: &str| global["Fields"][key].as_str().unwrap_or_default();
        let boundary = |key: &str| {
            let day = global[key]
                .as_str()
                .and_then(|s| s.get(..10))
                .unwrap_or_default()
                .to_owned();
            let time = if day.is_empty() || global[format!("{key}Day")] == true {
                String::new()
            } else {
                global[format!("{key}Clock")]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned()
            };
            Boundary { day, time }
        };
        let criteria = Conditions {
            file: reference_number(field("File"))?,
            parent: reference_number(field("Parent"))?,
            path: field("Path").to_owned(),
            bounds: [boundary("Start"), boundary("End")],
            offset_minutes: i32::try_from(
                global["TimeZone"]["OffsetMinutes"]
                    .as_i64()
                    .unwrap_or_default(),
            )?,
            ..Default::default()
        };
        let sort = match global["Sort"].as_u64() {
            Some(0) => "date",
            Some(1) => "usn",
            Some(2) => "name",
            _ => "",
        };
        let sort = if sort.is_empty() {
            String::new()
        } else {
            format!(
                "{}{}",
                sort,
                if global["Descending"] == true {
                    "-"
                } else {
                    "+"
                }
            )
        };
        let usn = global["Usn"]
            .as_str()
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .map(str::parse)
            .transpose()?;
        state.query = Query {
            text,
            files: history,
            aliases: doc["IncludePreviousNames"] != false,
            usn,
            sort,
            reasons: u32::try_from(global["Reasons"].as_u64().unwrap_or_default())?,
            conditions: Arc::new(criteria),
            ..Default::default()
        };
        if state.position.is_none() {
            state.history = false;
        }
        Ok(state)
    }
    pub fn load(path: &Path) -> Result<Self> {
        let mut data = Vec::new();
        File::open(path)?
            .take(MAX_SIZE as u64 + 1)
            .read_to_end(&mut data)?;
        ensure!(data.len() <= MAX_SIZE, "Case file exceeds 1 MiB.");
        let data = data.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(&data);
        let state: Self = match serde_json::from_slice(data) {
            Ok(state) => state,
            Err(_) => Self::from_v1(serde_json::from_slice(data)?)?,
        };
        state.validate()?;
        Ok(state)
    }
}
