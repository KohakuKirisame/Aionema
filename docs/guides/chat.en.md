# Chat with Aster

[简体中文](chat.zh-CN.md) · [Docs](../README.md)

## Open the operator console

From a repository checkout, use Rust 1.85 or newer and a C compiler.

```sh
cargo run --locked -p aionema-gateway --bin aionema -- serve
```

Open [the local console](http://127.0.0.1:8787). On first launch the terminal prints a deployer token once. Paste it into the sign-in form. The **会话** view lets you send text and pictures to Aster. The built-in local rule mode can learn explicit definitions, repeated phrases, personal self-reports, promises and sticker usage. For free-form model responses, open **模型服务**, add a profile, save it and select **使用此服务**. Selection authorizes the profile for the current conversation. New rooms start in local mode, and replacing a profile clears its existing room bindings. Its credential stays in local service configuration outside the life archive.

Try saying `moonstep means a night walk`, then ask `What does moonstep mean?`. In **学习目录**, filter by slang, open the entry and inspect its source message and version. Share a small PNG, JPEG, GIF or WebP with a caption, then ask for that sticker. Images are limited to 2 MiB and 4096 pixels per side. Different conversations have separate catalogs. People are tied to the platform speaker ID in that scope, including people who share a display name.

Only the deployer and explicitly authorized administrators can view the console. To grant or revoke another administrator on the deployment machine, use the same data directory.

```sh
cargo run --locked -p aionema-gateway --bin aionema -- admin add reviewer
cargo run --locked -p aionema-gateway --bin aionema -- admin revoke reviewer
```

The first command prints a new administrator token. Revocation also invalidates that administrator's browser sessions. By default the local data directory is `aionema-data`. Set `AIONEMA_DATA` to choose another directory, or `AIONEMA_LISTEN` to change the loopback listening address. On first startup, a deployer can set their own `AIONEMA_ADMIN_TOKEN` of at least 24 characters. Restarting with the same data reopens the existing life. For group members, connect a trusted messaging adapter to the separate chat ingress. [Adapter contract](adapter.en.md)

Administrators can open an isolated editing branch from the catalog. [Research editing and mainline repairs](research.en.md)

## Replay the synthetic conversation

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

[Native QQ and Telegram adapters](platforms.en.md)
