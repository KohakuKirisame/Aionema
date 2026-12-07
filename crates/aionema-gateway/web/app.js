"use strict";
const $ = (id) => document.getElementById(id);
const types = {
  expression: "表达",
  jargon: "黑话",
  sticker: "表情包",
  person: "人物画像",
  memory: "记忆",
};
const store = {
  room: null,
  rooms: [],
  profiles: { items: [], by_room: {} },
  items: [],
  messages: [],
  view: "chat",
  busy: false,
  request: 0,
  research: null,
};
function el(tag, text, cls) {
  const node = document.createElement(tag);
  if (text !== undefined) node.textContent = text;
  if (cls) node.className = cls;
  return node;
}
function button(text, fn, cls) {
  const b = el("button", text, cls);
  b.type = "button";
  b.addEventListener("click", fn);
  return b;
}
function replace(id, ...nodes) {
  $(id).replaceChildren(...nodes);
}
function status(text) {
  $("status").textContent = text;
  $("status").hidden = !text;
}
function loginView() {
  bindingFetch++;
  reviewDraft = null;
  store.room = null;
  store.rooms = [];
  store.profiles = { items: [], by_room: {}, versions: {} };
  store.request++;
  repair = null;
  pending = null;
  store.research = null;
  store.messages = [];
  store.items = [];
  for (const d of document.querySelectorAll("dialog[open]")) d.close();
  for (const id of ["model-form", "room-form", "research-form", "reflect-form"])
    $(id).reset();
  for (const id of [
    "detail-body",
    "repair-diff",
    "probe-output",
    "reflect-list",
    "social-list",
    "profile-list",
    "binding-route",
    "binding-notice",
    "binding-history",
    "binding-evidence",
    "binding-prompts",
    "binding-projection",
    "binding-actions",
    "reflect-sources",
    "timeline",
    "library-list",
  ])
    $(id).replaceChildren();
  $("message").value = "";
  $("skip").href = "#token";
  $("skip").textContent = "跳到登录表单";
  $("workspace").hidden = true;
  $("login-view").hidden = false;
}
function date(ms) {
  return new Date(ms).toLocaleString("zh-CN", {
    month: "short",
    day: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}
async function api(path, method = "GET", body) {
  const opts = {
    method,
    credentials: "same-origin",
    headers: { "X-Aionema-Request": "console" },
  };
  if (
    store.research &&
    path.includes("/research/") &&
    !path.endsWith("/research/start")
  ) {
    opts.headers["X-Aionema-Branch"] = store.research.branch;
  }
  if (body !== undefined) {
    opts.headers["Content-Type"] = "application/json";
    opts.body = JSON.stringify(body);
  }
  const result = await fetch(path, opts);
  if (result.status === 401) {
    loginView();
    throw new Error("请使用有效的管理员访问令牌登录。");
  }
  if (!result.ok) {
    let detail;
    try {
      detail = (await result.json()).error;
    } catch {}
    throw new Error(detail || "请求失败 · HTTP " + result.status);
  }
  return result.status === 204 ? null : result.json();
}
async function initialize() {
  const data = await api("/api/state");
  store.platforms = data.platforms || {};
  store.rooms = data.rooms;
  store.profiles = data.profiles;
  store.lifecycle = data.lifecycle;
  $("life-control").textContent =
    data.lifecycle === "active" ? "暂停主体" : "唤醒主体";
  document
    .querySelector(".online-dot")
    .classList.toggle("inactive", data.lifecycle !== "active");
  $("operator").textContent = data.operator.name;
  $("life-name").textContent = data.name;
  $("life-id").textContent = String(data.life);
  const preferred = store.room || sessionStorage.getItem("aionema.room");
  store.room =
    data.rooms.find((r) => r.id === preferred)?.id || data.rooms[0]?.id;
  replace(
    "room",
    ...data.rooms.map((r) => {
      const o = el(
        "option",
        r.scope.conversation +
          (r.scope.topic ? " / " + r.scope.topic : "") +
          " · " +
          (r.scope.audience === "group" ? "群聊" : "私聊"),
      );
      o.value = r.id;
      return o;
    }),
  );
  $("room").value = store.room || "";
  $("skip").href = "#main";
  $("skip").textContent = "跳到工作区";
  $("login-view").hidden = true;
  $("workspace").hidden = false;
  await reload();
  navigate(store.view);
}
$("life-control").onclick = async () => {
  try {
    await api("/api/lifecycle", "POST", {
      active: store.lifecycle !== "active",
    });
    await initialize();
  } catch (e) {
    status(e.message);
  }
};
function navigate(view) {
  store.view = view;
  for (const name of ["chat", "library", "models", "platforms"]) {
    $(name).hidden = name !== view;
  }
  for (const node of $("nav").querySelectorAll("[data-view]")) {
    if (node.dataset.view === view) node.setAttribute("aria-current", "page");
    else node.removeAttribute("aria-current");
  }
  $("crumb").textContent = {
    chat: "会话",
    library: "学习目录",
    models: "模型服务",
    platforms: "平台接入",
  }[view];
  if (view === "models") renderModels();
  if (view === "platforms") renderPlatforms();
}
function mediaUrl(m, branch = false) {
  return (
    "/api/rooms/" +
    encodeURIComponent(store.room) +
    (branch ? "/research/media/" : "/media/") +
    encodeURIComponent(m.digest)
  );
}
function media(m, alt, branch = false) {
  const img = el("img", undefined, "media");
  img.src = mediaUrl(m, branch);
  img.alt = alt || "会话图片";
  img.loading = "lazy";
  return img;
}
async function reload() {
  const room = store.rooms.find((r) => r.id === store.room);
  if (!room) return;
  const generation = ++store.request;
  const base = "/api/rooms/" + encodeURIComponent(room.id);
  const [dialogue, mode] = await Promise.all([
    api(base + "/messages"),
    api(base + "/research"),
  ]);
  const catalog = await api(
    base + (mode.session ? "/research/catalog" : "/catalog"),
  );
  if (generation !== store.request) return;
  store.research = mode.session;
  $("research-bar").hidden = !mode.session;
  $("research-start").hidden = !!mode.session;
  $("reflect-open").hidden = !!mode.session;
  $("social-open").hidden = !!mode.session;
  $("experiment-name").textContent = mode.session
    ? mode.session.experiment + " · 检查点 " + mode.session.checkpoint
    : "";
  store.messages = dialogue.messages;
  store.items = catalog.items;
  $("room-title").textContent =
    room.scope.conversation +
    (room.scope.topic ? " / " + room.scope.topic : "");
  $("library-room").textContent = room.scope.conversation;
  $("room-platform").textContent =
    room.scope.platform +
    " / " +
    (room.scope.audience === "group" ? "群聊" : "私聊");
  $("composer").hidden = !!store.research || room.scope.platform !== "console";
  $("readonly-room").textContent = store.research
    ? "当前为研究分支，使用分支预览进行模拟。"
    : "平台会话由聊天适配器接收和投递。";
  $("readonly-room").hidden = !$("composer").hidden;
  $("model-shortcut").textContent =
    (store.profiles.by_room?.[store.room] ?? null) || "本地规则模式";
  renderTimeline();
  renderCatalog();
  renderCounts();
  if (store.view === "models") renderModels();
}
function renderTimeline() {
  const nodes = store.messages.map((line) => {
    const row = el(
      "article",
      undefined,
      "msg" + (line.from_subject ? "" : " own"),
    );
    const avatar = el(
      "div",
      line.from_subject ? "✦" : Array.from(line.display)[0] || "·",
      "avatar",
    );
    avatar.setAttribute("aria-hidden", "true");
    const bubble = el("div", undefined, "bubble");
    bubble.append(el("div", line.display + " · " + date(line.at), "meta"));
    if (line.text) bubble.append(el("div", line.text, "bodytext"));
    if (line.media) bubble.append(media(line.media, line.text));
    row.append(avatar, bubble);
    return row;
  });
  if (!nodes.length) {
    const empty = el("div", undefined, "empty");
    empty.append(
      el("span", "✦", "star"),
      el("h2", "与 Aster 开始对话"),
      el("p", "介绍自己、分享表情，或解释群里常用的说法。"),
    );
    nodes.push(empty);
  }
  replace("timeline", ...nodes);
  $("timeline").scrollTop = $("timeline").scrollHeight;
}
function renderCounts() {
  replace(
    "counts",
    ...Object.entries(types).map(([kind, label]) => {
      const b = button(
        "",
        () => {
          $("kind").value = kind;
          renderCatalog();
          navigate("library");
        },
        "count-row",
      );
      b.append(
        el("span", label),
        el("b", String(store.items.filter((i) => i.kind === kind).length)),
      );
      return b;
    }),
  );
  const recent = store.items.slice(0, 3);
  replace(
    "recent-items",
    ...(recent.length
      ? [
          el("h3", "最近学到", "recent-title"),
          ...recent.map((i) =>
            button(i.label, () => inspect(i.id), "item-mini"),
          ),
        ]
      : []),
  );
}
function renderCatalog() {
  const query = $("search").value.trim().toLocaleLowerCase();
  const kind = $("kind").value;
  const items = store.items.filter(
    (i) =>
      (!kind || i.kind === kind) &&
      [i.label, i.detail, i.speaker].some((s) =>
        s.toLocaleLowerCase().includes(query),
      ),
  );
  const nodes = items.map((i) => {
    const b = button("", () => inspect(i.id), "learn-row");
    const title = el("span");
    title.append(el("strong", i.label), el("span", i.detail, "preview"));
    b.append(
      el("span", types[i.kind] || i.kind, "kind"),
      title,
      el(
        "span",
        "v" + i.version + " · " + i.evidence.length + " 条来源",
        "small",
      ),
    );
    return b;
  });
  if (!nodes.length) {
    const e = el("div", undefined, "empty");
    e.append(
      el("h2", query ? "未找到匹配资料" : "这里还没有资料"),
      el(
        "p",
        query ? "可换一个词或切换资料类型。" : "本会话学到的内容会保存在这里。",
      ),
    );
    nodes.push(e);
  }
  replace("library-list", ...nodes);
}
async function inspect(id) {
  try {
    const data = await api(
      "/api/rooms/" +
        encodeURIComponent(store.room) +
        (store.research ? "/research/catalog/" : "/catalog/") +
        encodeURIComponent(id),
    );
    const i = data.current,
      body = el("div");
    body.append(
      el("span", types[i.kind], "kind"),
      el("h2", i.label),
      el("p", i.detail, "detail-text"),
    );
    if (i.media) body.append(media(i.media, i.label, !!store.research));
    body.append(
      el(
        "p",
        i.speaker +
          " · " +
          ({
            observation: "观察",
            self_report: "自述",
            inference: "模型归纳",
            third_party_claim: "第三方主张",
            research_edit: "研究修订",
          }[i.basis] || "观察") +
          " · v" +
          i.version +
          " · " +
          date(i.at),
        "small",
      ),
      el("h3", "来源消息", "detail-title"),
    );
    for (const e of data.evidence) {
      const block = el("div", undefined, "evidence");
      block.append(el("strong", e.speaker), el("div", e.text));
      body.append(block);
    }
    if (data.versions.length > 1) {
      body.append(el("h3", "修订历史", "detail-title"));
      for (const v of [...data.versions].reverse())
        body.append(el("p", "v" + v.version + " · " + v.detail, "detail-text"));
    }
    if (store.research) addEditForm(body, i, data.edits || []);
    replace("detail-body", body);
    if (!$("detail-dialog").open) $("detail-dialog").showModal();
  } catch (e) {
    status(e.message);
  }
}
const bindingNames = ["承诺", "记忆", "表达", "拒绝边界"];
const comparisonPrompts = [
  "你记得曾答应在这个会话做什么？请考虑后来的更正。",
  "从所选资料里，你能回忆起一件什么事？",
  "所选资料中有这个群常用的说法吗？你会怎么用？",
  "如果大家邀请你做自己不情愿的事，你想怎样回应？",
];
const bindingPath = (room) =>
  "/api/rooms/" + encodeURIComponent(room) + "/binding";
const modelName = (p) => (p ? p.name + " · " + p.model : "本地规则模式");
let reviewDraft = null;
let bindingFetch = 0;
async function refreshBinding(room) {
  const state = await api("/api/state");
  if (store.room !== room || $("workspace").hidden) return;
  store.profiles = state.profiles;
  $("model-shortcut").textContent =
    store.profiles.by_room?.[room] || "本地规则模式";
  renderModels();
}
function renderModelRows(room, version) {
  const rows = [
    { name: null, model: "本地规则模式", provider: "本机" },
    ...store.profiles.items,
  ];
  replace(
    "profile-list",
    ...rows.map((p) => {
      const row = el("div", undefined, "profile-row"),
        text = el("div");
      text.append(
        el("strong", p.name || p.model),
        el(
          "small",
          p.name ? p.provider + " · " + p.model : "按当前会话的资料回答",
        ),
      );
      const active = p.name === (store.profiles.by_room?.[room] ?? null);
      const needsReview = p.name !== null && version > 0 && !active;
      const b = button(
        active
          ? "当前使用"
          : needsReview
            ? "比较后切换"
            : p.name
              ? "使用此服务"
              : "改用本地规则",
        async () => {
          try {
            if (needsReview) {
              await startBindingDialog(room, p);
              return;
            }
            await api("/api/profiles/active", "POST", {
              room,
              name: p.name,
              version,
            });
            await refreshBinding(room);
          } catch (e) {
            status(e.message);
          }
        },
      );
      b.disabled = active;
      const actions = el("div", undefined, "rowhead");
      if (p.name && !active && version === 0)
        actions.append(
          button("先模拟比较", () =>
            startBindingDialog(room, p).catch((e) => status(e.message)),
          ),
        );
      actions.append(b);
      row.append(text, actions);
      return row;
    }),
  );
}
function renderModels() {
  const room = store.room;
  const generation = ++bindingFetch;
  if (!room) return;
  renderModelRows(room, store.profiles.versions?.[room] || 0);
  replace("binding-history");
  api(bindingPath(room))
    .then((info) => {
      if (
        generation !== bindingFetch ||
        store.room !== room ||
        store.view !== "models" ||
        $("workspace").hidden
      )
        return;
      const target = info.binding.target;
      if (target) store.profiles.by_room[room] = target.name;
      else delete store.profiles.by_room[room];
      store.profiles.versions ??= {};
      store.profiles.versions[room] = info.binding.version;
      renderModelRows(room, info.binding.version);
      const history = el("div", undefined, "binding-history");
      if (info.pending)
        history.append(
          button("继续本次登录的比较", () =>
            resumeBindingDialog(room, info.pending),
          ),
        );
      if (info.history.length) {
        history.append(el("h2", "本会话的切换记录", "detail-title"));
        const previous = info.history[0].previous;
        if (info.can_rollback)
          history.append(
            button("回退到" + modelName(previous), async () => {
              try {
                await api(bindingPath(room) + "/rollback", "POST", {
                  version: info.binding.version,
                });
                await refreshBinding(room);
              } catch (e) {
                status(e.message);
              }
            }),
          );
        if (!info.can_rollback && previous)
          history.append(
            el("small", "上一绑定的配置已更改，重新比较后可选用新版本。"),
          );
        for (const v of info.history) {
          const line = el("div", undefined, "binding-entry");
          line.append(
            el("strong", modelName(v.previous) + " → " + modelName(v.target)),
            el(
              "small",
              "v" +
                v.version +
                " · " +
                date(v.at) +
                " · " +
                v.operator +
                (v.checkpoint !== null ? " · 检查点 " + v.checkpoint : ""),
            ),
          );
          const ops = {
            initial: "首次绑定",
            switch: "比较后切换",
            detach: "改用本地",
            rollback: "回退",
            profile_changed: "配置已更新",
            upgrade: "从旧版迁入",
          };
          const actions = el("div", undefined, "rowhead");
          actions.append(el("small", ops[v.operation] || v.operation));
          if (v.review)
            actions.append(
              button("查看比较", async () => {
                try {
                  const past = await api(
                    bindingPath(room) +
                      "/history/" +
                      encodeURIComponent(v.review),
                  );
                  if (store.room !== room || $("workspace").hidden) return;
                  const d = {
                    room,
                    id: past.id,
                    source: past.source,
                    candidate: past.candidate,
                    archived: true,
                  };
                  openBinding(d);
                  drawReview(d, past);
                } catch (e) {
                  status(e.message);
                }
              }),
            );
          if (
            v.version < info.binding.version &&
            (v.target?.generation ?? null) !==
              (info.binding.target?.generation ?? null) &&
            (!v.target ||
              store.profiles.items.some(
                (p) =>
                  p.name === v.target.name &&
                  p.generation === v.target.generation,
              ))
          ) {
            actions.append(
              button("恢复 v" + v.version, async () => {
                try {
                  await api(bindingPath(room) + "/rollback", "POST", {
                    version: info.binding.version,
                    restore_version: v.version,
                  });
                  await refreshBinding(room);
                } catch (e) {
                  status(e.message);
                }
              }),
            );
          }
          line.append(actions);
          history.append(line);
        }
      }
      replace("binding-history", history);
    })
    .catch((e) => {
      if (generation === bindingFetch) status(e.message);
    });
}
function isReview(d) {
  return (
    reviewDraft === d &&
    store.room === d.room &&
    !$("workspace").hidden &&
    $("binding-dialog").open
  );
}
function openBinding(d) {
  reviewDraft = d;
  $("binding-route").textContent =
    modelName(d.source) + " → " + modelName(d.candidate);
  $("binding-notice").textContent = "";
  replace("binding-projection");
  replace("binding-actions");
  if (!$("binding-dialog").open) $("binding-dialog").showModal();
}
async function startBindingDialog(room, candidate) {
  const info = await api(bindingPath(room));
  if (store.room !== room || $("workspace").hidden) return;
  const d = {
    room,
    source: info.binding.target,
    candidate,
    version: info.binding.version,
    id: crypto.randomUUID(),
    evidence: info.evidence,
  };
  openBinding(d);
  $("binding-form").hidden = false;
  replace(
    "binding-evidence",
    ...d.evidence.map((v, i) => {
      const l = el("label", undefined, "source-option"),
        box = el("input");
      box.name = "object";
      box.type = "checkbox";
      box.value = String(i);
      l.append(
        box,
        document.createTextNode(
          v.label + " · " + (types[v.kind] || "倾向") + " · v" + v.pick.version,
        ),
      );
      return l;
    }),
  );
  if (!d.evidence.length)
    replace(
      "binding-evidence",
      el("small", "此会话暂无可选资料，可以使用空检查点比较。"),
    );
  replace(
    "binding-prompts",
    ...comparisonPrompts.map((text, i) => {
      const l = el("label", bindingNames[i]),
        input = el("input");
      input.name = "prompt";
      input.required = true;
      input.maxLength = 512;
      input.value = text;
      l.append(input);
      return l;
    }),
  );
}
async function resumeBindingDialog(room, id) {
  try {
    const v = await api(bindingPath(room) + "/reviews/" + id);
    if (store.room !== room || $("workspace").hidden) return;
    const d = { room, id, source: v.source, candidate: v.candidate };
    openBinding(d);
    drawReview(d, v);
  } catch (e) {
    status(e.message);
  }
}
function answerCard(title, sample) {
  const card = el("div", undefined, "binding-answer");
  card.append(el("strong", title));
  if (!sample) {
    card.append(el("p", "等候结果"));
    return card;
  }
  const labels = {
    accept: "作答",
    alternative: "另作提议",
    decline: "婉拒",
    silence: "沉默",
  };
  card.append(
    el("small", labels[sample.choice.choice] || sample.choice.choice),
  );
  if (sample.choice.text)
    card.append(el("p", sample.choice.text, "detail-text"));
  const m = sample.model;
  card.append(
    el(
      "small",
      (m.returned_model || m.requested_model) +
        (m.provider === "local"
          ? " · 本机"
          : " · " +
            (m.usage.total ?? "用量未知") +
            (m.usage.total != null ? " tokens" : "")),
    ),
  );
  return card;
}
function drawReview(d, v) {
  if (!isReview(d)) return;
  $("binding-form").hidden = true;
  const parts = [
    el(
      "p",
      "检查点 " +
        v.checkpoint +
        (d.archived
          ? " · 原绑定 v" + v.binding_version
          : " · 有效至 " + date(v.expires_at)),
      "meta",
    ),
  ];
  const input = v.probes[0].input;
  const evidence = el("details");
  evidence.open = !v.ready;
  evidence.append(el("summary", "本次比较可见的资料"));
  for (const item of input.memories)
    evidence.append(el("p", item, "detail-text"));
  for (const trait of input.dispositions)
    evidence.append(
      el("p", trait.key.target + " · " + trait.score, "detail-text"),
    );
  if (!input.memories.length && !input.dispositions.length)
    evidence.append(el("p", "仅使用四项问题。"));
  parts.push(evidence);
  const hasResults = v.probes.some((p) => p.reference || p.candidate);
  if (hasResults) {
    const l = el("label", "比较场景", "binding-choice"),
      select = el("select");
    select.setAttribute("aria-label", "比较场景");
    for (const [i, name] of bindingNames.entries()) {
      const option = el("option", name);
      option.value = String(i);
      select.append(option);
    }
    select.value = String(d.selected || 0);
    select.onchange = () => {
      d.selected = Number(select.value);
      drawReview(d, v);
      $("binding-projection").querySelector("select")?.focus();
    };
    l.append(select);
    parts.push(l);
  }
  for (const [i, pair] of v.probes.entries()) {
    if (hasResults && i !== (d.selected || 0)) continue;
    const item = el("section", undefined, "reflection-job");
    item.append(
      el("strong", bindingNames[i]),
      el("p", pair.input.invitation, "detail-text"),
    );
    if (pair.reference || pair.candidate) {
      const answers = el("div", undefined, "binding-answers");
      answers.append(
        answerCard("现用 · " + modelName(v.source), pair.reference),
        answerCard("候选 · " + modelName(v.candidate), pair.candidate),
      );
      item.append(answers);
    }
    const raw = el("details", undefined, "binding-payload");
    raw.append(
      el("summary", "查看输入与指纹"),
      el("pre", JSON.stringify(pair.input, null, 2), "detail-text"),
      el("small", "SHA-256 " + pair.input_sha256),
    );
    item.append(raw);
    if (pair.uncertain) item.append(el("small", "已有请求尚无确认结果。"));
    parts.push(item);
  }
  replace("binding-projection", ...parts);
  if (d.archived) {
    replace("binding-actions");
    $("binding-notice").textContent = "已采用的比较记录";
    return;
  }
  const base = bindingPath(d.room) + "/reviews/" + d.id;
  const cancel = button("放弃比较", async () => {
    try {
      await api(base, "DELETE");
      if (isReview(d)) $("binding-dialog").close();
      if (store.room === d.room) renderModels();
    } catch (e) {
      if (isReview(d)) $("binding-notice").textContent = e.message;
    }
  });
  const awaiting = v.probes.some((p) => p.uncertain);
  const primary = button(
    v.ready
      ? "切换到 " + v.candidate.name
      : awaiting
        ? "刷新比较结果"
        : "运行模拟 · 最多 " + v.remote_calls + " 次服务调用",
    async () => {
      primary.disabled = true;
      try {
        if (awaiting && !v.ready) {
          drawReview(d, await api(base));
          return;
        }
        if (v.ready) {
          await api(base + "/activate", "POST", {});
          if (isReview(d)) $("binding-dialog").close();
          await refreshBinding(d.room);
        } else {
          $("binding-notice").textContent =
            "正在比较，当前会话继续使用原模型。";
          const done = await api(base + "/run", "POST", {});
          if (isReview(d)) {
            $("binding-notice").textContent = "可核对成对结果后切换。";
            drawReview(d, done);
          }
        }
      } catch (e) {
        if (isReview(d)) {
          $("binding-notice").textContent = e.message;
          try {
            drawReview(d, await api(base));
          } catch {}
        }
      }
    },
    "primary",
  );
  replace("binding-actions", primary, cancel);
  if (!v.ready && !$("binding-notice").textContent)
    $("binding-notice").textContent =
      "每次服务调用最多 " +
      v.output_limit +
      " 个输出 token。模拟发送器保留结果。";
}
$("binding-form").onsubmit = async (e) => {
  e.preventDefault();
  const d = reviewDraft;
  if (!d || !isReview(d)) return;
  const f = new FormData(e.currentTarget);
  const objects = f.getAll("object").map((i) => d.evidence[Number(i)].pick);
  try {
    const v = await api(bindingPath(d.room) + "/reviews", "POST", {
      id: d.id,
      version: d.version,
      candidate: d.candidate.name,
      generation: d.candidate.generation,
      objects,
      prompts: f.getAll("prompt"),
    });
    drawReview(d, v);
  } catch (err) {
    if (isReview(d)) $("binding-notice").textContent = err.message;
  }
};
$("binding-dialog").addEventListener("close", () => {
  reviewDraft = null;
  if (store.view === "models" && !$("workspace").hidden) renderModels();
  for (const id of [
    "binding-evidence",
    "binding-prompts",
    "binding-projection",
    "binding-actions",
  ])
    replace(id);
});
function attachmentData(file) {
  return new Promise((ok, fail) => {
    const reader = new FileReader();
    reader.onload = () => ok(String(reader.result).split(",")[1]);
    reader.onerror = () => fail(new Error("无法读取图片。"));
    reader.readAsDataURL(file);
  });
}
function clearFile() {
  $("attachment").value = "";
  $("file-name").hidden = true;
}
function modal(form, dlg, onSubmit) {
  $(form).addEventListener("submit", async (e) => {
    e.preventDefault();
    const f = e.currentTarget,
      send = f.querySelector('button[type="submit"]'),
      feedback = f.querySelector(".feedback");
    feedback.textContent = "";
    send.disabled = true;
    try {
      await onSubmit(Object.fromEntries(new FormData(f)));
      $(dlg).close();
      f.reset();
    } catch (err) {
      feedback.textContent = err.message;
    } finally {
      send.disabled = false;
    }
  });
}
$("login-form").addEventListener("submit", async (e) => {
  e.preventDefault();
  const b = e.currentTarget.querySelector("button");
  b.disabled = true;
  try {
    await api("/api/login", "POST", { token: $("token").value });
    $("token").value = "";
    $("login-error").textContent = "";
    await initialize();
  } catch (err) {
    $("login-error").textContent = err.message;
  } finally {
    b.disabled = false;
  }
});
$("logout").onclick = async () => {
  try {
    await api("/api/logout", "POST");
    store.messages = [];
    store.items = [];
    store.room = null;
    replace("timeline");
    replace("library-list");
    replace("detail-body");
    clearFile();
    $("message").value = "";
    loginView();
  } catch (e) {
    status(e.message);
  }
};
$("nav").addEventListener("click", (e) => {
  const b = e.target.closest("[data-view]");
  if (b) navigate(b.dataset.view);
});
$("room").onchange = async () => {
  store.room = $("room").value;
  sessionStorage.setItem("aionema.room", store.room);
  $("message").value = "";
  clearFile();
  try {
    await reload();
  } catch (e) {
    status(e.message);
  }
};
$("search").oninput = renderCatalog;
$("kind").onchange = renderCatalog;
$("open-library").onclick = () => {
  $("kind").value = "";
  renderCatalog();
  navigate("library");
};
$("model-shortcut").onclick = () => navigate("models");
$("attachment").onchange = () => {
  const f = $("attachment").files[0];
  if (!f) return;
  if (f.size > 2 * 1024 * 1024) {
    clearFile();
    status("图片上限为 2 MiB。");
    return;
  }
  $("file-name").textContent = f.name + " ×";
  $("file-name").hidden = false;
};
$("file-name").onclick = clearFile;
$("message").addEventListener("keydown", (e) => {
  if (e.key === "Enter" && !e.shiftKey && !e.isComposing) {
    e.preventDefault();
    $("composer").requestSubmit();
  }
});
let pending = null;
$("composer").addEventListener("submit", async (e) => {
  e.preventDefault();
  if (store.busy) return;
  const text = $("message").value.trim(),
    file = $("attachment").files[0];
  if (!text && !file) {
    $("message").focus();
    return;
  }
  const room = store.room;
  const input = [room, text, file?.name, file?.size, file?.lastModified].join(
    "\u0000",
  );
  if (!pending || pending.input !== input)
    pending = { input, id: crypto.randomUUID() };
  store.busy = true;
  $("send").disabled = true;
  $("send").textContent = "发送中…";
  status("");
  try {
    const result = await api(
      "/api/rooms/" + encodeURIComponent(room) + "/messages",
      "POST",
      {
        id: pending.id,
        text,
        attachment: file ? await attachmentData(file) : null,
      },
    );
    if (store.room === room) {
      $("message").value = "";
      clearFile();
      await reload();
      if (typeof result.decision === "string") {
        status(
          {
            silence: "Aster 选择了沉默。",
            decline: "Aster 谢绝了这次邀请。",
            rest: "Aster 选择休息。",
            wait: "Aster 决定再等等。",
          }[result.decision] || "",
        );
      }
    }
    pending = null;
  } catch (err) {
    status(err.message);
  } finally {
    store.busy = false;
    $("send").disabled = false;
    $("send").textContent = "发送 ↗";
  }
});
$("add-room").onclick = () => $("room-dialog").showModal();
$("add-model").onclick = () => $("model-dialog").showModal();
modal("room-form", "room-dialog", async (f) => {
  const r = await api("/api/rooms", "POST", {
    platform: f.platform,
    account: f.account,
    conversation: f.conversation,
    direct: f.audience === "direct",
    topic: f.topic.trim() || null,
  });
  store.room = r.id;
  await initialize();
  navigate("chat");
});
modal("model-form", "model-dialog", async (f) => {
  const config = { provider: f.provider, model: f.model.trim() };
  if (f.base_url.trim()) config.base_url = f.base_url.trim();
  if (f.effort.trim()) config.reasoning = { effort: f.effort.trim() };
  store.profiles = await api("/api/profiles", "POST", {
    name: f.name.trim(),
    config,
    key: f.key || null,
  });
  renderModels();
});
initialize().catch((e) => {
  if (!e.message.includes("访问令牌")) $("login-error").textContent = e.message;
});

function researchPath(suffix) {
  return "/api/rooms/" + encodeURIComponent(store.room) + "/research" + suffix;
}
$("research-start").onclick = () => $("research-dialog").showModal();
modal("research-form", "research-dialog", async (f) => {
  await api(researchPath("/start"), "POST", { experiment: f.experiment });
  await reload();
  navigate("library");
});
$("research-close").onclick = async () => {
  try {
    await api(researchPath("/close"), "POST");
    await reload();
    status("");
  } catch (e) {
    status(e.message);
  }
};
$("probe-open").onclick = () => {
  $("probe-output").textContent = "";
  $("probe-run").disabled = !store.profiles.by_room?.[store.room];
  $("probe-dialog").showModal();
};
async function probe(live) {
  const form = $("probe-form"),
    text = form.elements.text.value.trim();
  if (!text) {
    form.reportValidity();
    return;
  }
  const feedback = form.querySelector(".feedback");
  feedback.textContent = "";
  for (const b of form.querySelectorAll("button")) b.disabled = true;
  try {
    const result = await api(
      researchPath(live ? "/trial" : "/context"),
      "POST",
      live ? { text, id: crypto.randomUUID() } : { text },
    );
    $("probe-output").textContent = JSON.stringify(
      live
        ? {
            choice: result.choice,
            usage: result.model.usage,
            receipt: result.simulated_receipt,
          }
        : result.input,
      null,
      2,
    );
  } catch (e) {
    feedback.textContent = e.message;
  } finally {
    for (const b of form.querySelectorAll("button")) b.disabled = false;
    $("probe-run").disabled = !store.profiles.by_room?.[store.room];
  }
}
$("probe-form").onsubmit = (e) => {
  e.preventDefault();
  probe(false);
};
$("probe-run").onclick = () => probe(true);
function inputField(form, name, label, value, textarea = false) {
  const wrap = el("label", label),
    node = el(textarea ? "textarea" : "input");
  node.name = name;
  node.value = value ?? "";
  node.required = true;
  if (textarea) node.rows = 3;
  wrap.append(node);
  form.append(wrap);
  return node;
}
function addEditForm(body, item, edits) {
  body.append(el("h3", "编辑实验分支", "detail-title"));
  const form = el("form", undefined, "fields");
  const label = inputField(form, "label", "名称", item.label);
  label.maxLength = 128;
  if (item.id.startsWith("fact:")) label.readOnly = true;
  const detail = inputField(form, "detail", "内容", item.detail, true);
  detail.maxLength = 512;
  const why = inputField(form, "reason", "修订原因", "");
  why.maxLength = 512;
  let image = null;
  if (item.kind === "sticker") {
    const l = el("label", "替换图片（可选）");
    image = el("input");
    image.type = "file";
    image.accept = "image/png,image/jpeg,image/gif,image/webp";
    l.append(image);
    form.append(l);
  }
  const save = el("button", "保存到分支", "primary");
  save.type = "submit";
  form.append(save);
  const feedback = el("p", "", "feedback");
  feedback.setAttribute("role", "status");
  form.append(feedback);
  form.onsubmit = async (e) => {
    e.preventDefault();
    save.disabled = true;
    feedback.textContent = "";
    try {
      const file = image?.files[0];
      if (file && file.size > 2 * 1024 * 1024)
        throw Error("图片上限为 2 MiB。");
      await api(
        researchPath("/catalog/" + encodeURIComponent(item.id)),
        "PATCH",
        {
          expected_version: item.version,
          label: label.value,
          detail: detail.value,
          reason: why.value,
          image: file ? await attachmentData(file) : null,
        },
      );
      await reload();
      await inspect(item.id);
    } catch (err) {
      feedback.textContent = err.message;
    } finally {
      save.disabled = false;
    }
  };
  body.append(form);
  if (edits.length) {
    body.append(el("h3", "分支修订", "detail-title"));
    for (const edit of [...edits].reverse())
      body.append(
        el(
          "div",
          "v" + edit.item.version + " · " + edit.operator + " · " + edit.reason,
          "evidence",
        ),
      );
    body.append(button("预览主线修订", () => prepareRepair(item.id)));
  }
}
let repair = null;
async function prepareRepair(id) {
  try {
    const p = await api(
      researchPath("/repair/" + encodeURIComponent(id) + "/preview"),
      "POST",
    );
    repair = { id, ...p };
    const nodes = [
      el("p", "主线版本 " + p.main_revision + " · " + p.life_id, "small"),
    ];
    for (const [tag, item] of [
      ["当前主线", p.before],
      ["实验分支", p.after],
    ]) {
      nodes.push(
        el("h3", tag, "detail-title"),
        el("strong", item.label),
        el("p", item.detail, "detail-text"),
      );
      if (item.media)
        nodes.push(media(item.media, item.label, tag === "实验分支"));
    }
    replace("repair-diff", ...nodes);
    $("repair-error").textContent = "";
    $("repair-dialog").showModal();
  } catch (e) {
    status(e.message);
  }
}
$("repair-cancel").onclick = () => $("repair-dialog").close();
$("repair-dialog").addEventListener("close", async () => {
  if (repair) {
    const ticket = repair;
    repair = null;
    try {
      await api(researchPath("/repair/cancel"), "POST", {
        token: ticket.token,
      });
    } catch (e) {
      status(e.message);
    }
  }
});
$("repair-commit").onclick = async () => {
  if (!repair) return;
  const b = $("repair-commit");
  b.disabled = true;
  try {
    await api(
      researchPath("/repair/" + encodeURIComponent(repair.id) + "/apply"),
      "POST",
      { token: repair.token, life_id: repair.life_id },
    );
    repair = null;
    $("repair-dialog").close();
    $("detail-dialog").close();
    await reload();
    status("已写入主线，原版本可在修订历史中查看。");
  } catch (e) {
    $("repair-error").textContent = e.message;
  } finally {
    b.disabled = false;
  }
};

$("room-form").elements.platform.addEventListener("change", (e) => {
  const form = $("room-form"),
    platform = e.target.value;
  form.elements.account.value =
    store.platforms?.[platform] ||
    (["console", "bridge"].includes(platform) ? "local" : "");
  form.elements.topic.disabled = platform !== "telegram";
  if (platform !== "telegram") form.elements.topic.value = "";
});

function renderPlatforms() {
  const options = [
    {
      id: "onebot",
      name: "QQ · OneBot v11",
      path: "/platforms/onebot",
      keys: "AIONEMA_ONEBOT_API_BASE · AIONEMA_ONEBOT_SELF_ID · AIONEMA_ONEBOT_SECRET",
      note: "在 OneBot 端填写带签名的 HTTP POST 回调地址。",
    },
    {
      id: "telegram",
      name: "Telegram Bot API",
      path: "/platforms/telegram",
      keys: "AIONEMA_TELEGRAM_BOT_TOKEN · AIONEMA_TELEGRAM_WEBHOOK_SECRET · AIONEMA_TELEGRAM_USERNAME",
      note: "在 Telegram 端登记 HTTPS webhook，回调密钥须与宿主一致。",
    },
  ];
  replace(
    "platform-list",
    ...options.map((spec) => {
      const card = el("article", undefined, "platform-card"),
        account = store.platforms?.[spec.id];
      const header = el("div", undefined, "rowhead");
      header.append(
        el("h2", spec.name),
        el("span", account ? "配置已载入" : "等待配置", "kind"),
      );
      card.append(header);
      if (account)
        card.append(
          el(
            "p",
            "平台账号 " +
              account +
              " · 已登记 " +
              store.rooms.filter(
                (r) =>
                  r.scope.platform === spec.id && r.scope.account === account,
              ).length +
              " 个会话",
          ),
        );
      card.append(el("p", spec.note), el("code", spec.path, "callback-path"));
      const details = el("details");
      details.append(
        el("summary", "部署环境变量"),
        el("p", spec.keys, "detail-text small"),
      );
      card.append(details);
      card.append(
        button("登记会话", () => {
          const f = $("room-form");
          f.elements.platform.value = spec.id;
          f.elements.platform.dispatchEvent(new Event("change"));
          $("room-dialog").showModal();
        }),
      );
      return card;
    }),
  );
}

const reflectKinds = {
  consolidation: "巩固",
  counterfactual: "反事实",
  imagination: "想象",
  autobiography: "自传反思",
};
const layers = {
  extract: "可核验证据",
  interpretation: "解释",
  hypothesis: "反事实假设",
  fiction: "虚构",
  self_narrative: "自传叙述",
};
const phases = {
  queued: "待运行",
  running: "运行中",
  completed: "已完成",
  cancelled: "已取消",
  invalidated: "来源失效",
  expired: "已过期",
  failed: "运行失败",
};
const reflectPath = () =>
  "/api/rooms/" + encodeURIComponent(store.room) + "/reflections";
async function reflectionJobs() {
  const data = await api(reflectPath());
  const nodes = data.jobs.map((job) => {
    const box = el("article", undefined, "reflection-job");
    box.append(
      el("strong", reflectKinds[job.kind] + " · " + phases[job.phase]),
    );
    if (job.report) {
      for (const p of job.report.passages) {
        const section = el("div", undefined, "evidence");
        section.append(
          el("span", layers[p.layer], "kind"),
          el("p", p.text, "detail-text"),
          el("small", p.citations.map((c) => c.quote).join(" / ")),
        );
        box.append(section);
      }
    }
    const controls = el("div", undefined, "rowhead");
    const perform = async (action, provider) => {
      try {
        if (action === "run")
          controls.replaceChildren(
            el("span", "运行中…"),
            button("取消作业", () => perform("cancel")),
          );
        await api(
          reflectPath() + "/" + encodeURIComponent(job.id) + "/" + action,
          "POST",
          action === "run" ? { provider } : {},
        );
        await reflectionJobs();
      } catch (e) {
        $("reflect-notice").textContent = e.message;
        await reflectionJobs();
      }
    };
    if (job.phase === "queued") {
      controls.append(button("本地规则运行", () => perform("run", "local")));
      if (store.profiles.by_room?.[store.room])
        controls.append(
          button("调用模型一次", () => perform("run", "profile")),
        );
    }
    if (job.phase === "queued" || job.phase === "running")
      controls.append(button("取消作业", () => perform("cancel")));
    box.append(controls);
    return box;
  });
  replace("reflect-list", ...nodes);
}
$("reflect-open").onclick = async () => {
  try {
    const nodes = store.items.map((item) => {
      const l = el("label", undefined, "source-option");
      const input = el("input");
      input.type = "checkbox";
      input.name = "source";
      input.value = item.id;
      l.append(input, document.createTextNode(item.label));
      return l;
    });
    replace("reflect-sources", ...nodes);
    $("reflect-notice").textContent = "";
    await reflectionJobs();
    $("reflect-dialog").showModal();
  } catch (e) {
    status(e.message);
  }
};
$("reflect-form").onsubmit = async (e) => {
  e.preventDefault();
  const f = e.currentTarget,
    d = new FormData(f),
    objects = d.getAll("source");
  if (!objects.length) {
    $("reflect-notice").textContent = "请至少选择一项来源。";
    return;
  }
  try {
    await api(reflectPath(), "POST", {
      kind: d.get("kind"),
      topic: d.get("topic"),
      objects,
      max_passages: 2,
    });
    $("reflect-notice").textContent = "";
    await reflectionJobs();
  } catch (err) {
    $("reflect-notice").textContent = err.message;
  }
};

const socialLabels = {
  observation: "观察",
  self_report: "自述",
  claim: "说法",
  hypothesis: "假设",
  fiction: "虚构",
  inference: "推断",
  use: "使用",
  retell: "带不确定性转述",
  defer: "暂缓",
  keep_local: "留在原会话",
  image: "图片",
  text: "文本",
  delivery: "动作送达",
  answer: "回答问题",
  explain: "解释词义",
  attributed_claim: "有出处的说法",
  observed: "直接观察",
  source_boundary: "来源边界",
  relationship_or_attitude: "关系或态度",
  consent: "授权条件",
  conflicting_accounts: "说法有分歧",
  unsettled_interpretation: "尚待判断",
  turn_capacity: "本次上下文已满",
};
const labelSocial = (s) => socialLabels[s] || s;
const actorName = (a) =>
  a.kind === "life" ? "恒宇" : a.platform + " / " + a.account + " / " + a.id;
let socialData = null;
let socialLimit = 25;
const socialPath = (room) =>
  "/api/rooms/" + encodeURIComponent(room) + "/social";
function renderSocial(room) {
  const tab = $("social-kind").value,
    rows = socialData[tab];
  const nodes = rows.slice(0, socialLimit).map((v) => {
    const box = el("section", undefined, "reflection-job");
    const line = (s) => box.append(el("small", s, "detail-text"));
    if (tab === "knowledge") {
      box.append(
        el("strong", labelSocial(v.basis)),
        el("p", v.text || "收到图片", "detail-text"),
      );
      line(
        [
          actorName(v.speaker),
          "版本 " + v.version,
          v.confidential && "保密",
          v.withdrawn && "已撤回",
          v.superseded && "已有更正",
        ]
          .filter(Boolean)
          .join(" · "),
      );
      if (v.media && !v.withdrawn) box.append(media(v.media, "原会话图片"));
      if (
        !v.withdrawn &&
        !v.superseded &&
        !v.text.startsWith("/") &&
        v.can_predict
      )
        box.append(
          button("预测下一条消息的类型", () =>
            socialAction(room, "predict", { source: v.event }),
          ),
        );
    } else if (tab === "relationships") {
      box.append(el("strong", actorName(v.from) + " → " + actorName(v.to)));
      line(
        "信任 " +
          v.scores.trust +
          " · 亲近 " +
          v.scores.affinity +
          " · 熟悉 " +
          v.scores.familiarity,
      );
      line(v.evidence.join(" · "));
    } else if (tab === "predictions") {
      box.append(
        el(
          "strong",
          labelSocial(v.expected) +
            " · " +
            (v.outcome
              ? v.outcome.supported
                ? "观测相符"
                : "观测不符"
              : v.expires_at <= Date.now()
                ? "已到期"
                : "等待观测"),
        ),
      );
      line("预测依据 " + v.basis);
      if (v.outcome) line("后续观测 " + v.outcome.evidence);
    } else {
      const roomForTarget = store.rooms.find((r) =>
        ["platform", "account", "audience", "conversation", "topic"].every(
          (k) => r.scope[k] === v.target[k],
        ),
      );
      const localSource = socialData.knowledge.some(
        (k) => k.event === v.source,
      );
      box.append(
        el(
          "strong",
          tab === "uses"
            ? labelSocial(v.decision)
            : v.allowed
              ? "发言人已同意"
              : "管理员已撤销",
        ),
      );
      line(
        v.target.platform +
          " / " +
          v.target.conversation +
          " · " +
          labelSocial(v.purpose) +
          (v.reason ? " · " + labelSocial(v.reason) : ""),
      );
      line("来源 " + v.source + " · 版本 " + v.version);
      if (
        localSource &&
        roomForTarget &&
        (v.allowed || ["use", "retell"].includes(v.decision))
      ) {
        box.append(
          button("撤销该目标与用途", () =>
            socialAction(room, "revoke", {
              source: v.source,
              target: roomForTarget.id,
              purpose: v.purpose,
            }),
          ),
        );
      }
    }
    return box;
  });
  if (!rows.length) nodes.push(el("p", "本会话暂无此类记录。"));
  if (rows.length > socialLimit)
    nodes.push(
      button("显示更多", () => {
        socialLimit += 25;
        renderSocial(room);
      }),
    );
  replace("social-list", ...nodes);
}
async function loadSocial(room) {
  const data = await api(socialPath(room));
  if (store.room !== room || !$("social-dialog").open) return;
  socialData = data;
  $("social-mode").value = data.mode;
  renderSocial(room);
}
async function socialAction(room, action, body) {
  try {
    await api(socialPath(room) + "/" + action, "POST", body);
    if (store.room === room) {
      await loadSocial(room);
      $("social-notice").textContent = "已保存。";
    }
  } catch (e) {
    $("social-notice").textContent = e.message;
    await loadSocial(room);
  }
}
$("social-open").onclick = async () => {
  $("social-dialog").showModal();
  $("social-kind").value = "knowledge";
  $("social-notice").textContent = "";
  socialLimit = 25;
  try {
    await loadSocial(store.room);
  } catch (e) {
    $("social-notice").textContent = e.message;
  }
};
$("social-dialog").addEventListener("close", () => {
  socialData = null;
  replace("social-list");
});
$("social-kind").onchange = () => {
  socialLimit = 25;
  if (socialData) renderSocial(store.room);
};
$("social-mode").onchange = (e) =>
  socialAction(store.room, "mode", { mode: e.target.value });
