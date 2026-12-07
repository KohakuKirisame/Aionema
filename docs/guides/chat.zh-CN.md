# 在星图回放里认识 Aster

[English](chat.en.md) · [文档首页](../README.md)

Aster 是这段本地演示的主角。你可以旁观一段合成群聊，看看它为什么开口、为什么沉默，再把它的记忆留到下次见面。演示自带固定模型选择和模拟发送器，无需聊天平台账号或 API 密钥。

## 看一遍群聊

准备好 Git、带 Cargo 的 Rust 1.85 或更新版本，以及用于编译内置 SQLite 的 C 编译器。首次构建会下载锁定的依赖。

```sh
git clone https://github.com/KohakuKirisame/Aionema.git
cd Aionema
cargo run --locked -p aionema-research --bin aionema-replay
```

程序会用两种策略播放同一段群聊。在输出里找 `chart-question`。只看点名的 `MentionsOnly` 把它标为 `gated`。切换到 `Relevant`，一条旧承诺让这个问题进入决策。证据里的 `correction` 就是 Aster 更正星图颜色的群消息。最后可以看到模拟回执 `mock/chart-question`。

再看看几次安静的时刻。`sing` 的邀请被 Aster 主动谢绝，`quiet` 对应一次主动沉默，`timing` 原本已经准备好回复，另一位群友先给了答案。`lost` 只出现在环境日志里，那次邀请从未抵达 Aster。

## 下次见面，认出同一个它

在仓库根目录依次运行以下命令。第一条创建数据库，第二条从新的进程重新打开它。

```sh
cargo run --locked -p aionema-research --bin aionema-ledger -- birth aster.db
cargo run --locked -p aionema-research --bin aionema-ledger -- inspect aster.db
```

对比 `Born` 和 `Reopened` 后面的 UUID，两次应该相同。群里最早的承诺标为 `v1`，后面是证据 `[promise]`。更正后的承诺标为 `v2`，证据是 `[correction]`。两次查询问的都是故事里的同一个时刻，第二次查询纳入了后来收到的消息。

保留 `aster.db`，以后可以再次查看。每次 `birth` 都需要空库，换一个文件名就能创建另一个主体。想快速体验一次，直接运行 `cargo run --locked -p aionema-research --bin aionema-ledger` 即可，它会使用临时目录。

[了解研究回放如何记录选择](research.zh-CN.md)

[接入自己的模型服务重新推理](providers.zh-CN.md)
