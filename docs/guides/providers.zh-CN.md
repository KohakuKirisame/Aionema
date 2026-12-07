# 选择模型服务

[English](providers.en.md) · [文档首页](../README.md)

用自己选择的模型重放 Aster 的星图群聊。回放只把合成群聊中的提问和同一作用域的证据交给所选服务，回复由模拟发送器接收。原有的两种策略固定回放无需凭据。

## 配置服务

在仓库根目录复制示例。将模型名换成账户已开通或本机已加载的模型 ID。示例用来说明接法，做实验时请记录实际模型。

```sh
cp docs/guides/providers.example.json providers.local.json
```

| 配置类型 | 服务根地址与请求 | 认证 |
| --- | --- | --- |
| `openai` | 在 `https://api.openai.com/v1` 下请求 `/responses`，发送 `store: false` | Bearer 密钥 |
| `deepseek` | 在 `https://api.deepseek.com` 下请求 `/chat/completions` | Bearer 密钥 |
| `qwen` | 填写百炼控制台中与工作空间、密钥地域一致的根地址，保留末尾的 `/compatible-mode/v1`。客户端追加 `/chat/completions`。 | Bearer 密钥 |
| `gemini` | 在 `https://generativelanguage.googleapis.com/v1beta` 下请求 `/models/{id}:generateContent` | `x-goog-api-key` 请求头 |
| `openai_compatible` | 在自定义 `base_url` 下请求 `/chat/completions`，也可接自托管服务 | 可选 Bearer 密钥 |

`api_key_env` 里填写本机**环境变量名**，变量值通过自己的终端或密钥管理器设置。每份配置只在选用时读取对应凭据。示例中的 `local` 对接无需密钥的本地服务。托管服务使用 HTTPS。填写根地址时保留版本号和租户路径，客户端会添加末尾的具体操作。兼容 Responses 的网关也可以选择 `openai`，并指定自己的 `base_url` 和密钥变量。

每份配置都可设置 `max_output_tokens`（默认每次 1024）、`timeout_seconds`（默认 60 秒）及可选的 `temperature`。使用固定采样设置的模型时省略温度。Chat Completions 默认通过 `max_tokens` 传递输出上限，若所选模型要求新字段，在配置中加入 `"chat_token_field": "max_completion_tokens"`。

若所选模型支持推理强度，可在配置中加入 `"reasoning": {"effort":"low"}`。Responses 请求直接携带该对象，Chat Completions 用 `reasoning_effort` 传递同一档位。决策元数据记录请求的档位，各模型可用档位以服务端为准。

按时限调度时，生成前会预留完整输入及最大输出的 token。Responses 与 Gemini 适配器使用相应服务的输入计数接口。Chat Completions 宿主可通过 `RequestTokenizer` 接入与实际模型及消息模板匹配的分词器。服务不能提供计数时，严格预算调度会报告这项缺口。手动回放与邀请实验使用各自明确的调用次数上限。

## 运行合成群聊

```sh
cargo run --locked -p aionema-research --bin aionema-replay -- --api providers.local.json openai
```

最后一个参数是配置名，可换成 `deepseek`、`qwen`、`gemini` 或 `local`。API 模式只跑一次按承诺提名的策略，最多发出四个请求，托管调用按所选服务计费。遇到第一个错误即结束本次运行。要复现固定基线，去掉 `aionema-replay` 后面的参数。

每次获采纳的决定都可查看 `detail.model_call`，其中记录配置名、运营商、请求和返回的模型名、提示模板、采样设置及服务报告的 token 用量。缺失的计数显示为 `null`。`Totals` 中的输入字节描述原生上下文。服务拒绝、输出截断和 HTTP 错误会以模型服务错误结束回放。主体自主选择的 `decline` 则是一次有效决定。

公开的 CLI 契约测试在本机 HTTP 服务上覆盖五种配置，核对路径、认证、作用域、用量、服务拒绝及超时。各账户的模型可用性和选择行为由实际服务决定。[可运行的契约测试](../../crates/aionema-research/tests/provider_cli.rs)

工作空间端点和模型列表请以各家控制台及文档为准。[OpenAI Responses](https://platform.openai.com/docs/api-reference/responses/create) · [DeepSeek API](https://api-docs.deepseek.com/) · [阿里云百炼](https://www.alibabacloud.com/help/en/model-studio/compatibility-of-openai-with-dashscope) · [Gemini generateContent](https://ai.google.dev/api/generate-content)
