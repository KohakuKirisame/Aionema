# 和 Aster 聊天

[English](chat.en.md) · [文档首页](../README.md)

## 打开管理员工作台

在仓库根目录运行以下命令。需要 Rust 1.85 或更新版本，以及一个 C 编译器。

```sh
cargo run --locked -p aionema-gateway --bin aionema -- serve
```

打开[本机管理台](http://127.0.0.1:8787)。首次启动时，终端会显示一次部署者访问令牌，粘贴后即可登录。在「会话」里给 Aster 发消息或图片。本地规则模式可以学习明确解释的黑话、重复表达、人物自述、承诺和表情使用情境。要自由对话，在「模型服务」里添加、保存配置，再点击「使用此服务」。每个会话单独选用服务，新会话默认使用本地模式。替换模型配置后，需在相应会话重新选用。模型密钥留在本地服务配置，与主体档案分开。 后续更换服务时，可以先在检查点比较并逐项核对，再切换或回退。[会话模型切换与回退](providers.zh-CN.md#switch-model)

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

## 在另一段对话里用到听过的说法

启动 0.1.0-alpha.5 预览版，在私聊里说「潮灯是指值夜结束的信号」，再去另一个已登记的群里问「潮灯是什么意思？」。内置策略可以带着“听说过、尚未核实”的说明转述。给目标群配置模型时，模型只收到选定的主题、内容、依据类型与表达方式，仍然可以选择沉默。

管理员进入「学习目录 → 知识与关系」。原会话列出实际收到的说法、自述、矛盾主张、图片及更正。「跨会话判断」显示条目版本、目标、用途和决定。主体结合当下话题、定向信任与已有态度判断。原图、私聊原文及来源身份由原会话保存。

「本会话知识的跨会话使用方式」控制从当前来源带出去的知识。默认由主体判断。选择严格模式后，原发言人需对条目、目标会话和用途明确同意。管理员可从「共享授权」或「跨会话判断」撤销指定目标与用途。

| 聊天指令 | 使用方式 |
| --- | --- |
| `/knowledge room` | 在目标会话取得该会话的完整代码。 |
| `/knowledge item` | 在原会话获取自己最近一条内容的编号。 |
| `/knowledge allow ITEM ROOM explain` | 在原会话允许该版本在指定目标解释词义，有效期 24 小时。用于回答问题时将用途写为 `answer`。 |
| `/knowledge hold ITEM` | 在原会话将自己的指定条目标为保密。 |

QQ 或 Telegram 用户可以引用自己的原消息，用 `reply` 替代条目编号。明确要求保密也可以触发原会话保留；聊天指令能准确指定消息。平台撤回会阻止之后使用。引用自己的原消息并以「更正：」开头，可以留下关联的新版本。旧版本的授权随之失效。

内置策略可提取中英文的简短主题与说明。获准读取来源会话的模型也可以从一句原话里提出有依据的主题和值。尚未形成适合跨会话使用的内容同样保存在原会话的知识目录。

## 查找会话和回答依据

在顶部点「查找」或按 Ctrl／⌘ K，可以按名称、平台或账号找已授权会话，也可以查当前会话的学习资料。方向键选择结果，Enter 打开，Esc 返回。打开回复下的「查看回答依据」可查到这次决策仍可展示的本会话资料。「定位原消息」会将焦点带回聊天记录。手机端从对话下方即可打开本会话资料。

在「学习目录」按表达、黑话、表情包、人物画像或记忆筛选。管理员可从文件导入有出处的旧资料，再从条目查看来源标识和校验值。[旧档导入指南](import.zh-CN.md)
