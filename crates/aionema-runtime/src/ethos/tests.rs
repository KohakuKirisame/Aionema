use super::*;
use aionema_life::ethos::{PARAMETER_COUNT, PARAMETERS, assets::load_preencoded};
use serde_json::json;
use std::sync::OnceLock;

// Construct an actual pinned synthetic bundle so every resume goes through the production loader.
fn core() -> &'static LoadedCore {
    static MODEL: OnceLock<LoadedCore> = OnceLock::new();
    MODEL.get_or_init(|| {
        let dir = tempfile::tempdir().unwrap();
        let mut header = serde_json::Map::new();
        let mut payload = vec![0u8; PARAMETER_COUNT * 4];
        let mut offset = 0;
        for param in PARAMETERS {
            let end = offset + param.shape.iter().product::<usize>() * 4;
            if param.name == "fast.bias_ih" {
                let idx = offset + 2 * 384 * 4;
                payload[idx..idx + 4].copy_from_slice(&1f32.to_le_bytes());
            }
            header.insert(
                param.name.into(),
                json!({
                    "dtype": "F32", "shape": param.shape, "data_offsets": [offset,end],
                }),
            );
            offset = end;
        }
        let mut index = serde_json::to_vec(&header).unwrap();
        index.resize(index.len().next_multiple_of(8), b' ');
        let mut model = (index.len() as u64).to_le_bytes().to_vec();
        model.extend(index);
        model.extend(payload);
        let fingerprint = format!("{:x}", Sha256::digest(&model));
        std::fs::write(dir.path().join("model.safetensors"), model).unwrap();
        let manifest = json!({
            "model_id": "synthetic-fp32", "architecture":"GRU-multiscale-delta-plasticity",
            "parameter_count":PARAMETER_COUNT, "state_schema":"ethos-state-v1",
            "feature_schema":"ethos-event-v1","action_schema":"ethos-action-v1",
            "dtype":{"state":"float32","weights":"float32"},
            "state_shapes":{"f":[384],"a":[128],"p":[320],"i":[192],"P":[128,128]},
            "artifacts":{"model.safetensors":fingerprint}
        });
        std::fs::write(
            dir.path().join("manifest.json"),
            serde_json::to_vec(&manifest).unwrap(),
        )
        .unwrap();
        load_preencoded(dir.path()).unwrap()
    })
}
fn request(events: Vec<EventInput>) -> Request {
    Request {
        life: serde_json::from_str("\"a2c15177-15bf-47ca-a3d2-becc43fb41dc\"").unwrap(),
        scope: Scope {
            platform: "replay".into(),
            account: "synthetic".into(),
            audience: Audience::Group,
            conversation: "room".into(),
            topic: None,
        },
        branch: "synthetic-control".into(),
        initial_state: None,
        candidates: vec![],
        events,
    }
}
fn frame(n: u64, mode: Mode) -> EventInput {
    let mut x = vec![0.; 512];
    let kind = match mode {
        Mode::Active => 0,
        Mode::Idle => 4,
        Mode::SelfReflection => 3,
        Mode::Padding => 7,
    };
    x[384 + kind] = 1.;
    x[416..424].fill(1.);
    EventInput {
        sequence: n,
        id: format!("synthetic-{n}"),
        mode,
        x,
        dt_seconds: 0.1,
        caps: [0.; 3],
        evidence: None,
        candidates: None,
    }
}

#[test]
fn event_metadata_matches_the_signed_and_unsigned_v1_ranges() {
    let scope = request(vec![]).scope;
    for index in 8..31 {
        let mut input = frame(1, Mode::Active);
        input.x[384 + index] = -0.5;
        input.x[416 + index] = 1.;
        assert_eq!(
            frame_features(&input, &scope).is_ok(),
            matches!(index, 9 | 10 | 18 | 20..=22),
            "slot {index}"
        );
    }
}

#[test]
fn legacy_checkpoints_retain_their_wire_format_and_reject_other_operators() {
    let mut cp = replay(core(), request(vec![frame(1, Mode::Active)]), None)
        .unwrap()
        .checkpoint;
    let saved = serde_json::to_value(&cp).unwrap();
    assert!(saved["model"].get("operators_sha256").is_none());
    let old = serde_json::from_value(saved).unwrap();
    assert_eq!(
        replay(core(), request(vec![]), Some(old))
            .unwrap()
            .checkpoint,
        cp
    );
    // Same manifest and weights, with a syntactically valid checksum for a different operator set.
    cp.model.operators_sha256 = Some("a".repeat(64));
    cp.checksum = cp.checksum().unwrap();
    let err = replay(core(), request(vec![]), Some(cp)).unwrap_err();
    assert!(err.to_string().contains("operators differ"));
}

#[test]
fn restored_trajectory_ignores_identical_last_event_across_padding_and_pins_state() {
    let core = core();
    let first = frame(1, Mode::Active);
    let mut pad = frame(2, Mode::Padding);
    pad.dt_seconds = 2592000.;
    let idle = frame(3, Mode::Idle);
    let whole = replay(
        core,
        request(vec![first.clone(), pad.clone(), idle.clone()]),
        None,
    )
    .unwrap();
    let one = replay(core, request(vec![first.clone()]), None).unwrap();
    let padded = replay(
        core,
        request(vec![pad.clone()]),
        Some(one.checkpoint.clone()),
    )
    .unwrap();
    let checkpoint = padded.checkpoint;
    assert_eq!(checkpoint.state, one.checkpoint.state);
    assert_eq!(checkpoint.logical_seconds, one.checkpoint.logical_seconds);
    assert_eq!(
        checkpoint.event_chain_sha256,
        one.checkpoint.event_chain_sha256
    );
    assert_eq!(
        (
            checkpoint.sequence,
            checkpoint.committed_sequence,
            checkpoint.event_count
        ),
        (2, 1, 1)
    );
    let bytes = serde_json::to_vec(&checkpoint).unwrap();
    let restored = serde_json::from_slice(&bytes).unwrap();
    let resumed = replay(
        core,
        request(vec![first.clone(), pad, idle.clone()]),
        Some(restored),
    )
    .unwrap();
    assert_eq!(whole.checkpoint, resumed.checkpoint);
    assert_eq!(whole.z, resumed.z);
    assert_eq!(
        resumed.checkpoint.logical_seconds,
        2. * f64::from(first.dt_seconds)
    );
    let repeated = replay(core, request(vec![idle]), Some(whole.checkpoint.clone())).unwrap();
    assert_eq!(repeated.checkpoint, whole.checkpoint);
    assert!(repeated.ranks.is_empty());

    let mut tampered = checkpoint.clone();
    tampered.state.a[3] = 0.5;
    assert!(replay(core, request(vec![]), Some(tampered)).is_err());
    let mut prior = request(vec![]);
    prior.scope.conversation = "other-room".into();
    assert!(replay(core, prior, Some(checkpoint.clone())).is_err());
    let mut moved = checkpoint.clone();
    moved.model.manifest_sha256 = "3".repeat(64);
    assert!(replay(core, request(vec![]), Some(moved)).is_err());
    let mut reborn = request(vec![]);
    reborn.initial_state = Some(State::initial());
    assert!(replay(core, reborn, Some(checkpoint)).is_err());
}

#[test]
fn rejects_stale_conflicting_relabelled_or_unauthorized_frames() {
    let first = frame(1, Mode::Active);
    let cp = replay(core(), request(vec![first.clone()]), None)
        .unwrap()
        .checkpoint;
    let mut conflict = first.clone();
    conflict.dt_seconds += 1.;
    assert!(replay(core(), request(vec![conflict]), Some(cp.clone())).is_err());
    let mut reused = first.clone();
    reused.sequence = 2;
    assert!(replay(core(), request(vec![reused]), Some(cp.clone())).is_err());
    assert!(
        replay(
            core(),
            request(vec![frame(3, Mode::Active)]),
            Some(cp.clone())
        )
        .is_err()
    );
    let two = replay(core(), request(vec![frame(2, Mode::Active)]), Some(cp))
        .unwrap()
        .checkpoint;
    assert!(replay(core(), request(vec![first]), Some(two)).is_err());
    let mut early = frame(1, Mode::Active);
    early.x[416 + 23] = 1.;
    assert!(replay(core(), request(vec![early]), None).is_err());
    let mut leaked = frame(1, Mode::Active);
    leaked.x[384 + 16] = 0.4;
    assert!(replay(core(), request(vec![leaked]), None).is_err());
    let mut disguised = frame(1, Mode::Active);
    disguised.caps[1] = 0.005;
    assert!(replay(core(), request(vec![disguised]), None).is_err());
    assert!(replay(core(), request(vec![frame(1, Mode::SelfReflection)]), None).is_err());
}

#[test]
fn rank_only_request_filters_invalid_candidates_and_preserves_checkpoint() {
    let cp = replay(core(), request(vec![]), None).unwrap().checkpoint;
    let mut read = request(vec![]);
    let mut valid = Candidate {
        features: vec![0.; 416],
        type_id: 3,
        valid: true,
    };
    valid.features[384 + 3] = 1.;
    read.candidates = vec![
        Candidate {
            valid: false,
            ..valid.clone()
        },
        valid.clone(),
        valid,
    ];
    let result = replay(core(), read.clone(), Some(cp.clone())).unwrap();
    assert_eq!(result.checkpoint, cp);
    assert_eq!(result.ranks[0].best, 1);
    assert!(result.ranks[0].near_tie);
    assert_eq!(result.heads.unwrap().scores[0], -1e9);
    read.candidates[1].features[384] = 1.;
    assert!(replay(core(), read, Some(cp)).is_err());
}
