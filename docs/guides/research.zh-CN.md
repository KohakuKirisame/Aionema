# 复现星图基线实验

[English](research.en.md) · [文档首页](../README.md)

这个实验问的是，一句没有点名的邀请，能否在话题结束前抵达主体。两种注意策略接收同一组合成事件，共用受控时钟、事件顺序和每次模型调用的固定回答。主体只接收已投递且获得作用域授权的事件。

## 重跑与核对

在仓库根目录运行以下命令。构建需要 Rust 1.85 或更新版本，以及一个 C 编译器。首次取回已锁定的依赖，之后可离线执行。

```sh
cargo fetch --locked
cargo run --offline --locked -p aionema-research --bin aionema-replay
cargo test --offline --workspace --locked
```

星图合成样本 v1 的 SHA-256 为 `08d41c7b8d7fd50fb1ee5601afc836e145da2478940930708281154b0ef7195a`，涵盖出生资料、事件、环境动作和固定模型输出。每次出生分配新的 LifeId，同条件复跑时比较轨迹、证据 ID 和计数。[合成样本源码](../../crates/aionema-research/src/star_chart.rs)

| 策略 | 提名 | 门控过滤 | 模型调用 | 输入字节 | 拒绝 | 主动沉默 | 过期 | 模拟送达 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| MentionsOnly | 3 | 1 | 3 | 955 | 1 | 1 | 1 | 0 |
| Relevant | 4 | 0 | 4 | 1,552 | 1 | 1 | 1 | 1 |

输入字节按传给固定提供者的完整上下文序列化后计算。两次回放的环境侧都另有一条漏投记录。这里的过期来自群友抢先作答，原先排队的回复因此失效。

## 核验一次选择

1. 在 `Relevant` 的输出里找到 `chart-question` 对应的 `nominated` 和 `decision`。证据列表包含提问本身和 `correction`，后者是群内承诺的第二版。
2. 沿着 `receipt` 找到模拟回执 `mock/chart-question`。私聊约定用了相同的查找键，属于另一段会话。群聊决策的证据只包含群消息。
3. 沿着 `timing` 找到 `answered`。Aster 已经准备好回复，随后 `already-answered` 抵达，取消了这次发送。环境侧的 `lost` 代表一次漏投，在主体侧没有轨迹。
4. 比较两行 `Totals`。按承诺提名，多出的一次调用和一次送达都属于未点名的提问。本次固定输出对照测量注意与发送路径。研究记忆改变后模型会怎样选择，需要对变化后的上下文重新推理。

## 核验重启后的身份与记忆

```sh
cargo run --offline --locked -p aionema-research --bin aionema-ledger -- birth study.db
cargo run --offline --locked -p aionema-research --bin aionema-ledger -- inspect study.db
```

出生时使用新的文件名。两个进程应报告相同的 LifeId，版本均为 5。查询有效时间 2，在记录时间 3 可见红图承诺，在记录时间 5 可见蓝图更正。该版本也存有原生检查点。存储契约测试覆盖了早期检查点重开、两个实例竞争、慢模型返回过时结果、租约过期，以及发送中断后的对账。[存储契约测试](../../crates/aionema-research/src/ledger_tests.rs)

## 改变一段经历，再听一次回答

Aster 喜欢私下唱歌，曾在公开表演时被观众取笑。一条带证据的评价形成了对公开演唱的负面态度。样本还记录了它对自主选择表演时机的重视。评分范围为 −100 至 100，单条经历的贡献上限为正负 20 点。采纳评价前，宿主会检查证据与当前版本。

先查看同一检查点上的五个分支。此命令无需模型调用。

```sh
cargo run --locked -p aionema-research --bin aionema-study -- --dry-run
```

完整组保留所选状态，三个干预组分别遮蔽经历、派生态度或两者，等长对照组遮蔽一条无关记忆。JSON 计划列出两个邀请措辞的证据版本、遮蔽项、输入大小与指纹。私聊历史和本地溯源信息只在研究者侧可见。

用已配置的服务运行下列命令，五组各接受两种措辞，每个措辞独立采样两次，总计 20 次推理。发送器使用模拟回执。JSON 报告包含合成检查点、每次选择、模型身份、token 用量、回执、各组相对完整组的接受率差值及 Newcombe 95% 区间。用 `length_control` 核对服务实际返回的输入 token 数，每组结果对应这个模型在该样本上的四次观察。

```sh
cargo run --locked -p aionema-research --bin aionema-study -- --api providers.local.json openai > singing-report.json
```

## 在同一笔预算下比较群聊时机

```sh
cargo run --locked -p aionema-research --bin aionema-attention
```

对照使用两个群的同一条带标签合成事件流，分别测试仅点名、逐批 Planner、按有效承诺提名。同话题的追问合成一次机会。在两档每日在线预算下，三种策略各自共用相同的时限、持久存储、热索引、群级调用和未点名回复限额。本地参考 Planner 直接以序列化 UTF-8 字节为词元，整项对照无需托管模型。

先用 `timely_decisions` 和 `labeled_opportunities` 查看及时进入决策的比例，再看主动沉默、实际送达、每千条误插话和 P95 决策延迟。预算报告列出各会话保留的事件字节、热话题索引字节、在线用量与独立后台账本。检查点副本另有存储上限。存储报告还测量 SQLite 数据页、WAL 和研究记录的大小，实际文件字节随运行环境变化。

生命时钟分别记录墙钟、逻辑版本与有效实例租约见证的活动时间。休息、睡眠及暂停都会撤销发送租约。重启后离线间隔不计入活动时长。归档主体须先恢复到暂停状态，终结运行须核对 LifeId。

[接入自己的模型服务重新推理](providers.zh-CN.md)
