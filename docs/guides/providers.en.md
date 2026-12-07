# Choose a model provider

[简体中文](providers.zh-CN.md) · [Docs](../README.md)

Run Aster’s star-chart conversation with your chosen model. The replay sends the synthetic group question and its scoped evidence to one named service. Replies go to the simulated sender. The original two-policy replay with fixed choices remains available without credentials.

## Configure a profile

Copy the example from the repository root. Set the model ID to one enabled for your account or loaded by your local server. The examples illustrate service configuration. Record the exact model used for an experiment.

```sh
cp docs/guides/providers.example.json providers.local.json
```

| Profile type | API base and request | Authentication |
| --- | --- | --- |
| `openai` | `https://api.openai.com/v1` + `/responses`, with `store: false` | Bearer key |
| `deepseek` | `https://api.deepseek.com` + `/chat/completions` | Bearer key |
| `qwen` | Use the Model Studio base for your workspace and key region, ending in `/compatible-mode/v1`. The client appends `/chat/completions`. | Bearer key |
| `gemini` | `https://generativelanguage.googleapis.com/v1beta` + `/models/{id}:generateContent` | `x-goog-api-key` header |
| `openai_compatible` | Your `base_url` + `/chat/completions`, including self-hosted services | Optional Bearer key |

Put the **name** of a local environment variable in `api_key_env` and set its value using your shell or secret manager. Each profile reads its own credential only when selected. The `local` example uses a keyless server. For hosted services, use HTTPS. Enter the API base, including its version or tenant prefix, and leave the operation suffix to the client. A Responses-compatible gateway can use `openai` with its own `base_url` and key variable.

Each profile accepts `max_output_tokens` (default 1024 per call), `timeout_seconds` (default 60) and optional `temperature`. Omit temperature for models that fix their own sampling settings. Chat Completions sends the output cap as `max_tokens` by default. Set `"chat_token_field": "max_completion_tokens"` when the selected service or model requires it.

To control reasoning on a supported model, add `"reasoning": {"effort":"low"}` to the profile. A Responses request carries that object directly. Chat Completions sends the same level as `reasoning_effort`. The decision metadata records the requested level. The service defines which levels each model supports.

Deadline-based scheduling reserves input and maximum output before admitting a generation. The Responses and Gemini adapters use their provider's input-count endpoints for the complete request. A Chat Completions host can supply a verified `RequestTokenizer` for its model and message template. When the selected service cannot count the request, strictly budgeted scheduling reports the missing capability. Manual replay and the invitation study use their own explicit call limits.

## Run the synthetic conversation

```sh
cargo run --locked -p aionema-research --bin aionema-replay -- --api providers.local.json openai
```

The final argument selects the profile name, such as `deepseek`, `qwen`, `gemini` or `local`. API mode runs the relevant-promise policy once with up to four requests. The selected provider’s rates apply to hosted calls. A first error ends the run. To reproduce the fixed baseline, omit everything after `aionema-replay`.

For each accepted decision, inspect `detail.model_call`. It records the profile, provider, requested and returned model ID, prompt template, sampling settings and service-reported token counts. A missing counter is `null`. Input bytes in `Totals` describe the native context. A provider refusal, truncated answer or HTTP error ends the run as a provider error. A native `decline` is a valid subject decision.

The public CLI contract tests use loopback HTTP for all five profile types. They check request paths, credentials, scoped inputs, usage, refusal and timeout handling. Account availability and model behavior depend on the selected live service. [Executable contracts](../../crates/aionema-research/tests/provider_cli.rs)

For account-specific endpoint and model details, consult the provider’s documentation. [OpenAI Responses](https://platform.openai.com/docs/api-reference/responses/create) · [DeepSeek API](https://api-docs.deepseek.com/) · [Alibaba Cloud Model Studio](https://www.alibabacloud.com/help/en/model-studio/compatibility-of-openai-with-dashscope) · [Gemini generateContent](https://ai.google.dev/api/generate-content)
