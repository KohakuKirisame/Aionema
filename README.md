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

Aionema is an independent Rust project with its own model of identity, events, and memory. Its workspace builds independently of MaiBot. Planned MaiBot support consists of an optional compatibility layer for selected messaging and plugin interfaces, plus a separate importer that reads exported profile and memory files.

恒宇是独立的 Rust 数字生命研究平台，自行定义主体身份、事件、记忆和运行时。MaiBot 的接入范围限于可选的消息与插件接口兼容，以及从文件导入已有的人设和记忆。

## A promise under the stars · 星空下的约定

A month ago, a digital companion offered to bring a star chart. Tonight someone in the group asks, “Who has the chart?” No one mentions the companion by name. Will it notice the question in time? If it remembers the promise, will it speak?

The first study will replay the exchange from the same checkpoint with the promise available or withheld. Each run will record whether the question reached the companion, which evidence entered the model’s input, and whether it answered, waited, or stayed silent.

一个月前，它答应带上星图。今晚群里有人问起星图的下落，没有点它的名。它会在话题结束前留意到这句话吗？恒宇的第一个实验将从同一检查点重放这段对话，分别保留或屏蔽那条承诺，记录它是否注意到问题、哪些证据进入了模型，以及它最终选择开口、等待还是沉默。

## Workspace · 工作区

The workspace contains six buildable Rust library crates. The table describes their intended roles. The first native milestone is to create a subject in an empty store and replay a synthetic group conversation offline.

当前版本是可编译的工作区骨架。首个原生里程碑是从空库创建主体，并用恒宇自己的事件格式离线回放一段合成群聊。

| Crate | Intended role · 设计职责 |
| --- | --- |
| [aionema-life](crates/aionema-life) | **Psyche · Ethos · Kosmos　心 · 格 · 宇**<br>Identity, feelings, values, relationships, and the subject’s model of its world. |
| [aionema-memory](crates/aionema-memory) | **Mnemosyne · 忆**<br>Long-term memory, forgetting, and the evidence behind each revision. |
| [aionema-runtime](crates/aionema-runtime) | **Chronos · 时**<br>Clocks, rest and resumption, cognitive scheduling, and permission to act. |
| [aionema-gateway](crates/aionema-gateway) | **Hermes · 信**<br>Platform connections and delivery receipts, with optional adapters for MaiBot interfaces. |
| [aionema-migration](crates/aionema-migration) | **Metempsychosis · 转生**<br>Optional file import, with source records and identity mapping for MaiBot profiles and memories. |
| [aionema-research](crates/aionema-research) | **Noesis · 思**<br>Offline replay, checkpoint branches, and controlled studies of choice. |

## Build · 本地构建

From the repository root, use Rust 1.85 or newer.

```sh
cargo build --workspace --locked
cargo test --workspace --locked
```

<p align="center">
  <a href="assets/brand/aionema.svg">Logo · SVG</a> &nbsp;·&nbsp;
  <a href="assets/brand/aionema.png">Logo · PNG (1920 × 696)</a>
</p>
