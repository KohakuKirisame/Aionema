# 把旧档带进恒宇

部署者或授权管理员可以把旧资料放进指定会话，在群里问到一句黑话时追溯它的出处。恒宇将导入内容标为「旧档资料」。原始摘要、人物主张和历史图片均保留其来源类别。

## 在工作台预览

1. 打开「学习目录 → 从文件导入」并选择文件。网页单次接收 2 MiB 以内、至多 2,000 项的资料。较大的文件可用发行包中的本地命令。
2. 填写旧机器人名称，之后重导同一部署时沿用这个名称。逐个确认来源会话类型和恒宇目标会话。表达导出常缺少会话标识，此时由你辨认来源。不同私聊各自映射。未映射的条目可留待以后处理。
3. 展开「选择条目」调整此次范围。点击「预览导入结果」，恒宇会在目标账本的临时副本中执行一次完整回放。核对页列出目标、新增、仅存档、重复、冲突、撤下或待映射的记录。返回调整会使先前的确认失效。
4. 确认写入后，从结果打开目标会话的资料。查看条目可读到来源 ID 和文件 SHA-256。再次导入相同内容时保留同一个对象。本地规则引用旧档时会说明出处。该会话收到新消息后，回复下的「查看回答依据」展示这次决策仍可查阅的本会话资料，可定位到原消息。

![恒宇导入核对界面](../../assets/screens/import-review.png)

## 格式

以 MaiBot 1.4.9 的导出器和 WebUI 交换格式为参考。[固定版本](https://github.com/Mai-with-u/MaiBot/releases/tag/v1.4.9)

| 来源 | 可读取的内容 |
| --- | --- |
| 人设 JSON v1、含 JSON 代码块的文本 | 人设、行为、语言风格、群聊与私聊提示、备用风格和概率。 |
| 含人设的 `bot_config.toml` | 生效字段及保存的人设分开列出。其他配置区留在原文件中。 |
| 表达 JSON v1、黑话 JSON v1/v2 | 情境、风格、词条、释义及源状态。待判定的词条仅存档。明确的私聊来源只能映射到私聊。 |
| 知识级或完整级 `.amembundle` v1/v2 | 段落、实体、三元组，以及完整包中的情景、主张、人物画像和关联。v2 可含历史图片与描述。逐项校验文件和语义摘要。兼容向量列入清单，恒宇使用本地检索。 |
| WebUI 整机 ZIP v1 | 核对分项数量、大小，读取其中的 `config/bot_config.toml` 和 `data/` 内语义包。原始数据库、其余配置、插件及日志只计入清单。逐条原聊天需要相应的原始记录。 |

## 从命令行核对

在解压目录运行下列命令。Windows 使用 `aionema-import.exe`。输入文件和配置均留在本机。

```sh
./aionema-import inspect old.amembundle
./aionema-import scopes /path/to/data/life.db
./aionema-import plan /path/to/data/life.db old.amembundle mapping.json
./aionema-import apply /path/to/data/life.db old.amembundle mapping.json RECEIPT
```

用本机输出填入 `life`、来源键及目标作用域，再把 `plan` 返回的 `impact.receipt` 填入最后一条命令。下面是「天文台」合成群的映射示例。

```json
{
  "life": "00000000-0000-4000-8000-000000000001",
  "namespace": "observatory-old",
  "routes": {
    "chat/stream-observatory": {
      "source_audience": "group",
      "to": {"platform":"console","account":"local","audience":"group","conversation":"天文台","topic":null}
    }
  }
}
```

`only` 限定条目键及其所需来源，`exclude` 明确排除条目。来源不全的依赖会列入待处理清单。已核实的旧人物 ID 可以在该来源的 `actors` 中映射到恒宇说话者 ID。显示姓名仅供辨认。

要用人设创建一个新的主体，准备含 `name`、`source`、`grants` 的恒宇出生配置，在新数据目录内运行 `aionema-import init life.db birth.json`。命令返回新 LifeId。为 `persona-library` 设置目标，在映射中添加来自 `inspect` 的 `birth_persona` 条目键，执行同样的预览与确认。启动管理台后，群聊与私聊分别使用对应指导。向已有活跃主体导入人设只作为其档案。线上账号交接另行管理。
