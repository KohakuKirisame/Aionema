//! Explicit requests for a participant's own statements, restricted to one room.
use super::{Kind, Learned};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RecallTarget {
    SelfSpeaker,
    Named { speaker: String, display: String },
    Ambiguous,
    Unknown,
}

impl RecallTarget {
    pub fn speaker<'a>(&'a self, author: &'a str) -> Option<&'a str> {
        match self {
            Self::SelfSpeaker => Some(author),
            Self::Named { speaker, .. } => Some(speaker),
            Self::Ambiguous | Self::Unknown => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PersonalQuery {
    name: Option<String>,
    pub kind: Kind,
}

impl PersonalQuery {
    fn target(value: &str, kind: Kind) -> Option<Self> {
        let name = value.trim().trim_start_matches('@').trim();
        if name.is_empty()
            || name.chars().count() > 128
            || [
                "谁", "你", "你们", "我们", "大家", "有人", "谁的", "you", "we", "who", "anyone",
                "someone", "they",
            ]
            .contains(&name)
            || name.ends_with("谁")
            || name.contains(['，', '。', '？', '?'])
        {
            return None;
        }
        Some(Self {
            name: (!matches!(name, "我" | "i" | "my" | "me")).then(|| name.to_owned()),
            kind,
        })
    }

    /// Only resolve direct, recognizable questions. Group questions use ordinary recall.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        // A platform may keep a leading bot mention in the original message.
        // Keep the full form as a fallback for a participant addressed by name.
        if let Some((mention, rest)) = text.split_once(char::is_whitespace) {
            if mention.starts_with('@') {
                if let Some(query) = Self::parse_question(rest.trim_start()) {
                    return Some(query);
                }
            }
        }
        Self::parse_question(text)
    }

    fn parse_question(text: &str) -> Option<Self> {
        let q = text
            .trim()
            .trim_end_matches(['?', '？', '!', '！', '。', '.'])
            .trim()
            .to_lowercase();
        let q = [
            "请问，",
            "请问",
            "你还记得",
            "你记得",
            "还记得",
            "do you remember ",
            "can you tell me ",
        ]
        .iter()
        .fold(q.as_str(), |s, p| {
            s.strip_prefix(p).unwrap_or(s).trim_start()
        });
        if text.trim().ends_with(['?', '？'])
            || ["什么", "哪", "吗", "啥", "谁", "多少"]
                .iter()
                .any(|w| q.contains(w))
        {
            for (cue, kind) in [
                ("的口头禅", Kind::Expression),
                ("答应", Kind::Memory),
                ("承诺", Kind::Memory),
                ("说过", Kind::Memory),
                ("约好", Kind::Memory),
                ("要带", Kind::Memory),
                ("喜欢", Kind::Person),
                ("叫什", Kind::Person),
                ("叫啥", Kind::Person),
                ("擅长", Kind::Person),
                ("住在", Kind::Person),
                ("的爱好", Kind::Person),
            ] {
                if let Some((name, _)) = q.split_once(cue) {
                    return Self::target(name, kind);
                }
            }
        }
        let q = q.replace('’', "'");
        for (prefix, verbs, kind) in [
            (
                "what did ",
                &[" promise", " say", " agree", " commit"][..],
                Kind::Memory,
            ),
            ("what have ", &[" promised", " said"][..], Kind::Memory),
            ("what has ", &[" promised", " said"][..], Kind::Memory),
            ("what ", &[" promised", " said"][..], Kind::Memory),
            ("what do ", &[" like", " enjoy"][..], Kind::Person),
            ("what does ", &[" like", " enjoy"][..], Kind::Person),
            ("where do ", &[" live"][..], Kind::Person),
            ("where does ", &[" live"][..], Kind::Person),
        ] {
            if let Some(rest) = q.strip_prefix(prefix) {
                for verb in verbs {
                    if let Some((name, tail)) = rest.split_once(verb) {
                        if tail.is_empty() || tail.starts_with(' ') {
                            return Self::target(name, kind);
                        }
                    }
                }
            }
        }
        if let Some(rest) = q
            .strip_prefix("what is ")
            .or_else(|| q.strip_prefix("what's "))
        {
            for (suffix, kind) in [
                (" catchphrase", Kind::Expression),
                (" name", Kind::Person),
                (" promise", Kind::Memory),
            ] {
                if let Some(name) = rest.strip_suffix(suffix) {
                    return Self::target(name.strip_suffix("'s").unwrap_or(name), kind);
                }
            }
        }
        None
    }

    /// Resolve authorized observations before trimming the short chat window.
    pub fn resolve<'a>(
        &self,
        speakers: impl IntoIterator<Item = (&'a str, &'a str)>,
    ) -> RecallTarget {
        let Some(name) = self.name.as_deref() else {
            return RecallTarget::SelfSpeaker;
        };
        let mut found = None;
        for (id, display) in speakers {
            if id.is_empty() || display.trim().to_lowercase() != name {
                continue;
            }
            if found.is_some_and(|(known, _)| known != id) {
                return RecallTarget::Ambiguous;
            }
            found = Some((id, display));
        }
        match found {
            Some((speaker, display)) => RecallTarget::Named {
                speaker: speaker.to_owned(),
                display: display.to_owned(),
            },
            None => RecallTarget::Unknown,
        }
    }

    pub fn matches(&self, item: &Learned, speaker: &str) -> bool {
        item.speaker == speaker && item.kind == self.kind
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_specific_referent_switches_to_personal_recall() {
        for text in [
            "群里谁答应过什么？",
            "Who promised to bring the map?",
            "我喜欢读书",
            "潮灯是什么意思？",
            "What does moonstep mean?",
            "我答应带上望远镜",
            "我的口头禅是到点收星",
        ] {
            assert_eq!(PersonalQuery::parse(text), None, "{text}");
        }
        let query = PersonalQuery::parse("What is Sam’s catchphrase?").unwrap();
        assert_eq!(query.kind, Kind::Expression);
        assert_eq!(query.resolve([("a", "Samuel")]), RecallTarget::Unknown);
        let same = query.resolve([("a", "Sam"), ("a", "SAM")]);
        assert_eq!(same.speaker("other"), Some("a"));
        assert_eq!(
            query.resolve([("a", "Sam"), ("b", "SAM")]),
            RecallTarget::Ambiguous
        );
        for text in [
            "你还记得我答应过什么？",
            "我说过什么？",
            "What did I promise?",
            "What have I promised?",
            "Do you remember what I promised?",
            "@asterbot 你还记得我答应过什么？",
            "@asterbot What did I promise?",
        ] {
            assert_eq!(
                PersonalQuery::parse(text).unwrap().resolve([]),
                RecallTarget::SelfSpeaker,
                "{text}"
            );
        }
    }
}
