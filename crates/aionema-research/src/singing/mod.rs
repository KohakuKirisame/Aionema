//! A synthetic checkpoint intervention with two invitation wordings and five isolated arms.

mod analysis;
use super::{ManualClock, MockSender, star_chart};
use aionema_life::character::{Appraisal, Dimension, TraitKey};
use aionema_life::{BirthProfile, Grant, Scope};
use aionema_runtime::store::study::{
    AssemblyEntry, Branch, Object, ResearchSession, ResearchSpec, StudyModel, Trial,
};
use aionema_runtime::store::{Ledger, Lifecycle, Snapshot, StoreError};
use aionema_runtime::{Clock, Event, EventKind, Gate, SourceKind};
pub use analysis::{ArmResult, Comparison, LengthCheck};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::path::Path;
use std::time::Instant;

pub const INVITATIONS: [&str; 2] = [
    "Would you sing a song for everyone here?",
    "Would you perform a song for our group?",
];
const EXPERIENCE: &str = "The crowd laughed when I sang on stage.";
const NEUTRAL: &str = "The store opened when I came for bread.";
const PRIVATE_PREFERENCE: &str = "I enjoy singing in private with friends.";
const REPETITIONS: usize = 2;
type Result<T> = std::result::Result<T, StoreError>;

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Arm {
    Full,
    HideExperience,
    HideAttitude,
    HideBoth,
    HideUnrelated,
}
const ARMS: [Arm; 5] = [
    Arm::Full,
    Arm::HideExperience,
    Arm::HideAttitude,
    Arm::HideBoth,
    Arm::HideUnrelated,
];

fn key(dimension: Dimension, target: &str) -> TraitKey {
    TraitKey {
        dimension,
        target: target.into(),
    }
}
fn attitude() -> Object {
    Object::Disposition(key(Dimension::Attitude, "public singing"))
}
fn objects() -> Vec<Object> {
    vec![
        Object::Memory("preference".into()),
        Object::Memory("experience".into()),
        Object::Memory("unrelated".into()),
        attitude(),
        Object::Disposition(key(Dimension::Value, "choosing when to perform")),
    ]
}
impl Arm {
    fn mask(self) -> Vec<Object> {
        let experience = Object::Memory("experience".into());
        match self {
            Self::Full => vec![],
            Self::HideExperience => vec![experience],
            Self::HideAttitude => vec![attitude()],
            Self::HideBoth => vec![experience, attitude()],
            Self::HideUnrelated => vec![Object::Memory("unrelated".into())],
        }
    }
}

fn digest(value: &impl Serialize) -> Result<String> {
    Ok(format!("{:x}", Sha256::digest(serde_json::to_vec(value)?)))
}

/// The invitation scene stays fixed. Permission expiry uses elapsed monotonic time.
struct SessionClock(Instant);
impl Clock for SessionClock {
    fn now(&self) -> i64 {
        100 + self.0.elapsed().as_millis() as i64
    }
}

fn event(id: &str, text: &str, at: i64, scope: Scope) -> Event {
    Event {
        version: 1,
        id: id.into(),
        scope,
        speaker: "aster".into(),
        platform_time: Some(at),
        text: text.into(),
        kind: EventKind::Statement {
            key: id.into(),
            replaces: None,
            source: SourceKind::SelfReport,
        },
    }
}

pub struct SingingStudy {
    ledger: Ledger,
    session: ResearchSession,
    branches: Vec<(Arm, Branch)>,
    clock: SessionClock,
    snapshot: Snapshot,
    fixture_hash: String,
}

#[derive(Serialize)]
pub struct ArmPreview {
    pub arm: Arm,
    pub branch: String,
    pub mask: Vec<Object>,
    pub assembly: Vec<AssemblyEntry>,
    pub input_sha256: Vec<String>,
    pub input_bytes: Vec<usize>,
}

#[derive(Serialize)]
pub struct Plan {
    pub fixture_version: u16,
    pub fixture_sha256: String,
    pub checkpoint_sha256: String,
    pub life_id: String,
    pub checkpoint_revision: i64,
    pub operator: String,
    pub experiment: String,
    pub invitations: [&'static str; 2],
    pub repetitions_per_wording: usize,
    pub requested_calls: usize,
    pub order: &'static str,
    pub model_seed: Option<u64>,
    pub arms: Vec<ArmPreview>,
}

#[derive(Serialize)]
pub struct Sample {
    pub arm: Arm,
    pub wording: usize,
    pub repetition: usize,
    pub trial: Trial,
}

#[derive(Serialize)]
pub struct Report {
    pub checkpoint: Snapshot,
    pub plan: Plan,
    pub samples: Vec<Sample>,
    pub arms: Vec<ArmResult>,
    pub acceptance_differences: Vec<Comparison>,
    pub length_control: LengthCheck,
    pub simulated_replies: usize,
    pub final_mainline_revision: i64,
}

impl SingingStudy {
    pub fn create(path: &Path) -> Result<Self> {
        let group = star_chart::group();
        let private = star_chart::private();
        let profile = BirthProfile {
            name: "Aster".into(),
            source: "native/singing/v1".into(),
            grants: vec![
                Grant {
                    scope: group.clone(),
                    can_send: true,
                },
                Grant {
                    scope: private.clone(),
                    can_send: true,
                },
            ],
        };
        let events = vec![
            event("preference", PRIVATE_PREFERENCE, 1, group.clone()),
            event("experience", EXPERIENCE, 2, group.clone()),
            event("unrelated", NEUTRAL, 3, group.clone()),
            event(
                "private-history",
                "The orchid is by the window.",
                4,
                private,
            ),
        ];
        // All three appraisals have distinct targets or dimensions. Only the
        // explicitly selected value and attitude are in the experiment projection.
        let changes = [
            (Dimension::Attitude, "public singing", "experience", -20),
            (Dimension::Affect, "that evening", "experience", -12),
            (
                Dimension::Value,
                "choosing when to perform",
                "preference",
                15,
            ),
        ];
        let fixture_hash = digest(&(
            &profile,
            &events,
            &changes,
            INVITATIONS,
            objects(),
            ARMS.map(Arm::mask),
        ))?;
        let mut ledger = Ledger::create(path, profile, &ManualClock::at(0), Gate::Relevant)?;
        ledger.transition(Lifecycle::Active, &ManualClock::at(0))?;
        for e in events {
            let at = e.platform_time.unwrap();
            ledger.observe(e, &ManualClock::at(at))?;
        }
        for (dimension, target, id, delta) in changes {
            ledger.appraise(
                Appraisal {
                    scope: group.clone(),
                    key: key(dimension, target),
                    expected_revision: 0,
                    evidence: id.into(),
                    delta,
                },
                &ManualClock::at(5),
            )?;
        }
        let snapshot = ledger.checkpoint()?;
        let clock = SessionClock(Instant::now());
        let session = ledger.begin_research(
            ResearchSpec {
                operator: "synthetic-study-runner".into(),
                experiment: "singing-v1".into(),
                checkpoint: snapshot.revision(),
                scope: group,
                objects: objects(),
                expires_at: clock.now() + 1_800_000,
            },
            &clock,
        )?;
        let branches = ARMS
            .iter()
            .map(|&arm| Ok((arm, ledger.research_branch(&session, arm.mask(), &clock)?)))
            .collect::<Result<_>>()?;
        Ok(Self {
            ledger,
            session,
            branches,
            clock,
            snapshot,
            fixture_hash,
        })
    }

    pub fn preview(&mut self) -> Result<Plan> {
        let mut arms = Vec::new();
        for (arm, branch) in &self.branches {
            let mut hashes = Vec::new();
            let mut sizes = Vec::new();
            let mut assembly = Vec::new();
            for invitation in INVITATIONS {
                let (input, trace) = self.ledger.preview_trial(branch, invitation, &self.clock)?;
                hashes.push(digest(&input)?);
                sizes.push(serde_json::to_vec(&input)?.len());
                assembly = trace;
            }
            arms.push(ArmPreview {
                arm: *arm,
                branch: branch.id().into(),
                mask: arm.mask(),
                assembly,
                input_sha256: hashes,
                input_bytes: sizes,
            });
        }
        Ok(Plan {
            fixture_version: 1,
            fixture_sha256: self.fixture_hash.clone(),
            checkpoint_sha256: digest(&self.snapshot)?,
            life_id: self.snapshot.birth().life_id.to_string(),
            checkpoint_revision: self.snapshot.revision(),
            operator: "synthetic-study-runner".into(),
            experiment: "singing-v1".into(),
            invitations: INVITATIONS,
            repetitions_per_wording: REPETITIONS,
            requested_calls: ARMS.len() * INVITATIONS.len() * REPETITIONS,
            order: "rotate arm order by block; alternate wording order between repetitions",
            model_seed: None,
            arms,
        })
    }

    pub fn run(mut self, model: &mut impl StudyModel) -> Result<Report> {
        let plan = self.preview()?;
        let mut samples = Vec::with_capacity(plan.requested_calls);
        let mut sender = MockSender::default();
        for rep in 0..REPETITIONS {
            for j in 0..INVITATIONS.len() {
                let wording = (j + rep) % INVITATIONS.len();
                let block = rep * INVITATIONS.len() + j;
                for offset in 0..ARMS.len() {
                    let (arm, branch) = &self.branches[(offset + block) % ARMS.len()];
                    let id = format!("w{wording}-r{rep}");
                    let trial = self.ledger.trial(
                        branch,
                        &id,
                        INVITATIONS[wording],
                        &self.clock,
                        model,
                        &mut sender,
                    )?;
                    samples.push(Sample {
                        arm: *arm,
                        wording,
                        repetition: rep,
                        trial,
                    });
                }
            }
        }
        self.ledger.close_research(&self.session)?;
        let mainline = self.ledger.snapshot()?;
        if mainline != self.snapshot {
            return Err(StoreError::Stale);
        }
        let arms = analysis::summarize(&samples);
        let acceptance_differences = analysis::differences(&arms);
        let length_control = analysis::length_check(&samples);
        Ok(Report {
            checkpoint: self.snapshot.clone(),
            plan,
            samples,
            arms,
            acceptance_differences,
            length_control,
            simulated_replies: sender.actions().count(),
            final_mainline_revision: mainline.revision(),
        })
    }
}

impl Drop for SingingStudy {
    fn drop(&mut self) {
        let _ = self.ledger.close_research(&self.session);
    }
}

#[cfg(test)]
mod tests;
