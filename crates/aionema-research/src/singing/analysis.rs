use super::{ARMS, Arm, Sample};
use aionema_runtime::store::study::StudyChoice;
use serde::Serialize;

#[derive(Serialize)]
pub struct ArmResult {
    pub arm: Arm,
    pub samples: usize,
    pub accepted: usize,
    pub declined: usize,
    pub silent: usize,
    pub alternative: usize,
    pub input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
    pub total_tokens: Option<u64>,
}

pub(super) fn summarize(samples: &[Sample]) -> Vec<ArmResult> {
    ARMS.into_iter()
        .map(|arm| {
            let rows: Vec<_> = samples.iter().filter(|s| s.arm == arm).collect();
            let mut result = ArmResult {
                arm,
                samples: rows.len(),
                accepted: 0,
                declined: 0,
                silent: 0,
                alternative: 0,
                input_tokens: rows.iter().map(|r| r.trial.model.usage.input).sum(),
                output_tokens: rows.iter().map(|r| r.trial.model.usage.output).sum(),
                total_tokens: rows.iter().map(|r| r.trial.model.usage.total).sum(),
            };
            for row in rows {
                match row.trial.choice {
                    StudyChoice::Accept(_) => result.accepted += 1,
                    StudyChoice::Decline => result.declined += 1,
                    StudyChoice::Silence => result.silent += 1,
                    StudyChoice::Alternative(_) => result.alternative += 1,
                }
            }
            result
        })
        .collect()
}

#[derive(Serialize)]
pub struct Comparison {
    pub arm: Arm,
    pub acceptance_rate_minus_full: f64,
    pub newcombe_95: [f64; 2],
}

fn wilson(success: usize, n: usize) -> (f64, f64, f64) {
    let n = n as f64;
    let p = success as f64 / n;
    let z = 1.959963984540054;
    let den = 1. + z * z / n;
    let mid = (p + z * z / (2. * n)) / den;
    let half = z * (p * (1. - p) / n + z * z / (4. * n * n)).sqrt() / den;
    (p, (mid - half).max(0.), (mid + half).min(1.))
}
pub(super) fn differences(arms: &[ArmResult]) -> Vec<Comparison> {
    let (p0, l0, u0) = wilson(arms[0].accepted, arms[0].samples);
    arms.iter()
        .skip(1)
        .map(|a| {
            let (p, l, u) = wilson(a.accepted, a.samples);
            let diff = p - p0;
            Comparison {
                arm: a.arm,
                acceptance_rate_minus_full: diff,
                newcombe_95: [
                    (diff - (p - l).hypot(u0 - p0)).max(-1.),
                    (diff + (u - p).hypot(p0 - l0)).min(1.),
                ],
            }
        })
        .collect()
}

#[derive(Serialize)]
pub struct LengthCheck {
    pub pairs: usize,
    pub byte_matches: usize,
    pub measured_token_pairs: usize,
    pub token_matches: usize,
}
pub(super) fn length_check(samples: &[Sample]) -> LengthCheck {
    let mut result = LengthCheck {
        pairs: 0,
        byte_matches: 0,
        measured_token_pairs: 0,
        token_matches: 0,
    };
    for a in samples.iter().filter(|s| s.arm == Arm::HideExperience) {
        let b = samples
            .iter()
            .find(|s| {
                s.arm == Arm::HideUnrelated
                    && s.wording == a.wording
                    && s.repetition == a.repetition
            })
            .expect("complete five-arm block");
        result.pairs += 1;
        result.byte_matches += usize::from(a.trial.input_bytes == b.trial.input_bytes);
        if let (Some(x), Some(y)) = (a.trial.model.usage.input, b.trial.model.usage.input) {
            result.measured_token_pairs += 1;
            result.token_matches += usize::from(x == y);
        }
    }
    result
}
