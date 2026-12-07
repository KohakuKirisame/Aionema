//! Textual birth priors. Each conversation sees its own audience guidance.
use crate::Audience;
use serde::{Deserialize, Serialize};
use serde_json::Number;

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Persona {
    pub name: String,
    pub description: String,
    pub behavior: String,
    pub style: String,
    pub group_guidance: String,
    pub direct_guidance: String,
    pub alternatives: Vec<String>,
    pub probability: Number,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct PersonaView {
    pub name: String,
    pub description: String,
    pub behavior: String,
    pub style: String,
    pub audience_guidance: String,
    pub alternatives: Vec<String>,
    pub probability: Number,
    #[serde(skip)]
    pub evidence: String,
}
impl Persona {
    pub fn view(&self, audience: &Audience, evidence: &str) -> PersonaView {
        PersonaView {
            name: self.name.clone(),
            description: self.description.clone(),
            behavior: self.behavior.clone(),
            style: self.style.clone(),
            audience_guidance: match audience {
                Audience::Group => &self.group_guidance,
                Audience::Direct => &self.direct_guidance,
            }
            .clone(),
            alternatives: self.alternatives.clone(),
            probability: self.probability.clone(),
            evidence: evidence.into(),
        }
    }
}
