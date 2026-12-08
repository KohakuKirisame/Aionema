//! Offline loading of the frozen Ethos core. Reading a bundle never executes its contents.
//!
//! The guide's v1 manifest binds each relative artifact path to its SHA-256. A core
//! bundle needs only `model.safetensors` for preencoded input. For text asset inspection,
//! the optional `text_assets` object names three additional entries in `artifacts`:
//! `encoder_weights`, `tokenizer`, and `retriever`. The latter identifies the frozen
//! retrieval configuration. This check verifies bytes and the supplied memory projection;
//! implementing the matching tokenizer, feature generation and retrieval is a host concern.

use super::{Ethos5M, PARAMETER_COUNT, PARAMETERS, Tensor};
use serde::de::{Error as _, MapAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs::{self, File};
use std::io::{self, Read};
use std::marker::PhantomData;
use std::path::{Path, PathBuf};

const MODEL: &str = "model.safetensors";
const PROJECTION: &str = "memory_projection.safetensors";
const INITIAL: &str = "initial_state.safetensors";
const HEADER_LIMIT: usize = 1 << 20;
const STATE: &[(&str, &[usize])] = &[
    ("f", &[384]),
    ("a", &[128]),
    ("p", &[320]),
    ("i", &[192]),
    ("P", &[128, 128]),
];

/// The manifest hash pins both the selected model and the rest of its declared ABI assets.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Descriptor {
    pub model_id: String,
    pub manifest_sha256: String,
    pub model_sha256: String,
    pub state_schema: String,
    pub feature_schema: String,
    pub action_schema: String,
}

pub struct LoadedCore {
    model: Ethos5M,
    descriptor: Descriptor,
}

impl LoadedCore {
    pub fn model(&self) -> &Ethos5M {
        &self.model
    }

    pub fn descriptor(&self) -> &Descriptor {
        &self.descriptor
    }
}

pub struct TextAssets {
    pub descriptor: Descriptor,
    pub encoder_revision: String,
    pub memory_projection: MemoryProjection,
}

/// A frozen row-major FP32 matrix from the selected bundle, never regenerated from a seed.
pub struct MemoryProjection {
    pub sha256: String,
    values: Vec<f32>,
}

impl MemoryProjection {
    /// Project the L2-normalized mean of up to four previously authorized memory vectors.
    /// The caller selects the records and enforces their permissions before this pure call.
    pub fn project(&self, vectors: &[Vec<f32>]) -> Result<Vec<f32>> {
        if vectors.len() > 4 {
            return Err(invalid("memory retrieval allows at most four records"));
        }
        let mut mean = [0.0_f64; 384];
        if vectors.is_empty() {
            return Ok(vec![0.; 64]);
        }
        for vector in vectors {
            if vector.len() != mean.len() || vector.iter().any(|v| !v.is_finite()) {
                return Err(invalid("memory vector must contain 384 finite FP32 values"));
            }
            for (sum, &v) in mean.iter_mut().zip(vector) {
                *sum += f64::from(v);
            }
        }
        for v in &mut mean {
            *v /= vectors.len() as f64;
        }
        normalize(&mut mean);
        let mut out = [0.0_f64; 64];
        for (v, row) in mean.into_iter().zip(self.values.chunks_exact(64)) {
            for (sum, &weight) in out.iter_mut().zip(row) {
                *sum += v * f64::from(weight);
            }
        }
        normalize(&mut out);
        Ok(out.into_iter().map(|v| v as f32).collect())
    }
}

// Wider accumulation preserves finite norms for the full input range of stored FP32 data.
fn normalize(values: &mut [f64]) {
    let length = values.iter().map(|v| v * v).sum::<f64>().sqrt();
    if length != 0. {
        for v in values {
            *v /= length;
        }
    }
}

#[derive(Debug)]
pub struct AssetError(String);
impl fmt::Display for AssetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for AssetError {}
type Result<T> = std::result::Result<T, AssetError>;

fn invalid(message: impl Into<String>) -> AssetError {
    AssetError(message.into())
}

/// Read an object without JSON's usual last-key-wins behavior for arbitrary map keys.
fn unique_map<'de, D, V>(d: D) -> std::result::Result<BTreeMap<String, V>, D::Error>
where
    D: Deserializer<'de>,
    V: Deserialize<'de>,
{
    struct Unique<V>(PhantomData<V>);
    impl<'de, V: Deserialize<'de>> Visitor<'de> for Unique<V> {
        type Value = BTreeMap<String, V>;
        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("an object with unique keys")
        }
        fn visit_map<A: MapAccess<'de>>(
            self,
            mut map: A,
        ) -> std::result::Result<Self::Value, A::Error> {
            let mut out = BTreeMap::new();
            while let Some((name, value)) = map.next_entry::<String, V>()? {
                if out.insert(name, value).is_some() {
                    return Err(A::Error::custom("duplicate key"));
                }
            }
            Ok(out)
        }
    }
    d.deserialize_map(Unique(PhantomData))
}

#[derive(Deserialize)]
struct Dtypes {
    weights: String,
    state: String,
}
#[derive(Deserialize)]
struct Encoder {
    id: String,
    revision: String,
}
#[derive(Deserialize)]
struct TextPaths {
    encoder_weights: String,
    tokenizer: String,
    retriever: String,
}
#[derive(Deserialize)]
struct Manifest {
    model_id: String,
    architecture: String,
    parameter_count: usize,
    state_schema: String,
    feature_schema: String,
    action_schema: String,
    dtype: Dtypes,
    #[serde(deserialize_with = "unique_map")]
    state_shapes: BTreeMap<String, Vec<usize>>,
    #[serde(deserialize_with = "unique_map")]
    artifacts: BTreeMap<String, String>,
    encoder: Option<Encoder>,
    text_assets: Option<TextPaths>,
}

fn hex_digest(s: &str, len: usize) -> bool {
    s.len() == len
        && s.bytes()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
}

fn artifact_path(root: &Path, name: &str) -> Result<PathBuf> {
    let mut path = root.to_path_buf();
    for component in name.split('/') {
        if component.is_empty()
            || matches!(component, "." | "..")
            || component.contains(['\\', ':'])
            || component.chars().any(char::is_control)
        {
            return Err(invalid(format!("invalid relative artifact path: {name:?}")));
        }
        path.push(component);
        let info = fs::symlink_metadata(&path).map_err(|e| invalid(format!("{name}: {e}")))?;
        if info.file_type().is_symlink() {
            return Err(invalid(format!("symlink in artifact path: {name}")));
        }
    }
    Ok(path)
}

fn open_asset(root: &Path, name: &str) -> Result<File> {
    let path = artifact_path(root, name)?;
    let checked = fs::metadata(&path).map_err(|e| invalid(format!("{name}: {e}")))?;
    if !checked.is_file() || checked.len() == 0 {
        return Err(invalid(format!("expected nonempty regular file: {name}")));
    }
    let file = File::open(&path).map_err(|e| invalid(format!("{name}: {e}")))?;
    let inside = path
        .canonicalize()
        .map_err(|e| invalid(format!("{name}: {e}")))?;
    let opened = file
        .metadata()
        .map_err(|e| invalid(format!("{name}: {e}")))?;
    if !inside.starts_with(root) || !opened.is_file() || opened.len() == 0 {
        return Err(invalid(format!("invalid installed asset: {name}")));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if (opened.dev(), opened.ino()) != (checked.dev(), checked.ino()) {
            return Err(invalid(format!("asset changed while opening: {name}")));
        }
    }
    Ok(file)
}

fn read_small(file: File, name: &str, limit: usize) -> Result<Vec<u8>> {
    let mut bytes = vec![];
    file.take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| invalid(format!("{name}: {e}")))?;
    if bytes.len() > limit {
        return Err(invalid(format!("asset exceeds size bound: {name}")));
    }
    Ok(bytes)
}

fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

struct Bundle {
    root: PathBuf,
    manifest: Manifest,
    manifest_sha256: String,
}

impl Bundle {
    fn open(root: &Path) -> Result<Self> {
        let root = root
            .canonicalize()
            .map_err(|e| invalid(format!("bundle: {e}")))?;
        let bytes = read_small(
            open_asset(&root, "manifest.json")?,
            "manifest.json",
            HEADER_LIMIT,
        )?;
        let m: Manifest =
            serde_json::from_slice(&bytes).map_err(|e| invalid(format!("manifest.json: {e}")))?;
        if m.model_id.trim().is_empty()
            || m.architecture != "GRU-multiscale-delta-plasticity"
            || m.parameter_count != PARAMETER_COUNT
            || m.state_schema != "ethos-state-v1"
            || m.feature_schema != "ethos-event-v1"
            || m.action_schema != "ethos-action-v1"
            || m.dtype.weights != "float32"
            || m.dtype.state != "float32"
            || m.state_shapes.len() != STATE.len()
            || STATE
                .iter()
                .any(|(n, s)| m.state_shapes.get(*n).map(Vec::as_slice) != Some(*s))
        {
            return Err(invalid(
                "incompatible Ethos core or state/feature/action ABI",
            ));
        }
        if let Some(e) = &m.encoder {
            if e.id != "intfloat/multilingual-e5-small"
                || !(hex_digest(&e.revision, 40) || hex_digest(&e.revision, 64))
            {
                return Err(invalid(
                    "encoder must identify a pinned multilingual-e5-small revision",
                ));
            }
        }
        if m.artifacts.contains_key("manifest.json")
            || m.artifacts.values().any(|v| !hex_digest(v, 64))
        {
            return Err(invalid(
                "invalid manifest artifact digest or self-reference",
            ));
        }
        Ok(Self {
            root,
            manifest: m,
            manifest_sha256: hash(&bytes),
        })
    }

    fn descriptor(&self) -> Result<Descriptor> {
        let m = &self.manifest;
        let model_sha256 = m
            .artifacts
            .get(MODEL)
            .ok_or_else(|| invalid("manifest does not pin model.safetensors"))?
            .clone();
        Ok(Descriptor {
            model_id: m.model_id.clone(),
            manifest_sha256: self.manifest_sha256.clone(),
            model_sha256,
            state_schema: m.state_schema.clone(),
            feature_schema: m.feature_schema.clone(),
            action_schema: m.action_schema.clone(),
        })
    }

    fn bounded_bytes(&self, name: &str, limit: usize) -> Result<Vec<u8>> {
        let expected = self
            .manifest
            .artifacts
            .get(name)
            .ok_or_else(|| invalid(format!("manifest does not pin {name}")))?;
        let bytes = read_small(open_asset(&self.root, name)?, name, limit)?;
        if hash(&bytes) != *expected {
            return Err(invalid(format!("SHA-256 mismatch: {name}")));
        }
        Ok(bytes)
    }

    fn verify_remaining(&self, except: &[&str]) -> Result<()> {
        for (name, expected) in &self.manifest.artifacts {
            if except.contains(&name.as_str()) {
                continue;
            }
            let mut file = open_asset(&self.root, name)?;
            let mut hasher = Sha256::new();
            io::copy(&mut file, &mut hasher).map_err(|e| invalid(format!("{name}: {e}")))?;
            if format!("{:x}", hasher.finalize()) != *expected {
                return Err(invalid(format!("SHA-256 mismatch: {name}")));
            }
        }
        Ok(())
    }

    fn model(&self) -> Result<Ethos5M> {
        let spec: Vec<_> = PARAMETERS.iter().map(|v| (v.name, v.shape)).collect();
        let bytes = self.bounded_bytes(MODEL, 8 + HEADER_LIMIT + PARAMETER_COUNT * 4)?;
        let tensors = decode(&bytes, &spec, false)?;
        Ethos5M::from_tensors(tensors).map_err(|e| invalid(format!("{MODEL}: {e}")))
    }

    fn initial(&self) -> Result<()> {
        if self.manifest.artifacts.contains_key(INITIAL) {
            let bytes = self.bounded_bytes(INITIAL, 8 + HEADER_LIMIT + 69_632)?;
            let tensors = decode(&bytes, STATE, false)?;
            if tensors.values().flat_map(|t| &t.values).any(|&v| v != 0.) {
                return Err(invalid("distributed initial state must be zero"));
            }
        }
        Ok(())
    }

    fn projection(&self) -> Result<MemoryProjection> {
        let bytes = self.bounded_bytes(PROJECTION, 8 + HEADER_LIMIT + 384 * 64 * 4)?;
        let matrix = decode(&bytes, &[("projection", &[384, 64])], true)?
            .into_values()
            .next()
            .expect("checked single projection matrix");
        Ok(MemoryProjection {
            sha256: self.manifest.artifacts[PROJECTION].clone(),
            values: matrix.values,
        })
    }
}

/// Load a core explicitly selected by the host. Its inputs are already encoded FP32 tensors.
pub fn load_preencoded(root: &Path) -> Result<LoadedCore> {
    let bundle = Bundle::open(root)?;
    bundle.verify_remaining(&[MODEL, INITIAL, PROJECTION])?;
    bundle.initial()?;
    if bundle.manifest.artifacts.contains_key(PROJECTION) {
        bundle.projection()?;
    }
    let model = bundle.model()?;
    Ok(LoadedCore {
        model,
        descriptor: bundle.descriptor()?,
    })
}

/// Verify the manifest and the projection file independently of the model weights or text encoder.
/// The guide leaves its tensor key open; exactly one finite FP32 `[384,64]` matrix is accepted.
pub fn load_projection(root: &Path) -> Result<MemoryProjection> {
    Bundle::open(root)?.projection()
}

/// Inspect the declared dependencies of a raw-text frontend. This does not execute an encoder or retriever.
pub fn verify_text_assets(root: &Path) -> Result<TextAssets> {
    let bundle = Bundle::open(root)?;
    let encoder = bundle
        .manifest
        .encoder
        .as_ref()
        .ok_or_else(|| invalid("text assets lack a pinned encoder revision"))?;
    let paths = bundle
        .manifest
        .text_assets
        .as_ref()
        .ok_or_else(|| invalid("text assets lack encoder, tokenizer and retriever paths"))?;
    let required = [
        MODEL,
        PROJECTION,
        "feature_schema.json",
        "action_schema.json",
        paths.encoder_weights.as_str(),
        paths.tokenizer.as_str(),
        paths.retriever.as_str(),
    ];
    if required.iter().collect::<BTreeSet<_>>().len() != required.len()
        || required
            .iter()
            .any(|n| !bundle.manifest.artifacts.contains_key(*n))
    {
        return Err(invalid("each text asset needs a distinct, pinned path"));
    }
    let mut verified = vec![MODEL, INITIAL, PROJECTION];
    for name in [
        "feature_schema.json",
        "action_schema.json",
        &paths.tokenizer,
        &paths.retriever,
    ] {
        if !name.ends_with(".json") {
            continue;
        }
        let bytes = bundle.bounded_bytes(name, 32 << 20)?;
        let json: serde_json::Value =
            serde_json::from_slice(&bytes).map_err(|e| invalid(format!("{name}: {e}")))?;
        if json.as_object().is_none_or(|o| o.is_empty()) {
            return Err(invalid(format!("expected a nonempty JSON object: {name}")));
        }
        verified.push(name);
    }
    bundle.verify_remaining(&verified)?;
    bundle.initial()?;
    let _ = bundle.model()?;
    let memory_projection = bundle.projection()?;
    Ok(TextAssets {
        descriptor: bundle.descriptor()?,
        encoder_revision: encoder.revision.clone(),
        memory_projection,
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HeaderTensor {
    dtype: String,
    shape: Vec<usize>,
    data_offsets: [usize; 2],
}
#[derive(Deserialize)]
#[serde(untagged)]
enum HeaderEntry {
    Tensor(HeaderTensor),
    Metadata(BTreeMap<String, String>),
}
#[derive(Deserialize)]
struct Header(#[serde(deserialize_with = "unique_map")] BTreeMap<String, HeaderEntry>);

/// Decode only after the tensor list, shapes and contiguous offsets account for the entire payload.
fn decode(
    bytes: &[u8],
    spec: &[(&str, &[usize])],
    unnamed_projection: bool,
) -> Result<BTreeMap<String, Tensor>> {
    let prefix = bytes
        .get(..8)
        .ok_or_else(|| invalid("truncated safetensors length"))?;
    let size = u64::from_le_bytes(prefix.try_into().expect("eight-byte prefix"));
    if size == 0 || size > HEADER_LIMIT as u64 {
        return Err(invalid("invalid safetensors header length"));
    }
    let end = 8 + size as usize;
    let header = bytes
        .get(8..end)
        .filter(|v| v.first() == Some(&b'{'))
        .ok_or_else(|| invalid("invalid safetensors header"))?;
    let Header(entries) = serde_json::from_slice(header)
        .map_err(|e| invalid(format!("invalid safetensors header: {e}")))?;
    let data = &bytes[end..];
    let mut blocks = vec![];
    for (name, entry) in entries {
        let tensor = match (name.as_str(), entry) {
            ("__metadata__", HeaderEntry::Metadata(fields)) => {
                drop(fields);
                continue;
            }
            ("__metadata__", _) | (_, HeaderEntry::Metadata(_)) => {
                return Err(invalid("invalid safetensors metadata"));
            }
            (_, HeaderEntry::Tensor(t)) => t,
        };
        let shape = if unnamed_projection {
            Some(spec[0].1)
        } else {
            spec.iter().find(|(n, _)| *n == name).map(|p| p.1)
        };
        let shape = shape.ok_or_else(|| invalid(format!("unexpected tensor: {name}")))?;
        let [lo, hi] = tensor.data_offsets;
        if name.is_empty()
            || tensor.dtype != "F32"
            || shape != tensor.shape
            || hi > data.len()
            || hi.checked_sub(lo) != Some(shape.iter().product::<usize>() * 4)
        {
            return Err(invalid(format!(
                "wrong dtype, shape or byte extent: {name}"
            )));
        }
        blocks.push((lo, hi, name, tensor.shape));
    }
    if blocks.len() != spec.len() {
        return Err(invalid("incomplete safetensors tensor list"));
    }
    blocks.sort_unstable_by_key(|b| b.0);
    let mut cursor = 0;
    for (lo, hi, ..) in &blocks {
        if *lo != cursor {
            return Err(invalid("noncontiguous or overlapping safetensors offsets"));
        }
        cursor = *hi;
    }
    if cursor != data.len() {
        return Err(invalid("unclaimed safetensors payload"));
    }
    let mut out = BTreeMap::new();
    for (lo, hi, name, shape) in blocks {
        let mut values = Vec::with_capacity((hi - lo) / 4);
        for bytes in data[lo..hi].chunks_exact(4) {
            let value = f32::from_le_bytes(bytes.try_into().expect("four-byte chunk"));
            if !value.is_finite() {
                return Err(invalid(format!("nonfinite FP32 value: {name}")));
            }
            values.push(value);
        }
        out.insert(name, Tensor { shape, values });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(header: &str, values: &[f32]) -> Vec<u8> {
        let mut bytes = (header.len() as u64).to_le_bytes().to_vec();
        bytes.extend_from_slice(header.as_bytes());
        for v in values {
            bytes.extend_from_slice(&v.to_le_bytes());
        }
        bytes
    }

    #[test]
    fn safetensors_requires_exact_unique_tensors_and_complete_disjoint_extents() {
        let first = r#""a":{"dtype":"F32","shape":[1],"data_offsets":[4,8]}"#;
        let second = r#""b":{"dtype":"F32","shape":[1],"data_offsets":[0,4]}"#;
        let spec: &[(&str, &[usize])] = &[("a", &[1]), ("b", &[1])];
        let header = format!("{{{first},{second}}}");
        let good = decode(&fixture(&header, &[2., 3.]), spec, false).unwrap();
        assert_eq!(good["a"].values, [3.]);
        assert_eq!(good["b"].values, [2.]);
        for bad in [
            format!("{{{first},{first},{second}}}"),
            header.replace("[4,8]", "[0,4]"),
            header.replace("[4,8]", "[8,12]"),
            header.replace("F32", "F64"),
            header.replace("[1]", "[2]"),
        ] {
            assert!(decode(&fixture(&bad, &[2., 3.]), spec, false).is_err());
        }
        assert!(decode(&fixture(&header, &[2., 3., 4.]), spec, false).is_err());
        assert!(decode(&fixture(&header, &[f32::NAN, 3.]), spec, false).is_err());
    }

    #[test]
    fn memory_readout_uses_supplied_matrix_then_normalizes() {
        let mut projection = MemoryProjection {
            sha256: String::new(),
            values: vec![0.; 384 * 64],
        };
        projection.values[5] = 1.;
        projection.values[64 + 7] = 0.5;
        let mut x = vec![0.; 384];
        x[0] = 3.;
        let mut y = vec![0.; 384];
        y[1] = 8.;
        let out = projection.project(&[x.clone(), y]).unwrap();
        assert!((out[5] - 0.6).abs() < 1e-6 && (out[7] - 0.8).abs() < 1e-6);
        assert_eq!(projection.project(&[]).unwrap(), vec![0.; 64]);
        assert_eq!(projection.project(&[vec![0.; 384]]).unwrap(), vec![0.; 64]);
        assert!(projection.project(&[vec![0.; 383]]).is_err());
        assert!(projection.project(&vec![x.clone(); 5]).is_err());
        x[0] = f32::INFINITY;
        assert!(projection.project(&[x]).is_err());
    }
}
