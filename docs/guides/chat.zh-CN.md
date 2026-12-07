# 和 Aster 聊天

[English](chat.en.md) · [文档首页](../README.md)

## 打开管理员工作台

在仓库根目录运行以下命令。需要 Rust 1.85 或更新版本，以及一个 C 编译器。

```sh
cargo run --locked -p aionema-gateway --bin aionema -- serve
```

打开[本机管理台](http://127.0.0.1:8787)。首次启动时，终端会显示一次部署者访问令牌，粘贴后即可登录。在「会话」里给 Aster 发消息或图片。本地规则模式可以学习明确解释的黑话、重复表达、人物自述、承诺和表情使用情境。要自由对话，在「模型服务」里添加、保存配置，再点击「使用此服务」。每个会话单独选用服务，新会话默认使用本地模式。替换模型配置后，需在相应会话重新选用。模型密钥留在本地服务配置，与主体档案分开。

试着说「我们群里“追星”就是一起去山顶看星图」，再问「追星是什么意思？」。在「学习目录」选择「黑话」，打开条目可以找到原消息与版本。也可以附上一张图片、写下使用情境，再请 Aster 发这个表情。支持 2 MiB 以内、每边不超过 4096 像素的 PNG、JPEG、GIF 和 WebP。资料按会话隔离，同名成员的画像分别绑定当前平台账号下的发言者 ID。

首版只有部署者和授权管理员可以进入管理台。在部署机上使用同一份数据目录，为其他管理员签发或撤销访问令牌。

```sh
cargo run --locked -p aionema-gateway --bin aionema -- admin add reviewer
cargo run --locked -p aionema-gateway --bin aionema -- admin revoke reviewer
```

第一条命令显示新令牌。撤销后，该管理员已登录的浏览器会话也会失效。默认数据目录为 `aionema-data`，可用 `AIONEMA_DATA` 指定其他位置，用 `AIONEMA_LISTEN` 调整本机监听地址。首次启动也可以通过 `AIONEMA_ADMIN_TOKEN` 提供部署者自己的令牌（至少 24 个字符）。使用同一目录重启会回到原主体。群成员通过聊天平台互动，部署者可以接入独立的消息适配器。[群聊适配器契约](adapter.zh-CN.md)

管理员可从学习目录手动开启隔离编辑分支。[研究编辑与主线修订](research.zh-CN.md)

## 重放一段合成群聊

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

[原生 QQ 与 Telegram 接入](platforms.zh-CN.md)
