# Reproduce the star-chart baseline

[简体中文](research.zh-CN.md) · [Docs](../README.md)

The question is whether an unaddressed invitation reaches the subject before the topic closes. Compare two attention policies on the same synthetic stream. The clock, event order and response for each model call are fixed. The subject sees only delivered events in authorized scopes.

## Reproduce the run

From a checkout of this repository, use Rust 1.85 or newer and a C compiler. Fetch the locked dependencies once, then run offline.

```sh
cargo fetch --locked
cargo run --offline --locked -p aionema-research --bin aionema-replay
cargo test --offline --workspace --locked
```

Star-chart fixture v1 has SHA-256 `08d41c7b8d7fd50fb1ee5601afc836e145da2478940930708281154b0ef7195a`. The hash covers the birth profile, events, environment steps and fixed outputs. Each run allocates a fresh LifeId. Compare the traces, evidence IDs and totals across runs. [Synthetic fixture](../../crates/aionema-research/src/star_chart.rs)

| Policy | Nominated | Gated | Model calls | Input bytes | Declined | Chose silence | Expired | Simulated deliveries |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| MentionsOnly | 3 | 1 | 3 | 955 | 1 | 1 | 1 | 0 |
| Relevant | 4 | 0 | 4 | 1,552 | 1 | 1 | 1 | 1 |

Input bytes measure the serialized context passed to the fixed provider. Each run also contains one event withheld by the environment. Expiry here counts the queued reply overtaken by another group member’s answer.

## Audit one decision

1. Find the `nominated` and `decision` rows for `chart-question` under `Relevant`. Their evidence list contains `chart-question` and `correction`. The correction is version 2 of the group promise.
2. Follow the `receipt` row to `mock/chart-question`. The private promise uses the same lookup key in another conversation. Its event ID stays outside the group decision.
3. Follow `timing` to the `answered` stage. A reply was prepared, then suppressed after `already-answered` arrived. The environment also records `lost`, which has no subject trace.
4. Compare the `Totals` rows. The extra call and delivered reply under `Relevant` belong to the unaddressed question. This fixed-output comparison measures the attention and delivery path. Testing whether a changed memory alters a model’s choice requires fresh inference.

## Inspect identity and memory across a restart

```sh
cargo run --offline --locked -p aionema-research --bin aionema-ledger -- birth study.db
cargo run --offline --locked -p aionema-research --bin aionema-ledger -- inspect study.db
```

Use a fresh filename for birth. Both processes should report the same LifeId and revision 5. For effective time 2, the group knew the red-chart promise at recording time 3 and the blue correction at recording time 5. The ledger contains a checkpoint at that revision. The storage tests reopen earlier checkpoints and exercise two competing instances, stale model output, lease expiry and recovery after an interrupted handoff. [Storage contracts](../../crates/aionema-research/src/ledger_tests.rs)

[Run fresh inference with your model provider](providers.en.md)
