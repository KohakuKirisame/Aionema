//! Attributed knowledge separates an observed utterance from the claim it contains.
use crate::SourceKind;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Observation,
    SelfReport,
    Claim,
    Inference,
    Hypothesis,
    Fiction,
}

impl Kind {
    pub fn classify(text: &str, native: Option<SourceKind>) -> Self {
        match native {
            Some(SourceKind::Observation) => return Self::Observation,
            Some(SourceKind::SelfReport) => return Self::SelfReport,
            Some(SourceKind::ThirdPartyClaim) => return Self::Claim,
            Some(SourceKind::ResearchEdit) => return Self::Inference,
            None => {}
        }
        let s = text.trim().to_lowercase();
        if s.contains("in my story") || s.contains("虚构") || s.contains("编个故事") {
            Self::Fiction
        } else if s.starts_with("if ") || s.contains("假如") || s.contains("假设") {
            Self::Hypothesis
        } else if s.starts_with("i think") || s.starts_with("我推测") || s.starts_with("我猜")
        {
            Self::Inference
        } else if s.starts_with("i ") || s.starts_with("my ") || s.starts_with('我') {
            Self::SelfReport
        } else if s.ends_with(['?', '？']) || s.is_empty() || s.starts_with('/') {
            Self::Observation
        } else {
            Self::Claim
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Purpose {
    Answer,
    Explain,
}
impl Purpose {
    pub fn for_query(q: &str) -> Self {
        let q = q.to_lowercase();
        if ["mean", "definition", "什么意思", "是指", "含义", "啥意思"]
            .iter()
            .any(|k| q.contains(k))
        {
            Self::Explain
        } else {
            Self::Answer
        }
    }
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Proposition {
    pub topic: String,
    pub content: String,
}
#[derive(Clone, Debug, Eq, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Candidate {
    pub topic: String,
    pub content: String,
    pub quote: String,
}

pub fn confidential(text: &str) -> bool {
    let v = text.to_lowercase();
    [
        "keep this between",
        "in confidence",
        "keep this private",
        "keep this secret",
        "confidential",
        "don't share",
        "do not share",
        "don't tell",
        "do not tell",
        "keep it to yourself",
        "保密",
        "别外传",
        "别告诉",
        "不要告诉",
        "不要外传",
        "别说出去",
        "不要转述",
        "别转述",
        "不要分享",
        "只告诉你",
        "别跟别人说",
    ]
    .iter()
    .any(|k| v.contains(k))
}
pub fn personal(text: &str) -> bool {
    let lower = text.to_lowercase();
    let words: Vec<_> = lower.split(|c: char| !c.is_alphabetic()).collect();
    words.iter().any(|v| {
        [
            "i", "me", "my", "we", "our", "you", "your", "he", "she", "his", "her", "password",
            "secret", "address", "phone", "email",
        ]
        .contains(v)
    }) || [
        "我",
        "你",
        "他",
        "她",
        "住址",
        "密码",
        "电话",
        "邮箱",
        "账号",
        "私聊",
        "群里",
        "身份证",
        "http",
        "@",
        "://",
    ]
    .iter()
    .any(|k| lower.contains(k))
        || lower
            .split(|c: char| !c.is_ascii_digit())
            .any(|s| s.len() >= 6)
}
fn fragment(s: &str) -> &str {
    s.trim_matches(|c: char| c.is_whitespace() || "。.!！“”\"‘’".contains(c))
}
fn viable(topic: &str, content: &str) -> bool {
    (2..=64).contains(&topic.chars().count())
        && (1..=192).contains(&content.chars().count())
        && ![topic, content].iter().any(|s| {
            personal(s) || confidential(s) || s.contains(['\n', '\r', '?', '？', ';', '；'])
        })
}
impl Proposition {
    pub fn from_parts(topic: &str, content: &str) -> Option<Self> {
        let topic = fragment(topic);
        let content = fragment(content);
        (viable(topic, content) && !content.contains(['。', '.', '!', '！'])).then(|| Self {
            topic: topic.into(),
            content: content.into(),
        })
    }
    /// Recover a short topic and value from a single clause. Other utterances
    /// remain in the scoped knowledge catalog and may receive a source-model proposal.
    pub fn from_text(text: &str) -> Option<Self> {
        if confidential(text)
            || text.trim_start().starts_with('/')
            || text.trim_end().ends_with(['?', '？'])
        {
            return None;
        }
        for clause in text.split(['。', '.', '！', '!', ';', '；', '\n']) {
            let clause = fragment(clause);
            let clause = ["I heard that ", "听说", "据说"]
                .iter()
                .find_map(|prefix| clause.strip_prefix(prefix))
                .unwrap_or(clause);
            for (separator, keep_verb) in [
                ("是指", false),
                ("就是指", false),
                ("就是", false),
                (" means ", false),
                (" refers to ", false),
                (" is ", false),
                (" are ", false),
                (" opens ", true),
                (" closes ", true),
                (" starts ", true),
                (" ends ", true),
                (" contains ", true),
                ("位于", true),
                ("将于", true),
                ("开馆", true),
                ("闭馆", true),
                ("是", false),
                ("：", false),
                (": ", false),
            ] {
                // Both split points are taken from the original string.
                let first = if separator.is_ascii() {
                    clause
                        .as_bytes()
                        .windows(separator.len())
                        .position(|v| v.eq_ignore_ascii_case(separator.as_bytes()))
                } else {
                    clause.find(separator)
                };
                let Some(i) = first else { continue };
                let topic = fragment(&clause[..i]);
                let value = fragment(&clause[if keep_verb { i } else { i + separator.len() }..]);
                if viable(topic, value) {
                    return Some(Self {
                        topic: topic.into(),
                        content: value.into(),
                    });
                }
            }
        }
        None
    }
    /// Recheck a retained model proposal when the original candidate quote is no
    /// longer stored. Both fragments must still be grounded in its source.
    pub fn grounded_in(&self, text: &str) -> bool {
        let lower = text.to_lowercase();
        viable(&self.topic, &self.content)
            && !confidential(text)
            && lower.contains(&self.topic.to_lowercase())
            && lower.contains(&self.content.to_lowercase())
            && !self.content.eq_ignore_ascii_case(text.trim())
    }
    pub fn from_candidate(c: Candidate, text: &str) -> Option<Self> {
        let topic = fragment(&c.topic);
        let value = fragment(&c.content);
        (viable(topic, value)
            && !c.quote.trim().is_empty()
            && text.contains(&c.quote)
            && c.quote.to_lowercase().contains(&topic.to_lowercase())
            && !confidential(text)
            && c.quote.to_lowercase().contains(&value.to_lowercase())
            && !personal(&c.quote)
            && !value.eq_ignore_ascii_case(text.trim()))
        .then(|| Self {
            topic: topic.into(),
            content: value.into(),
        })
    }
    pub fn relevant(&self, query: &str) -> bool {
        let topic = self.topic.to_lowercase();
        let topic = topic
            .strip_prefix("the ")
            .or_else(|| topic.strip_prefix("a "))
            .unwrap_or(&topic);
        !topic.is_empty() && query.to_lowercase().contains(topic)
    }
}
