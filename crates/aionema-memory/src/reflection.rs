//! Typed reflection outputs and evidence checks. Imagined material has a separate layer.

use super::learning::Basis;
use aionema_life::Scope;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Consolidation,
    Counterfactual,
    Imagination,
    Autobiography,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Layer {
    Extract,
    Interpretation,
    Hypothesis,
    Fiction,
    SelfNarrative,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Material {
    pub scope: Scope,
    pub id: String,
    pub label: String,
    pub text: String,
    pub version: u64,
    pub at: i64,
    pub basis: Basis,
    pub evidence: Vec<String>,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct Input {
    #[serde(skip_serializing)]
    pub scope: Scope,
    pub kind: Kind,
    pub topic: String,
    pub limit: usize,
    pub materials: Vec<Material>,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Citation {
    pub item: String,
    pub quote: String,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Passage {
    pub text: String,
    pub citations: Vec<Citation>,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct CheckedPassage {
    pub layer: Layer,
    pub text: String,
    pub citations: Vec<Citation>,
    pub evidence: Vec<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct IndexEntry {
    pub job: String,
    pub scope: Scope,
    pub items: Vec<String>,
    pub sources: Vec<SourceVersion>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct SourceVersion {
    pub item: String,
    pub version: u64,
    pub evidence: Vec<String>,
}

impl IndexEntry {
    pub fn depends_on(&self, event: &str) -> bool {
        self.sources
            .iter()
            .any(|s| s.evidence.iter().any(|id| id == event))
    }
}

impl Input {
    pub fn check(&self, passages: Vec<Passage>) -> Result<Vec<CheckedPassage>, &'static str> {
        if passages.len() > self.limit {
            return Err("too many reflection passages");
        }
        passages
            .into_iter()
            .map(|p| {
                if p.text.trim().is_empty()
                    || p.text.len() > 4096
                    || p.citations.is_empty()
                    || p.citations.len() > self.materials.len()
                {
                    return Err("invalid reflection length or citation count");
                }
                let mut ids = Vec::new();
                let mut direct = true;
                for c in &p.citations {
                    let item = self
                        .materials
                        .iter()
                        .find(|m| m.id == c.item)
                        .ok_or("citation is outside the authorized source set")?;
                    if c.quote.trim().is_empty() || !item.text.contains(&c.quote) {
                        return Err("citation does not match the source version");
                    }
                    direct &= p.text == item.text
                        && c.quote == item.text
                        && item.basis != Basis::Inference;
                    for id in &item.evidence {
                        if !ids.contains(id) {
                            ids.push(id.clone());
                        }
                    }
                }
                let layer = match self.kind {
                    Kind::Consolidation if direct => Layer::Extract,
                    Kind::Consolidation => Layer::Interpretation,
                    Kind::Counterfactual => Layer::Hypothesis,
                    Kind::Imagination => Layer::Fiction,
                    Kind::Autobiography => Layer::SelfNarrative,
                };
                Ok(CheckedPassage {
                    layer,
                    text: p.text,
                    citations: p.citations,
                    evidence: ids,
                })
            })
            .collect()
    }
}
