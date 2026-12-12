//! Offline parity against a publisher's raw numerical fixtures. These tensors are never host events.
use super::{Bundle, Descriptor, Result, fp32, invalid, load_core, tensor_blocks};
use crate::ethos::{Candidate, Ethos5M, State, Step};
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::Path;

const VECTORS: &str = "examples/synthetic_golden_vectors.safetensors";
const ATOL: f32 = 1e-5;
const RTOL: f32 = 1e-4;

#[derive(Debug, Serialize)]
pub struct VectorReport {
    pub model: Descriptor,
    pub plasticity_eta: f32,
    pub cases: BTreeMap<String, CaseReport>,
    pub compared: usize,
    pub max_abs_error: f32,
}

#[derive(Default, Debug, Serialize)]
pub struct CaseReport {
    pub compared: usize,
    pub max_abs_error: f32,
    pub max_by_output: BTreeMap<String, f32>,
}

type Fields<'a> = BTreeMap<String, (super::HeaderTensor, &'a [u8])>;

fn field<'a>(fields: &mut Fields<'a>, name: &str, dtype: &str, dims: &[usize]) -> Result<&'a [u8]> {
    let (meta, data) = fields
        .remove(name)
        .ok_or_else(|| invalid(format!("missing reference tensor: {name}")))?;
    let width = match dtype {
        "F32" => 4,
        "I64" => 8,
        "U8" => 1,
        _ => return Err(invalid("unknown reference dtype")),
    };
    if meta.dtype != dtype
        || meta.shape != dims
        || data.len() != width * dims.iter().product::<usize>()
    {
        return Err(invalid(format!("invalid reference tensor: {name}")));
    }
    Ok(data)
}
fn floats(fields: &mut Fields<'_>, name: &str, dims: &[usize]) -> Result<Vec<f32>> {
    fp32(name, field(fields, name, "F32", dims)?)
}

fn compare(
    report: &mut CaseReport,
    fields: &mut Fields<'_>,
    name: &str,
    dims: &[usize],
    actual: &[f32],
) -> Result<()> {
    let expected = floats(fields, name, dims)?;
    if expected.len() != actual.len() {
        return Err(invalid("output shape mismatch"));
    }
    let mut max_error = 0f32;
    for (index, (a, b)) in actual.iter().zip(expected).enumerate() {
        let delta = (*a - b).abs();
        if !delta.is_finite() || delta > ATOL + RTOL * b.abs() {
            return Err(invalid(format!(
                "reference mismatch at {name}[{index}] (absolute error {delta})"
            )));
        }
        max_error = max_error.max(delta);
    }
    report.compared += actual.len();
    report.max_abs_error = report.max_abs_error.max(max_error);
    report.max_by_output.insert(name.to_owned(), max_error);
    Ok(())
}

fn check(model: &Ethos5M, mut fields: Fields<'_>) -> Result<CaseReport> {
    let state = State {
        f: floats(&mut fields, "in_f", &[1, 384])?,
        a: floats(&mut fields, "in_a", &[1, 128])?,
        p: floats(&mut fields, "in_p", &[1, 320])?,
        i: floats(&mut fields, "in_i", &[1, 192])?,
        plastic: floats(&mut fields, "in_P", &[1, 128, 128])?,
    };
    let x = floats(&mut fields, "in_x", &[1, 512])?;
    let dt = floats(&mut fields, "in_dt", &[1])?[0];
    let caps: [f32; 3] = floats(&mut fields, "in_caps", &[1, 3])?
        .try_into()
        .expect("checked shape");
    // The isolated arithmetic check exercises the identity gate on the synthetic reference only.
    let step = match field(&mut fields, "in_active", "U8", &[1])?[0] {
        0 => Step::Idle,
        1 if caps[1] > 0. => Step::SelfReflection { evidence: VECTORS },
        1 => Step::Active,
        _ => return Err(invalid("invalid reference activity flag")),
    };
    let t = model
        .transition(&state, &x, dt, step, caps)
        .map_err(|e| invalid(e.to_string()))?;
    let features = floats(&mut fields, "in_candidates", &[1, 32, 416])?;
    let ids = field(&mut fields, "in_type_ids", "I64", &[1, 32])?;
    let valid = field(&mut fields, "in_valid", "U8", &[1, 32])?;
    let mut candidates = Vec::with_capacity(32);
    for ((values, raw), &mask) in features
        .chunks_exact(416)
        .zip(ids.chunks_exact(8))
        .zip(valid)
    {
        let id = i64::from_le_bytes(raw.try_into().expect("eight-byte type ID"));
        if !(0..16).contains(&id) || mask > 1 {
            return Err(invalid("invalid reference candidate"));
        }
        candidates.push(Candidate {
            features: values.to_vec(),
            type_id: id as u8,
            valid: mask == 1,
        });
    }
    let h = model
        .rank(&t.z, &candidates)
        .map_err(|e| invalid(e.to_string()))?;
    let s = t.state;
    let mut result = CaseReport::default();
    for (name, values) in [
        ("out_f1", s.f),
        ("out_a1", s.a),
        ("out_p1", s.p),
        ("out_i1", s.i),
        ("out_z", t.z),
        ("out_scores", h.scores),
        ("out_types", h.types),
        ("out_next_event", h.next_event),
        ("out_affect", h.affect),
        ("out_attention", h.attention),
    ] {
        compare(&mut result, &mut fields, name, &[1, values.len()], &values)?;
    }
    compare(
        &mut result,
        &mut fields,
        "out_P1",
        &[1, 128, 128],
        &s.plastic,
    )?;
    compare(
        &mut result,
        &mut fields,
        "out_outcome",
        &[1, 32, 8],
        &h.outcome.concat(),
    )?;
    if !fields.is_empty() {
        return Err(invalid("unexpected reference vector fields"));
    }
    Ok(result)
}

/// Check all declared reference cases from the same manifest as the frozen core.
pub fn verify_vectors(root: &Path) -> Result<VectorReport> {
    let bundle = Bundle::open(root)?;
    let core = load_core(&bundle)?;
    let bytes = bundle.bounded_bytes(VECTORS, 16 * 1024 * 1024)?;
    let mut groups = BTreeMap::<String, Fields<'_>>::new();
    for (key, tensor, data) in tensor_blocks(&bytes)? {
        let (name, field) = key
            .split_once("__")
            .ok_or_else(|| invalid("missing reference case name"))?;
        if name.is_empty()
            || name.len() > 96
            || !name
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
        {
            return Err(invalid("invalid reference case name"));
        }
        groups
            .entry(name.into())
            .or_default()
            .insert(field.into(), (tensor, data));
    }
    if groups.is_empty() || groups.len() > 64 {
        return Err(invalid("expected 1 to 64 numerical reference cases"));
    }
    let mut cases = BTreeMap::new();
    let mut compared = 0;
    let mut max_abs_error = 0f32;
    for (name, fields) in groups {
        let result = check(core.model(), fields).map_err(|e| invalid(format!("{name}: {e}")))?;
        compared += result.compared;
        max_abs_error = max_abs_error.max(result.max_abs_error);
        cases.insert(name, result);
    }
    Ok(VectorReport {
        model: core.descriptor,
        plasticity_eta: core.model.config().plasticity.eta,
        cases,
        compared,
        max_abs_error,
    })
}
