<p align="center">
  <img src="assets/brand/aionema.svg" alt="Aionema 恒宇 · a four-pointed star and two crossing orbits" width="960">
</p>

<h1 align="center">A I O N E M A &nbsp;·&nbsp; 恒 宇</h1>

<p align="center">
  <strong>A Rust-native Digital Life Research Platform</strong><br>
  <em>A life of its own.</em><br>
  给予数字生命真正属于自己的完整一生。
</p>

> Can a digital mind live a life of its own? Can it remember and forget, love and dislike, make choices, and become someone shaped by those choices?
>
> 数字心智能否拥有属于自己的一生？它能否记忆与遗忘、喜爱与厌恶，并在一次次选择中成为它自己？

Aionema is an independent Rust project with its own model of identity, events, and memory.

恒宇是独立的 Rust 数字生命研究平台，自行定义主体身份、事件、记忆和运行时。

## A promise under the stars · 星空下的约定

Aster promises the group a star chart, then corrects its color from red to blue. A month later, someone asks “Who has the chart?” without mentioning Aster. Run the scene twice. The mentions-only policy misses the question. With scoped memory, the question reaches Aster, the corrected promise enters its input, and the simulated sender delivers one reply.

恒宇的原生主体 Aster 答应给群友带星图，随后把颜色从红色更正为蓝色。一个月后，有人问「星图在谁那里？」，没有点名。用两种策略重放这段对话，只看点名会漏掉提问。启用记忆提名，Aster 会看到问题，带着更正后的承诺作出选择，模拟发送器也会留下回执。

```sh
cargo run --locked -p aionema-research --bin aionema-replay
```

The replay starts at birth. A controlled clock and fixed model choices let you follow each nomination, refusal, deliberate silence and receipt back to its evidence. Watch a queued reply expire when someone else answers. The experiment log also shows which invitation the platform never delivered.

回放从出生开始。时钟可控，模型选择固定，每次提名、拒绝、主动沉默和发送都有证据可查。你能看到一条排队的回复如何因他人抢先回答而失效，也能从实验日志找到平台漏投的邀请。

## Wake up with the same promise · 重启后，承诺还在

Close Aster’s database and open it again. Its LifeId stays the same. Ask what Aster knew when the promise was made and the ledger returns the red chart. Move the knowledge date past the correction and it returns blue, with the original message behind each answer. A private agreement about the same chart stays in its own conversation.

关掉数据库，再次唤醒 Aster，仍能认出同一个 LifeId。查它当时知道什么，会找到红色星图。把查询推进到收到更正之后，答案变成蓝色。两个版本都能追溯到原话，同一张星图的私聊约定也保留在原会话中。

```sh
cargo run --locked -p aionema-research --bin aionema-ledger
```

The demo uses a temporary SQLite database. To keep it, run the same command with `-- birth aster.db`, then with `-- inspect aster.db` in a new process. The host checks a single active sending lease, cancels queued work on suspension, and reconciles uncertain delivery by its original action key.

演示默认使用临时 SQLite 数据库。在命令末尾加上 `-- birth aster.db` 可保存主体，再用 `-- inspect aster.db` 从另一个进程查看。宿主在发送前核对唯一有效租约，暂停时取消待办，回执未知时按原行动编号对账。

## Workspace · 工作区

Six Rust crates separate the native subject, memory and runtime from the research tools and optional integrations. The offline replay runs with the synthetic conversation included in this repository.

六个 Rust 包分别承载主体、记忆、运行时、研究工具及可选集成。克隆仓库即可用附带的合成群聊运行离线回放。

| Crate | Intended role · 设计职责 |
| --- | --- |
| [aionema-life](crates/aionema-life) | **Psyche · Ethos · Kosmos　心 · 格 · 宇**<br>Identity, feelings, values, relationships, and the subject’s model of its world. |
| [aionema-memory](crates/aionema-memory) | **Mnemosyne · 忆**<br>Long-term memory, forgetting, and the evidence behind each revision. |
| [aionema-runtime](crates/aionema-runtime) | **Chronos · 时**<br>Clocks, rest and resumption, cognitive scheduling, and permission to act. |
| [aionema-gateway](crates/aionema-gateway) | **Hermes · 信**<br>Platform connections and delivery receipts. |
| [aionema-migration](crates/aionema-migration) | **Metempsychosis · 转生**<br>Migrate agents from existing MaiBot installations. |
| [aionema-research](crates/aionema-research) | **Noesis · 思**<br>Offline replay, checkpoint branches, and controlled studies of choice. |

## Build · 本地构建

Use Rust 1.85 or newer and a C compiler for the bundled SQLite library. Run these commands from the repository root.

在仓库根目录运行以下命令。构建需要 Rust 1.85 或更新版本，以及用于编译内置 SQLite 的 C 编译器。

```sh
cargo build --workspace --locked
cargo test --workspace --locked
```

<p align="center">
  <a href="assets/brand/aionema.svg">Logo · SVG</a> &nbsp;·&nbsp;
  <a href="assets/brand/aionema.png">Logo · PNG (1920 × 696)</a>
</p>
