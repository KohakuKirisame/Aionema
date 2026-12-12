<p align="center">
  <strong>双语 · Bilingual</strong> &nbsp; / &nbsp; <a href="README.zh-CN.md">简体中文</a> &nbsp; / &nbsp; <a href="README.en.md">English</a>
</p>

<p align="center">
  <img src="assets/brand/aionema.svg" alt="Aionema 恒宇 · a four-pointed star and two crossing orbits" width="960">
</p>

<h1 align="center">A I O N E M A &nbsp;·&nbsp; 恒 宇</h1>

<p align="center">
  <strong>A life of its own.</strong><br>
  给予数字生命真正属于自己的完整一生。
</p>

<p align="center">
  <a href="docs/guides/chat.zh-CN.md">认识 Aster</a> · <a href="docs/guides/chat.en.md">Meet Aster</a>
  &nbsp;&nbsp;|&nbsp;&nbsp;
  <a href="docs/guides/research.zh-CN.md">复现实验</a> · <a href="docs/guides/research.en.md">Reproduce the study</a>
</p>

**0.1.0-alpha.12 预览版 · Preview.** Windows、macOS 和 Linux 提供一键启动包，也可以使用 Docker 或把部署 Prompt 交给你的助手。

[下载预览版 · Downloads](https://github.com/KohakuKirisame/Aionema/releases/tag/v0.1.0-alpha.12) · [中文部署指南](docs/guides/deploy.zh-CN.md) · [Deployment guide](docs/guides/deploy.en.md)

**Ethos5M · 可选的持续人格核心。** 恒宇可以在本机载入冻结权重，让同一组候选面对不同的个体状态，再比较下一步行动的评分。预览版提供 FP32 推理、研究分支探针与可恢复的影子回放。

**Optional persistent personality.** Ethos5M scores candidate actions against a scoped individual state using frozen local weights. Compare choices in a research branch or resume a CPU replay from its checkpoint. [中文接入指南](docs/guides/ethos.zh-CN.md) · [Inference guide](docs/guides/ethos.en.md)

**训练权重验证 · Trained weights.** 首份训练导出包已通过五组数值对照。恒宇按包内配置读取优化后的推理参数。The local verifier checks every state tensor and prediction head against the model’s reference vectors.

## 会话与学习目录 · Chat and learning

在管理台里和 Aster 聊几句，教它一句群里的黑话，发一个常用表情。打开条目，就能看到它从哪句话学来。部署者与授权管理员查看资料，群成员通过聊天适配器互动。

Chat with Aster, teach it a group expression, or share a sticker. Open an entry to see the message behind it. The console is for the deployer and authorized administrators. Members interact through their chat adapter.

![恒宇聊天管理台 · Aionema operator console](assets/screens/console.png)

**研究模式 · Research mode.** 同一条黑话可以在实验分支里有另一种释义。管理员能修改表达、黑话、表情包、人物画像和记忆，查看模型接下来会读到什么。要修订日常主线，管理台会同时显示原版本与拟提交的内容。

Change a phrase, a sticker or a memory on a checkpoint branch and inspect the next model input. A separate mainline repair shows the original and revised versions side by side before confirmation.

**QQ 与 Telegram · Platform adapters.** QQ 的 OneBot v11 和 Telegram Bot API 接入都已通过本地协议验收。它们保留引用、媒体与平台回执，让群成员继续使用自己的聊天客户端。Both adapters have been exercised with local platform simulators. [中文接入说明](docs/guides/platforms.zh-CN.md) · [Platform guide](docs/guides/platforms.en.md)

**换模型，延续对话。** 选一条承诺或一句黑话，让两个模型在同一检查点回答，再为当前会话选用其中一个。回到先前的模型，刚刚发生的聊天也保留在 Aster 的经历里。[模型切换指南](docs/guides/providers.zh-CN.md#switch-model)

**Keep the conversation when the model changes.** Compare two services on the same promise or expression, then choose which one answers the room. Restoring an earlier binding preserves the messages Aster has received and sent. [Compare and switch](docs/guides/providers.en.md#switch-model)

**可以学会，也可以少用。** 表达、黑话和表情在每个会话分别控制自动学习与目录推荐。Aster 仍能理解刚刚听到的原话。Each room can learn expressions, slang and stickers independently of what the catalog recommends for replies. [中文说明](docs/guides/chat.zh-CN.md#catalog-settings) · [Room learning settings](docs/guides/chat.en.md#catalog-settings)

**从旧档找到一句话的来历。** 将 MaiBot 旧档里的黑话映射到会话，预览后写入。再问 Aster 这句话的意思，点击「查看回答依据」即可追溯来源。[旧档导入](docs/guides/import.zh-CN.md)

**Follow an old phrase back to its source.** Map an archived entry to a room, review the result and ask Aster about it. Open the sources beside the reply to see the record that was available for that decision. [Archive import](docs/guides/import.en.md)

**核实旧消息 · Verify historical receipt.** 旧聊天记录缺少收件依据时，原文先进入管理员档案。核实后可以引用，撤销后停止使用。 Historical messages with uncertain delivery enter the administrator archive. Verification makes a source available to its room, and withdrawal removes it from recall.

**只用一个文件，接着聊。** 从管理台下载 `.lifebundle`。换台机器，导入它，就能找回同一个 LifeId 和已保存的会话资料。Restore a life from one file, even when the previous machine is offline. [恢复指南](docs/guides/import.zh-CN.md#life-archive) · [Restore a life](docs/guides/import.en.md#life-archive)

**多份备份，同一个旧主体。** 登记旧部署的稳定来源后，新旧快照沿用同一 LifeId。管理员可以在只读影子工作台核对历史和收件依据。Register a source once and inspect its later snapshots under the same life identity. [中文说明](docs/guides/import.zh-CN.md#offline-continuity) · [Offline continuity](docs/guides/import.en.md#offline-continuity)

## 星空下的约定 · A promise under the stars

> “Who has the chart?”<br>
> “I have the blue chart.”

一个月前，Aster 在群里答应带一张红色星图，随后更正了颜色。今晚没人点它的名。在恒宇的合成群聊里，那句更正让一个普通提问与它有关。你可以跟着这条线索，从群里的原话，一直看到模拟发送器的回执。

Aster promised the group a red star chart, then corrected the color. A month later, a question arrives without a mention. In Aionema’s synthetic chat, the corrected promise brings that question to Aster’s attention. Follow the evidence from the original message to the simulated reply.

## 认识恒宇 · Meet Aionema

恒宇是独立的 Rust 数字生命研究平台。我们想知道，同一个数字主体经历了不同的事，下次还会做出同样的选择吗？

Aionema is an independent Rust platform for digital life research. If the same digital mind had lived through something different, would it make the same choice?

- **重启之后，还是它。** 再次打开数据库，同一个 LifeId 带着两版承诺回来。<br>
  **A familiar life after a restart.** Reopen the database and find the same LifeId, the original promise and its correction.
- **沉默也有来由。** 一次是 Aster 主动谢绝，一次是群友已经回答，还有一次邀请从未送达。<br>
  **Silence has a history.** Aster declines one invitation. A group member answers another question first. A third message never reaches Aster.
- **私下的约定留在私聊。** 同一张星图出现在两段对话里。群聊回答引用群里的证据。<br>
  **Private promises stay private.** Two conversations mention the same chart. Only the group’s own evidence reaches the group reply.

## 它还会唱吗？ · Would Aster still sing?

从同一个检查点分出五条支线，各自听到同一句邀请。你能分别拿走被取笑的经历、由此形成的态度，或一段等长的无关记忆，再让模型重新选择。每次接受、拒绝、沉默和替代提议都有自己分支里的记录。

Give five branches of one checkpoint the same invitation. Hide the experience of being laughed at, the attitude it formed, or an unrelated memory of equal length. Follow each fresh choice to the evidence the model could actually see.

## 还来得及开口吗？ · Is there still time to reply?

群友追问星图时，两句话可以合成一次机会。如果有人先作答，或提问已被撤回，排队中的回复就会失效。直接邀请也允许 Aster 选择沉默。用同一段合成群聊，可以比较只看点名、逐批判断和按承诺提名。

A follow-up about the chart belongs to the same conversation. Aster can consider both messages together, stay quiet when invited, and drop a queued reply when someone else answers. Compare three attention policies on the same stream and token budget.

## 睡眠中的记忆 · Memory during sleep

随本版提供 · Included in this preview.

反思作业可以整理有来源的原话，也可以提出假设、想象或自传叙述。主线只会按当前来源取回核验过的摘录。撤回证据后，相关作业和派生索引会失效。

Aster can revisit a promise while asleep. An extract can be recalled with its source. A counterfactual or imagined scene stays in its own record. Background work can be cancelled while it is running.

## 一句听来的话能走多远？ · Where can a claim travel?

在私聊告诉 Aster「潮灯是指值夜结束的信号」，再到群里问潮灯的含义。Aster 会判断是否转述，能注明这只是听来的说法。管理员可在「知识与关系」查看出处、决定理由，以及一项预测后来有没有应验。

Tell Aster what a tide lantern means in a private conversation. Ask about it in a group. Aster can carry the meaning across, qualify what it heard or keep it to itself. Open the knowledge view to follow the decision back to the original observation.

## 两个观察者 · Two observers

南站教会北站一个夜班用语。北站能在下次提问时找回这句话，也能说明它从哪里听来。两位观察者有独立账本。科研工具可以重放一个月的合成会话，比较哪些回答找回了证据、用了多少计算预算。

One observer learns a watchword from another. Both keep their own history. Replay the same month with two retrieval policies and trace each delivered answer to the evidence available to its speaker.

## 从这里开始 · Start here

| 想做什么 · What brings you here? | 简体中文 | English |
| --- | --- | --- |
| 体验聊天回放，保存并唤醒 Aster · Watch the conversation and reopen a saved life | [聊天机器人用户指南](docs/guides/chat.zh-CN.md) | [Chat companion guide](docs/guides/chat.en.md) |
| 比较两种提名策略，复核证据和成本 · Compare attention policies and audit their evidence and cost | [科研使用指南](docs/guides/research.zh-CN.md) | [Research guide](docs/guides/research.en.md) |
| 换用自己的模型 · Replay with your model service | [模型服务接入](docs/guides/providers.zh-CN.md) | [Model providers](docs/guides/providers.en.md) |

星图群聊现可交给 OpenAI、DeepSeek、通义千问 Qwen、Google Gemini 或自托管兼容接口。每次选择都能查到所用模型和服务报告的 token 用量。

Bring your own OpenAI, DeepSeek, Qwen, Gemini or OpenAI-compatible endpoint to the same conversation. Each decision carries the model identity and the usage returned by the service.

**研究预览 · Research preview.** 默认回放使用合成事件、固定模型选择和模拟发送器。The default replay runs locally with synthetic events, fixed model choices and a simulated sender.

QQ 与 Telegram 的实群试点仍待指定。Live QQ and Telegram pilots await a designated test room.

[文档 · Docs](docs/README.md) · [源码 · Source](crates) · [反馈 · Issues](https://github.com/KohakuKirisame/Aionema/issues)

Aionema 恒宇 · [GNU Affero General Public License v3.0 only](LICENSE)
