"use strict";

(() => {
  const dialog = $("archive-review-dialog");
  const names = {
    pending_review: "待核实",
    verified: "已核实",
    revoked: "已撤销",
  };
  let roomId = null,
    offset = 0,
    sequence = 0;
  let rowToFocus = null;
  const active = (n) =>
    dialog.open &&
    store.room === roomId &&
    n === sequence &&
    !$("workspace").hidden;
  const path = () =>
    "/api/rooms/" + encodeURIComponent(roomId) + "/archive-reviews";
  const setStatus = (s) => {
    $("archive-review-status").textContent = s;
  };
  const time = (ms) => new Date(ms).toLocaleString("zh-CN", { hour12: false });
  function reset() {
    sequence++;
    roomId = null;
    offset = 0;
    rowToFocus = null;
    replace("archive-review-list");
    replace("archive-review-pages");
    replace("archive-review-item");
    $("archive-review-index").hidden = false;
    $("archive-review-item").hidden = true;
    $("archive-review-filter").value = "pending_review";
    $("archive-review-room").textContent = "";
    setStatus("");
  }
  function recordName(v) {
    return "原记录 " + v.source_key;
  }
  async function showList(focus = false) {
    const n = ++sequence,
      filter = $("archive-review-filter").value;
    $("archive-review-title").textContent = store.continuity ? "收件记录" : "旧档核实";
    $("archive-review-index").hidden = false;
    $("archive-review-item").hidden = true;
    replace("archive-review-item");
    replace("archive-review-list");
    replace("archive-review-pages");
    setStatus("正在读取本会话的旧档目录…");
    try {
      const result = await api(
        path() +
          "?" +
          new URLSearchParams({ status: filter, offset: String(offset) }),
      );
      if (!active(n)) return;
      const rows = result.items.map((v) => {
        const b = button("", () => showItem(v.event), "archive-review-row");
        b.dataset.event = v.event;
        b.append(
          el("strong", recordName(v)),
          el(
            "span",
            [
              v.namespace,
              v.actor,
              v.source_time_ms == null ? null : time(v.source_time_ms),
            ]
              .filter(Boolean)
              .join(" · "),
            "meta",
          ),
        );
        return b;
      });
      if (!rows.length)
        rows.push(el("p", "本会话没有" + names[filter] + "的旧消息。", "hint"));
      replace("archive-review-list", ...rows);
      const pages = [];
      if (offset > 0)
        pages.push(
          button("上一页", () => {
            offset = Math.max(0, offset - 25);
            showList(true);
          }),
        );
      if (result.has_more)
        pages.push(
          button("下一页", () => {
            offset += result.items.length;
            showList(true);
          }),
        );
      replace("archive-review-pages", ...pages);
      setStatus(
        result.items.length
          ? "显示第 " +
              (offset + 1) +
              " 至 " +
              (offset + result.items.length) +
              " 条"
          : "",
      );
      if (focus) {
        const previous = rows.find((b) => b.dataset.event === rowToFocus);
        (previous || $("archive-review-filter")).focus();
      }
    } catch (e) {
      if (active(n)) setStatus(e.message);
    }
  }
  function showHistory(history) {
    const group = el("details");
    group.append(el("summary", "核实记录 · " + history.length));
    for (const h of [...history].reverse()) {
      const row = el("div", undefined, "evidence");
      row.append(
        el(
          "strong",
          (h.action === "verify" ? "核实收件" : "撤销核实") +
            " · " +
            h.operator,
        ),
        el("p", h.reason, "detail-text"),
        el("p", time(h.at) + " · v" + h.version, "meta"),
        el("small", h.receipt, "archive-ref"),
      );
      group.append(row);
    }
    return group;
  }
  function showSource(source) {
    const d = el("details");
    d.append(el("summary", "查看旧档来源"));
    const info = el("dl", undefined, "archive-origin");
    for (const [label, value] of [
      ["来源实例", source.namespace],
      ["原记录 ID", source.key],
      ["原发送者", source.actor],
      ["原始时间", source.at == null ? null : time(source.at)],
      ["来源文件 SHA-256", source.sha256.join(", ")],
    ])
      if (value) info.append(el("dt", label), el("dd", value));
    d.append(info);
    if (source.original && Object.keys(source.original).length)
      d.append(
        el("pre", JSON.stringify(source.original, null, 2), "archive-metadata"),
      );
    return d;
  }
  async function showItem(event) {
    const n = ++sequence;
    rowToFocus = event;
    $("archive-review-index").hidden = true;
    $("archive-review-item").hidden = false;
    $("archive-review-title").textContent = store.continuity ? "旧消息原文" : "检查旧消息";
    $("archive-review-title").focus();
    replace("archive-review-item");
    setStatus("正在读取原文与来源…");
    try {
      const x = await api(path() + "/item?" + new URLSearchParams({ event }));
      if (!active(n)) return;
      const r = x.review,
        verified = r.status === "verified",
        action = verified ? "revoke" : "verify";
      const head = el("div", undefined, "archive-heading");
      head.append(
        el("strong", recordName(r)),
        el("span", names[r.status], "kind"),
      );
      const raw = el("blockquote", x.source.text, "archive-text");
      if (store.continuity) {
        replace("archive-review-item", head, raw, showSource(x.source),
          ...(x.history.length ? [showHistory(x.history)] : []),
          button("返回列表", () => showList(true)));
        setStatus(verified ? "原档已核实收件。" : r.status === "pending_review"
          ? "原档的收件经过仍待核实。" : "原档的收件核实已撤销。");
        return;
      }
      const form = el("form", undefined, "fields");
      const label = el("label", verified ? "撤销原因" : "核实依据");
      const reason = el("textarea");
      reason.rows = 2;
      reason.maxLength = 500;
      reason.required = true;
      reason.placeholder = verified
        ? "说明为何撤回这次收件核实"
        : "说明如何确认原机器人收到这条消息";
      label.append(reason);
      const help = el(
        "p",
        verified
          ? "撤销会停止在回答中使用这条旧消息，原件与核实记录仍可在这里查阅。"
          : "核实只确认旧机器人收到了这条消息。它的内容会以有出处的说法进入本会话。",
        "meta",
      );
      const controls = el("div", undefined, "intake-actions");
      const submit = el(
        "button",
        verified ? "撤销核实并停止引用" : "核实收件并允许引用",
        "primary",
      );
      submit.type = "submit";
      controls.append(
        button("返回列表", () => showList(true)),
        submit,
      );
      form.append(label, help, controls);
      form.onsubmit = async (e) => {
        e.preventDefault();
        if (!active(n) || submit.disabled) return;
        if (!reason.value.trim()) {
          setStatus("请填写核实依据或撤销原因。");
          reason.focus();
          return;
        }
        submit.disabled = true;
        try {
          const saved = await api(path() + "/item", "POST", {
            event: r.event,
            version: r.version,
            action,
            reason: reason.value.trim(),
            ticket: x.ticket,
          });
          if (!active(n)) return;
          $("archive-review-title").textContent = verified
            ? "已撤销核实"
            : "已核实收件";
          $("archive-review-title").focus();
          const done = el("div", undefined, "intake-actions");
          done.append(
            button("返回列表", () => showList(true)),
            button("查看本会话资料", async () => {
              dialog.close();
              $("kind").value = "";
              $("search").value = "";
              navigate("library");
              await reload();
            }),
          );
          replace(
            "archive-review-item",
            el(
              "p",
              verified
                ? "原文已退出本会话的回答依据。"
                : x.source.original?.received_at
                  ? "本会话可以引用这条旧档。管理员核实时间与旧平台所记时间分别保留。"
                  : "本会话可以引用这条旧档。已记录管理员核实时间，旧平台的收件时间仍未知。",
            ),
            showHistory(saved.history),
            done,
          );
          setStatus("");
          await reload();
        } catch (error) {
          if (active(n)) {
            setStatus(error.message);
            controls.replaceChildren(
              button("重新查看当前记录", () => showItem(event)),
              button("返回列表", () => showList(true)),
            );
          }
        }
      };
      replace(
        "archive-review-item",
        head,
        raw,
        showSource(x.source),
        ...(x.history.length ? [showHistory(x.history)] : []),
        form,
      );
      setStatus("");
    } catch (e) {
      if (active(n)) {
        setStatus(e.message);
        replace(
          "archive-review-item",
          button("返回列表", () => showList(true)),
        );
      }
    }
  }
  $("archive-review-open").onclick = () => {
    if (store.research) return;
    const room = store.rooms.find((r) => r.id === store.room);
    if (!room) return;
    reset();
    roomId = room.id;
    $("archive-review-room").textContent = roomLabel(room);
    dialog.showModal();
    showList();
  };
  $("archive-review-filter").onchange = () => {
    offset = 0;
    rowToFocus = null;
    showList();
  };
  dialog.addEventListener("close", reset);
})();
