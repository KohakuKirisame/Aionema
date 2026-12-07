# Meet Aster in the star-chart replay

[简体中文](chat.zh-CN.md) · [Docs](../README.md)

Aster is the companion in this local demo. Watch a synthetic group conversation, see why it goes quiet, and save its memories for another session. The included model choices and simulated sender work without a chat account or an API key.

## Run the conversation

You need Git, Rust 1.85 or newer with Cargo, and a C compiler to build the bundled SQLite library. The first build downloads the locked dependencies.

```sh
git clone https://github.com/KohakuKirisame/Aionema.git
cd Aionema
cargo run --locked -p aionema-research --bin aionema-replay
```

The program prints two runs of the same exchange. Look for `chart-question`. Under `MentionsOnly` it is marked `gated` because nobody called Aster by name. Under `Relevant`, the question reaches a decision. Its evidence includes `correction`, the group message where Aster promised to bring the blue chart. The receipt is `mock/chart-question`.

Other lines explain different kinds of quiet. At `sing`, Aster declines. At `quiet`, Aster chooses silence. At `timing`, a second speaker answers while a reply is waiting to go out. The invitation named `lost` appears only in the environment log.

## Meet the same Aster again

Use these commands from the repository root to create a database and read it in a second process.

```sh
cargo run --locked -p aionema-research --bin aionema-ledger -- birth aster.db
cargo run --locked -p aionema-research --bin aionema-ledger -- inspect aster.db
```

Compare the UUID after `Born` with the one after `Reopened`. They match. The group’s original promise appears as `v1` with `[promise]`. Its correction appears as `v2` with `[correction]`. Both answers concern the same moment in the story. The second uses information Aster received later.

Keep `aster.db` to inspect it again. Each `birth` needs a fresh database. Use another filename to create another life. For a one-time demo, run `cargo run --locked -p aionema-research --bin aionema-ledger` and it will use a temporary directory.

[See how the research replay measures choices](research.en.md)

[Run fresh inference with your model provider](providers.en.md)
