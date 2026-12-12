# Ethos5M 可选人格推理

Ethos5M 是恒宇的可选持续人格后端。相同的冻结权重可以读取不同主体各自积累的动态状态，对眼前的行动候选给出不同评分。当前预览在 CPU 上执行原生 Rust FP32 前向计算，提供预编码研究回放和管理台研究分支探针。日常聊天默认使用结构化人格。模型训练由独立训练环境负责，正式训练权重另行提供。

## 检查本地模型

解压恒宇发行包。Windows 使用 `aionema-ethos.exe`。从源码构建命令为 `cargo build --release --locked -p aionema-research --features ethos5m --bin aionema-ethos`。

```sh
./aionema-ethos describe
./aionema-ethos inspect /path/to/ethos-bundle
./aionema-ethos example > observation.json
./aionema-ethos replay /path/to/ethos-bundle observation.json --save state-1.json
```

`describe` 可在没有权重时查看形状和参数量。`inspect` 从本地 `manifest.json` 核对架构、三项 schema、状态形状及资产 SHA-256，读取 `model.safetensors` 的 46 个具名 FP32 张量。使用对应发布者提供的真实指纹。运行时对损坏、错版和非有限参数报错。发行包中提供程序，权重由部署者单独安装。

## 使用训练环境导出的权重

把发布者提供的压缩包解压到独立目录，以下路径应直接包含 `manifest.json` 和 `model.safetensors`。保留包内的 `model_config.json`、实际记忆投影与参考向量。恒宇读取清单锁定的推理参数，包括半衰期、更新门上限、快权重学习率、范数上界、归一化参数和候选评分尺度。用 `inspect` 的 `operators` 字段核对生效的推理参数。例如，首份实包的 `plasticity.eta` 为 0.15，命令行输出的 0.15000000596046448 是该值的 FP32 表示。较早的纯张量包沿用最初的参考参数。新权重或运算参数的检查点需使用匹配的模型绑定。

```sh
./aionema-ethos inspect ./ethos-5m-open-v0.1.0
./aionema-ethos verify-vectors ./ethos-5m-open-v0.1.0
AIONEMA_ETHOS_BUNDLE=./ethos-5m-open-v0.1.0 ./aionema serve
```

`verify-vectors` 用导出包中已登记的 `examples/synthetic_golden_vectors.safetensors` 运行纯数值检查，逐项比对五个状态、读出及六个预测头。每项允许误差为 `1e-5 + 1e-4 × |参考值|`。该入口使用导出器给出的原始数值，授权研究回放仍单独检查事件、候选掩码及身份写入依据。

当导出器把编码器版本写为 `pinned-on-download` 时，预编码核心和投影可独立使用。直接处理原始文本还需要固定的编码器版本、权重、分词器及匹配的检索配置。

## 回放与恢复

示例是一次合成观察，包含当前作用域及两个候选。事件输入为 512 维，依次为 384 维语义向量、32 项元数据、32 项可用掩码及 64 维获准记忆读出。候选为 416 维，包含语义向量和行动元数据，每步支持最多 32 项。`candidates[].valid` 由调用方按权限设置，模型输出评分及预测。研究入口不会执行发送、工具调用或主线人格写入。

输出包含最后的状态、读出、候选分数、辅助头和各步首选。首选索引对应输入候选顺序。每个作用域的 `f/a/p/i/P` 五项张量合计 68 KiB，检查点还保存版本、绑定与事件链。恢复时使用同一 LifeId、会话、分支和模型资产。以递增序号提交下一次真实事件。相同末帧重投不会重复更新，idle 只作时间衰减，padding 保留生命时间与状态。

```sh
./aionema-ethos replay /path/to/ethos-bundle next-observation.json --resume state-1.json --save state-2.json
```

`--save` 将结果原子写入新文件。动态检查点可能包含个体经历形成的状态，应在有权的本地目录保管。该检查点供神经回放使用，整套生命账本及其发送授权有独立的治理流程。

## 语义与记忆输入

预编码调用方需使用发布者固定的编码器、分词规则、特征 schema 和检索版本。历史身份、未来结果和训练标签留在输入之外。有 `memory_projection.safetensors` 时，可将至多四条已授权历史语义向量按实际的 384×64 投影转换，空集得到 64 个零。输入文件格式为 `{"vectors":[]}` 或含 384 维向量的数组。

```sh
./aionema-ethos project /path/to/ethos-bundle memories.json
./aionema-ethos verify-text-assets /path/to/ethos-bundle
```

第二条命令检查 manifest 中的 `encoder` 和 `text_assets` 声明及本地资产。原始文本的分词、E5 mean pooling、只读检索和特征装配由与这些资产匹配的宿主提供。预览探针直接使用预编码输入。

## 管理台研究分支

启动服务前将 `AIONEMA_ETHOS_BUNDLE` 指向部署者核验的本地模型目录。官方包已含可选推理能力。从源码构建网关时启用 `aionema-gateway/ethos5m`。管理员打开指定会话的研究分支后，可在 Ethos5M 探针中提交合成预编码样本，查看候选排名和状态指纹。网关限制样本大小、步数和并发，并在返回前复核分支授权。未配置权重时仍可正常聊天。权重升级后使用新分支重新比较。

在对话框里先下载合成预编码样本，再选择文件并点击运行。探针接收 `events` 和可选的 `candidates`，一次回放 1–8 帧，请求大小上限 256 KiB。网关从当前研究会话取得 LifeId、会话和分支绑定。网页探针始终锁住身份写入门。

使用 Docker Compose 时，可将下面内容保存为 `compose.ethos.yaml`，填入本机模型路径，以 `docker compose -f compose.yaml -f compose.ethos.yaml up --build -d` 启动。

```yaml
services:
  aionema:
    environment:
      AIONEMA_ETHOS_BUNDLE: /models/ethos
    volumes:
      - /path/to/ethos-bundle:/models/ethos:ro
```

![使用合成权重的 Ethos5M 研究分支候选排名](../../assets/screens/ethos-probe.png)

## 阶段证据

确定性合成权重的数值测试覆盖 PyTorch CPU 单步与千帧序列、idle、padding、P 范数投影、候选掩码、读写检查点和记忆投影。首份训练导出包已通过五组配套参考向量的逐值核对。实际文本资产和聊天行为的评估仍需对应的编码与检索环境。
