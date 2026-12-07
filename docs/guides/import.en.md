# Bring an archive into a conversation

Deployers and authorized administrators can bring an old expression, a profile claim or a memory into a specific room. Aionema marks these records as inherited and retains the source ID and file fingerprint.

## Review a file

1. In the learning library (学习目录), choose **从文件导入**. The browser accepts files up to 2 MiB and 2,000 items. Larger inputs use the local executable.
2. Name the source deployment. Reuse that name on subsequent imports. For each source conversation, confirm its audience and choose an authorized destination. An expressions export may omit the source conversation. Each private conversation has its own mapping.
3. Adjust the selection and choose **预览导入结果**. Aionema replays the operation on a temporary SQLite copy. The review shows destinations, additions, archival records, duplicates, conflicts, withdrawals and unmapped items. Changing the selection or destination requires a fresh review.
4. Confirm the write and open the destination library. Entries have a source ID and file SHA-256. A repeated import preserves the original object. The local chat model attributes imported information. From a delivered reply, **查看回答依据** opens the same-room evidence still available from that decision. A message source links back to the conversation.

![Aionema archive review](../../assets/screens/import-review.png)

## Supported inputs

Contracts were checked against the pinned MaiBot exporter and WebUI formats. [MaiBot 1.4.9](https://github.com/Mai-with-u/MaiBot/releases/tag/v1.4.9)

| File | Material |
| --- | --- |
| Personality JSON v1 or fenced JSON text | Name, description, behavior, reply style, audience instructions, alternatives and probability. |
| `bot_config.toml` with personality fields | Current fields and saved profiles appear separately. Other configuration sections stay in the source file. |
| Expression v1 and jargon v1/v2 JSON | Situations, styles, words, meanings and source state. Unjudged terms remain archival. A known direct source can only map to a direct conversation. |
| Knowledge and full `.amembundle` v1/v2 | Passages, entities and triples. A full bundle adds episodes, claims, profile statements and evidence links. Version 2 can include historical images and descriptions. Component and semantic digests are verified. Vector files are inventoried. Retrieval uses Aionema's local index. |
| WebUI backup ZIP v1 | Part counts and sizes, its `config/bot_config.toml` and semantic bundles under `data/`. Raw databases, other settings, plugins and logs contribute to the inventory. Message-level history requires the original records. |

## Local review

Run these commands from the extracted package. On Windows, use `aionema-import.exe`.

```sh
./aionema-import inspect old.amembundle
./aionema-import scopes /path/to/data/life.db
./aionema-import plan /path/to/data/life.db old.amembundle mapping.json
./aionema-import apply /path/to/data/life.db old.amembundle mapping.json RECEIPT
```

Copy the actual LifeId, source key and authorized destination from the first two outputs into the mapping. Pass the resulting `impact.receipt` to `apply`. A synthetic group mapping looks like this.

```json
{
  "life": "00000000-0000-4000-8000-000000000001",
  "namespace": "observatory-old",
  "routes": {
    "chat/stream-observatory": {
      "source_audience": "group",
      "to": {"platform":"console","account":"local","audience":"group","conversation":"Observatory","topic":null}
    }
  }
}
```

`only` selects source keys and their dependencies. `exclude` omits particular objects. Missing dependencies appear in the review. An optional per-route `actors` map connects verified source person IDs to native speakers. Display names do not establish identity.

To give a new life a persona, prepare a native birth profile with `name`, `source` and `grants`. Run `aionema-import init life.db birth.json` inside a new data directory. Map the `persona-library` source, set `birth_persona` to the item key printed by `inspect`, then review and apply before starting the host. The new life receives group or direct guidance according to the current audience. An active life can retain a persona as an archive record. Online account handover is a separate operation.
