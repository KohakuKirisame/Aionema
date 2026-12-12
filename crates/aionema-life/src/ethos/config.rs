//! Operator constants are part of the frozen, manifest-pinned model, separate from tensor shapes.
use super::{Error, Result};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct HalfLives {
    pub fast: f32,
    pub affect: f32,
    pub plastic: f32,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Plasticity {
    pub eta: f32,
    pub frobenius_bound: f32,
    pub normalize_eps: f32,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Caps {
    pub slow: f32,
    pub identity: f32,
    pub plastic: f32,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct InferenceConfig {
    pub half_life_seconds: HalfLives,
    pub plasticity: Plasticity,
    pub caps_max: Caps,
    pub layernorm_eps: f32,
    pub score_temperature_scale: f32,
    pub invalid_candidate_fill: f32,
}

impl Default for InferenceConfig {
    /// Legacy standalone tensors and bundles without an operator configuration.
    fn default() -> Self {
        Self {
            half_life_seconds: HalfLives {
                fast: 1800.,
                affect: 21600.,
                plastic: 2592000.,
            },
            plasticity: Plasticity {
                eta: 0.05,
                frobenius_bound: 8.,
                normalize_eps: 1e-6,
            },
            caps_max: Caps {
                slow: 0.03,
                identity: 0.005,
                plastic: 1.,
            },
            layernorm_eps: 1e-5,
            score_temperature_scale: 8.,
            invalid_candidate_fill: -1e9,
        }
    }
}

impl InferenceConfig {
    /// Old checkpoints used fixed constants even when a configuration was present.
    /// Preserve their exact wire format only when those operators still apply.
    pub(super) fn fingerprint(&self) -> Option<String> {
        use sha2::{Digest, Sha256};
        if self == &Self::default() {
            return None;
        }
        let decay = &self.half_life_seconds;
        let plastic = &self.plasticity;
        let caps = &self.caps_max;
        let mut digest = Sha256::new();
        digest.update(b"ethos-rust-fp32-operators-v1\0");
        for value in [
            decay.fast,
            decay.affect,
            decay.plastic,
            plastic.eta,
            plastic.frobenius_bound,
            plastic.normalize_eps,
            caps.slow,
            caps.identity,
            caps.plastic,
            self.layernorm_eps,
            self.score_temperature_scale,
            self.invalid_candidate_fill,
        ] {
            digest.update(value.to_le_bytes());
        }
        Some(format!("{:x}", digest.finalize()))
    }

    pub(super) fn validate(&self) -> Result<()> {
        let decay = &self.half_life_seconds;
        let plastic = &self.plasticity;
        let positive = [
            decay.fast,
            decay.affect,
            decay.plastic,
            plastic.frobenius_bound,
            plastic.normalize_eps,
            self.layernorm_eps,
            self.score_temperature_scale,
        ];
        if positive.iter().any(|v| !v.is_finite() || *v <= 0.)
            || !self.invalid_candidate_fill.is_finite()
            || self.invalid_candidate_fill >= 0.
            || !plastic.eta.is_finite()
            || plastic.eta < 0.
        {
            return Err(Error::new("invalid inference operator parameters"));
        }
        let caps = &self.caps_max;
        if [caps.slow, caps.identity, caps.plastic]
            .into_iter()
            .any(|v| !(0.0..=1.0).contains(&v))
        {
            return Err(Error::new("gating caps must be finite fractions"));
        }
        Ok(())
    }
}
