"use strict";

const icons = {
  logo: '<path fill="currentColor" stroke="none" d="M5 4h14a3 3 0 0 1 3 3v8a3 3 0 0 1-3 3H11l-5 4v-4H5a3 3 0 0 1-3-3V7a3 3 0 0 1 3-3Z"/><path stroke="#775bf2" stroke-width="2.1" d="M7 11h.1m4.9 0h.1m4.9 0h.1"/>',
  chat: '<path d="M19 17.4a3 3 0 0 0 3-3V6a3 3 0 0 0-3-3H5a3 3 0 0 0-3 3v8.4a3 3 0 0 0 3 3h1V22l6-4.6Z"/><path d="M7 10h.1m4.9 0h.1m4.9 0h.1"/>',
  settings: '<circle cx="12" cy="12" r="3"/><path d="m10 2 4 0 .8 2.6 2 .9 2.5-1.1 2.3 2.3-1.1 2.5.9 2L24 12l-2.6.8-.9 2 1.1 2.5-2.3 2.3-2.5-1.1-2 .9L14 22h-4l-.8-2.6-2-.9-2.5 1.1-2.3-2.3 1.1-2.5-.9-2L0 12l2.6-.8.9-2-1.1-2.5 2.3-2.3 2.5 1.1 2-.9Z" transform="translate(1 1) scale(.92)"/>',
  search: '<circle cx="10.5" cy="10.5" r="6"/><path d="m15 15 4.5 4.5"/>',
  plus: '<path d="M12 5v14M5 12h14"/>',
  monitor: '<rect x="3" y="4" width="18" height="13" rx="2"/><path d="M8 21h8m-4-4v4"/>',
  devices: '<path d="M11 16H4a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2h12a2 2 0 0 1 2 2v2M5 20h6m-2-4v4"/><rect x="14" y="10" width="8" height="11" rx="1.6"/><path d="M17 18h2"/>',
  network: '<rect x="9" y="2.5" width="6" height="5" rx="1"/><rect x="2" y="16.5" width="6" height="5" rx="1"/><rect x="16" y="16.5" width="6" height="5" rx="1"/><path d="M12 7.5V12m-7 4.5V12h14v4.5"/>',
  copy: '<rect x="8" y="8" width="12" height="12" rx="2"/><path d="M16 8V6a2 2 0 0 0-2-2H6a2 2 0 0 0-2 2v8a2 2 0 0 0 2 2h2"/>',
  refresh: '<path d="M20 11a8 8 0 1 0-2.1 6.1M20 4v7h-7"/>',
  link: '<path d="M10 13.5a4 4 0 0 0 5.6.1l3.3-3.3a4 4 0 0 0-5.7-5.7L11 6.8m2.9 3.7a4 4 0 0 0-5.6-.1L5 13.7a4 4 0 0 0 5.7 5.7l2.2-2.2"/>',
  shield: '<path d="m12 22 3-1.8c3.3-2 5-4.7 5-8.2V6l-8-4-8 4v6c0 3.5 1.7 6.2 5 8.2Z"/><path d="m9 12 2 2 4-4"/>',
  minus: '<path d="M5 12h14"/>',
  maximize: '<rect x="5" y="5" width="14" height="14" rx="1.2"/>',
  restore: '<path d="M8 7V5h11v11h-2"/><rect x="5" y="8" width="11" height="11" rx="1"/>',
  close: '<path d="m6 6 12 12M18 6 6 18"/>',
  paperclip: '<path d="m8 13.5 6.3-6.3a2.5 2.5 0 0 1 3.6 3.5l-8.2 8.2a4 4 0 0 1-5.7-5.7L13 4.3a5.5 5.5 0 0 1 7.8 7.8L12 21"/>',
  smile: '<circle cx="12" cy="12" r="9"/><path d="M8.5 14a4.1 4.1 0 0 0 7 0M8.5 9.5h.1m6.9 0h.1"/>',
  send: '<path d="m3 4 18 8-18 8 3-8Z"/><path d="M6 12h7"/>',
  info: '<circle cx="12" cy="12" r="9"/><path d="M12 11v5m0-8h.01"/>',
  back: '<path d="m14 6-6 6 6 6"/>',
  check: '<path d="m4 12 4 4 7-8m-3 7 1 1 7-8"/>',
  file: '<path d="M13 3H6a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V10Zm0 0v7h7M8 16h8"/>',
  image: '<rect x="3" y="3" width="18" height="18" rx="2"/><circle cx="8.5" cy="8.5" r="1.5"/><path d="m3 17 4-4 4 3 5-6 5 5"/>',
  download: '<path d="M12 3v12m-4-4 4 4 4-4M4 16v4h16v-4"/>',
  upload: '<path d="M12 16V4m-4 4 4-4 4 4M4 16v4h16v-4"/>',
  list: '<path d="M8 6h12M8 12h12M8 18h12M4 6h.1M4 12h.1M4 18h.1"/>'
};

const $ = id => document.getElementById(id);
const tauri = window.__TAURI__;
const invoke = (command, args) => tauri.core.invoke(command, args);
const state = {
  snapshot: null, polling: false, view: null, onlineOnly: false, drafts: new Map(),
  previews: new Map(), previewSeq: null, menuSelection: "", menuMessage: "",
  portraits: new Map(), avatarBusy: false, accent: null, chatBackground: null
};
const platforms = { linux: "Linux", macos: "macOS", windows: "Windows", other: "其他系统" };
const imagePattern = /\.(png|jpe?g|gif|webp)$/i;
const dayFormat = new Intl.DateTimeFormat("zh-CN", { year: "numeric", month: "short", day: "numeric" });
const timeFormat = new Intl.DateTimeFormat("zh-CN", { hour: "2-digit", minute: "2-digit", hourCycle: "h23" });
let toastTimer;
let maximized = false;

function node(tag, className, content) {
  const element = document.createElement(tag);
  if (className) element.className = className;
  if (content != null) element.textContent = content;
  return element;
}

function setIcon(element, name) {
  element.innerHTML = `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${icons[name]}</svg>`;
}

function icon(name, className) {
  const element = node("span", className);
  element.dataset.icon = name;
  setIcon(element, name);
  return element;
}

function action(name, label, handler) {
  const button = node("button", "icon-button");
  button.type = "button";
  button.title = label;
  button.setAttribute("aria-label", label);
  button.append(icon(name));
  button.addEventListener("click", handler);
  return button;
}

function id() {
  const bytes = crypto.getRandomValues(new Uint8Array(16));
  bytes[6] = (bytes[6] & 0x0f) | 0x40;
  bytes[8] = (bytes[8] & 0x3f) | 0x80;
  const hex = [...bytes].map(value => value.toString(16).padStart(2, "0")).join("");
  return `${hex.slice(0, 8)}-${hex.slice(8, 12)}-${hex.slice(12, 16)}-${hex.slice(16, 20)}-${hex.slice(20)}`;
}

function initial(name) { return Array.from(name)[0]?.toUpperCase() ?? "·"; }
function deviceId(device) { return device.deviceName ?? device.name; }
function contactTitle(device) { return device.remark || deviceId(device); }
function badgeText(count) { return count > 99 ? "99+" : String(count); }
function contactById(peer) { return state.snapshot?.contacts.find(contact => contact.id === peer); }
function currentContact() { return contactById(state.view?.peer); }
function activeDraft() { return state.view && state.drafts.get(state.view.peer); }
function nearBottom() {
  const history = $("message-history");
  return history.scrollHeight - history.scrollTop - history.clientHeight < 75;
}
function scrollBottom() { $("message-history").scrollTop = $("message-history").scrollHeight; }

function toast(text) {
  clearTimeout(toastTimer);
  const element = $("toast");
  element.textContent = text;
  element.hidden = false;
  toastTimer = setTimeout(() => { element.hidden = true; }, 3100);
}

async function clipboard(text, feedback) {
  try {
    await invoke("plugin:clipboard-manager|write_text", { text });
    if (feedback) toast(feedback);
    return true;
  } catch (error) {
    toast(`复制失败：${error}`);
    return false;
  }
}

function avatar(element, device) {
  const tone = parseInt(device.id.slice(0, 2), 16) % 4;
  const key = device.avatarId ? `${device.id}/${device.avatarId}` : "";
  element.classList.remove("tone-0", "tone-1", "tone-2", "tone-3");
  element.classList.add("avatar", `tone-${tone}`);
  element.replaceChildren(initial(contactTitle(device)));
  element.dataset.portrait = key;
  if (device.address) element.append(node("i", "status-dot"));
  if (!key) return;

  if (!state.portraits.has(key)) {
    const load = invoke("avatar_image", { peer: device.id, version: device.avatarId }).catch(() => null);
    state.portraits.set(key, load);
    void load.then(data => {
      if (!data) {
        setTimeout(() => {
          if (state.portraits.get(key) === load) state.portraits.delete(key);
        }, 2500);
      } else if (state.portraits.size > 128) {
        state.portraits.delete(state.portraits.keys().next().value);
      }
    });
  }
  void state.portraits.get(key).then(data => {
    if (!data || !element.isConnected || element.dataset.portrait !== key || element.querySelector("img")) return;
    const image = node("img", "avatar-image");
    image.alt = "";
    image.src = data;
    element.prepend(image);
  });
}

function renderContacts() {
  const contacts = state.snapshot?.contacts ?? [];
  const query = $("contact-search").value.trim().toLocaleLowerCase();
  const online = contacts.filter(contact => contact.address).length;
  const unread = contacts.reduce((total, contact) => total + contact.unread, 0);
  $("unread-count").hidden = !unread;
  $("unread-count").textContent = badgeText(unread);
  $("go-chats").setAttribute("aria-label", unread ? `聊天，${unread} 条未读` : "聊天");
  $("online-filter-count").textContent = online;
  $("sidebar-subtitle").textContent = online ? `${online} 台设备在线` : "局域网联系人";
  $("show-all").classList.toggle("active", !state.onlineOnly);
  $("show-online").classList.toggle("active", state.onlineOnly);
  $("show-all").setAttribute("aria-pressed", String(!state.onlineOnly));
  $("show-online").setAttribute("aria-pressed", String(state.onlineOnly));
  const listed = contacts.filter(contact => (!state.onlineOnly || contact.address) &&
    (!query || `${contactTitle(contact)} ${deviceId(contact)} ${contact.name} ${platforms[contact.platform]} ${contact.address ?? ""}`.toLocaleLowerCase().includes(query)));
  const previousFocus = document.activeElement?.dataset.peer;
  const nodes = listed.map(contact => {
    const button = node("button", "contact");
    button.type = "button";
    button.dataset.peer = contact.id;
    if (state.view?.peer === contact.id) {
      button.classList.add("active");
      button.setAttribute("aria-current", "true");
    }
    const picture = node("span");
    avatar(picture, contact);
    const details = node("span", "contact-copy");
    const top = node("span", "contact-top");
    top.append(node("strong", "contact-name", contactTitle(contact)));
    if (contact.lastAt) top.append(node("span", "contact-time", timeFormat.format(contact.lastAt)));
    const bottom = node("span", "contact-bottom");
    const description = contact.lastPreview ?? `${platforms[contact.platform]} · ${contact.address ? "在线" : "离线"}`;
    const detail = node("span", "contact-detail", contact.remark ? `${deviceId(contact)} · ${description}` : description);
    detail.title = detail.textContent;
    bottom.append(detail);
    if (contact.unread) bottom.append(node("span", "unread", badgeText(contact.unread)));
    details.append(top, bottom);
    button.append(picture, details);
    button.addEventListener("click", () => openChat(contact.id));
    return button;
  });
  $("contacts").replaceChildren(...nodes);
  if (previousFocus) nodes.find(button => button.dataset.peer === previousFocus)?.focus({ preventScroll: true });
  $("contact-empty").hidden = listed.length > 0;
  $("contact-empty").querySelector("strong").textContent = query ? "没有匹配的联系人" : state.onlineOnly ? "暂无在线设备" : "暂无联系人";
  $("contact-empty").lastElementChild.hidden = !query;
  $("contact-empty").lastElementChild.textContent = "试试备注、设备名或 IP 地址";
  $("welcome-title").textContent = online ? "选择联系人开始聊天" : "在局域网中寻找设备";
  if (online) {
    $("welcome-description").textContent = "点击左侧的在线设备，发送消息、图片或文件。";
  } else {
    const lineBreak = node("br", "wide-only");
    $("welcome-description").replaceChildren("在同一局域网的另一台电脑上打开邻讯，", lineBreak, " 它就会自动出现在左侧的联系人列表里。");
  }
}

function renderLocal(snapshot) {
  document.documentElement.dataset.platform = snapshot.device.platform;
  const address = snapshot.addresses[0];
  avatar($("own-avatar"), snapshot.device);
  $("own-avatar").title = `本机资料 · ${deviceId(snapshot.device)}`;
  $("own-name").textContent = deviceId(snapshot.device);
  $("own-name").title = deviceId(snapshot.device);
  $("own-address").textContent = address ?? "未检测到局域网地址";
  $("copy-address").disabled = !address;
  const warning = Boolean(snapshot.discoveryStatus);
  const label = $("discovery-label");
  label.replaceChildren(node("i", warning ? "status-dot warning" : "status-dot"), warning ? "自动发现暂不可用" : "自动发现已开启");
  label.title = snapshot.discoveryStatus ?? "";
  $("radar-dot").classList.toggle("warning", warning);
  $("radar-status-pill").hidden = !warning;
  if (snapshot.device.platform === "macos") $("search-shortcut").textContent = "⌘ K";
  if ($("settings").open) renderSettings();
}

async function poll() {
  if (state.polling) return;
  state.polling = true;
  try {
    const updated = await invoke("overview", { revision: state.snapshot?.revision ?? null });
    if (updated) {
      state.snapshot = updated;
      renderLocal(updated);
      renderContacts();
    }
    if (state.view) {
      if (updated) renderChatHeader();
      if (!state.view.initialized || (currentContact()?.lastSeq ?? 0) > state.view.lastSeq) {
        await syncChat(state.view);
      }
      markReadIfVisible();
    }
  } catch (error) {
    if (!state.snapshot) {
      $("discovery-label").textContent = "无法读取本机连接状态";
      $("discovery-label").title = String(error);
    }
  } finally {
    state.polling = false;
  }
}

function openChat(peer) {
  if (state.view?.peer === peer) {
    $("draft").focus();
    return;
  }
  const device = contactById(peer);
  if (!device) return;
  if (!state.drafts.has(peer)) state.drafts.set(peer, { text: "", textId: null, files: [], sending: false });
  state.view = { peer, device, messages: [], lastSeq: 0, marked: 0, initialized: false, pending: false, motion: new Map() };
  $("workspace").classList.add("open-chat");
  $("welcome").hidden = true;
  $("chat").hidden = false;
  previewImages.disconnect();
  $("messages").replaceChildren();
  $("chat-empty").hidden = false;
  $("older-wrap").hidden = true;
  $("draft").value = activeDraft().text;
  adjustComposer();
  renderChatHeader();
  renderContacts();
  renderQueue();
  closeEmoji();
  $("draft").focus({ preventScroll: true });
  syncChat(state.view).catch(error => toast(`无法读取聊天记录：${error}`));
}

function closeChat() {
  state.view = null;
  $("workspace").classList.remove("open-chat");
  $("chat").hidden = true;
  $("welcome").hidden = false;
  previewImages.disconnect();
  $("messages").replaceChildren();
  $("drop-target").hidden = true;
  closeEmoji();
  renderContacts();
}

function renderChatHeader() {
  const contact = currentContact();
  if (contact) state.view.device = contact;
  const device = state.view.device;
  avatar($("chat-avatar"), { ...device, address: contact?.address });
  $("chat-name").textContent = contactTitle(device);
  $("chat-status").replaceChildren(
    node("i", contact?.address ? "status-dot" : "status-dot offline"),
    `${contact?.address ? "在线" : "离线"} · ${platforms[device.platform]}${device.remark ? " · " + deviceId(device) : ""}`
  );
  refreshComposer();
  if ($("peer-info").open) renderPeerInfo();
}

async function syncChat(view) {
  if (view.pending) return;
  view.pending = true;
  try {
    const first = !view.initialized;
    const messages = await invoke("history", { peer: view.peer, before: null, after: first ? null : view.lastSeq });
    if (state.view !== view) return;
    if (first) {
      $("older-wrap").hidden = messages.length < 80;
      view.initialized = true;
    }
    const follow = first || nearBottom();
    const animations = appendMessages(view, messages);
    $("chat-empty").hidden = view.messages.length > 0;
    $("copy-chat").disabled = !view.messages.length;
    if (follow || animations.length) scrollBottom();
    for (const { bubble, origin } of animations) animateSentBubble(bubble, origin);
    markReadIfVisible();
  } finally {
    view.pending = false;
  }
}

function appendMessages(view, messages) {
  const fragment = document.createDocumentFragment();
  const animations = [];
  let previous = view.messages.at(-1);
  for (const message of messages) {
    const date = dayFormat.format(message.sentAt);
    if (!previous || dayFormat.format(previous.sentAt) !== date) {
      const separator = node("div", "day");
      separator.append(node("span", "", date));
      fragment.append(separator);
    }
    const row = messageRow(message);
    if (message.outgoing && view.motion.has(message.id)) {
      animations.push({ bubble: row.firstElementChild, origin: view.motion.get(message.id) });
      view.motion.delete(message.id);
    }
    fragment.append(row);
    previous = message;
  }
  view.messages.push(...messages);
  view.lastSeq = view.messages.at(-1)?.seq ?? 0;
  $("messages").append(fragment);
  return animations;
}

function animateSentBubble(bubble, origin) {
  if (document.hidden || matchMedia("(prefers-reduced-motion: reduce)").matches) return;
  const destination = bubble.getBoundingClientRect();
  const vertical = Math.max(0, Math.min(180, origin.top - destination.top));
  const horizontal = Math.max(-80, Math.min(80, origin.right - destination.right));
  bubble.animate([
    { transform: `translate(${horizontal}px, ${vertical}px) scale(.97)`, opacity: .45 },
    { transform: "translate(0, 0) scale(1)", opacity: 1 }
  ], { duration: 210, easing: "cubic-bezier(.18,.75,.28,1)" });
}

async function loadOlder() {
  const view = state.view;
  if (!view?.messages.length || view.pending) return;
  view.pending = true;
  $("older").disabled = true;
  try {
    const older = await invoke("history", { peer: view.peer, before: view.messages[0].seq, after: null });
    if (state.view !== view) return;
    const history = $("message-history");
    const previousHeight = history.scrollHeight;
    const previousTop = history.scrollTop;
    const messages = [...older, ...view.messages];
    view.messages = [];
    previewImages.disconnect();
    $("messages").replaceChildren();
    appendMessages(view, messages);
    $("older-wrap").hidden = older.length < 80;
    history.scrollTop = previousTop + history.scrollHeight - previousHeight;
  } catch (error) {
    toast(`无法读取更早消息：${error}`);
  } finally {
    view.pending = false;
    $("older").disabled = false;
  }
}

function markReadIfVisible() {
  const view = state.view;
  const contact = currentContact();
  if (!contact?.unread || !view || view.marked >= view.lastSeq || document.hidden || !document.hasFocus() || document.querySelector("dialog[open]") || !nearBottom()) return;
  const through = view.lastSeq;
  view.marked = through;
  invoke("mark_read", { peer: view.peer, through }).catch(() => {
    if (view.marked === through) view.marked = 0;
  });
}

function formatBytes(bytes) {
  if (bytes < 1024) return `${bytes} B`;
  const units = ["KB", "MB", "GB"];
  let size = bytes / 1024;
  let unit = 0;
  while (size >= 1024 && unit < units.length - 1) {
    size /= 1024;
    unit++;
  }
  return `${size.toFixed(size < 10 ? 1 : 0)} ${units[unit]}`;
}

function messageRow(message) {
  const row = node("div", `message-row${message.outgoing ? " outgoing" : ""}`);
  row.dataset.seq = message.seq;
  const bubble = node("div", "bubble");
  if (message.fileName !== null) {
    const isImage = imagePattern.test(message.fileName);
    const file = node("div", "file-card");
    const description = node("div", "file-description");
    const name = node("strong", "", message.fileName);
    name.title = message.fileName;
    description.append(name, node("span", "", formatBytes(message.fileSize)));
    file.append(icon(isImage ? "image" : "file", "file-symbol"), description, action("download", "另存附件", () => saveFile(message.seq)));
    bubble.append(file);
    if (isImage) {
      const thumbnail = node("button", "image-thumb");
      thumbnail.type = "button";
      thumbnail.hidden = true;
      thumbnail.title = "查看图片";
      thumbnail.setAttribute("aria-label", `查看图片 ${message.fileName}`);
      const image = node("img");
      image.alt = message.fileName;
      thumbnail.append(image);
      thumbnail.addEventListener("click", () => openImage(message));
      bubble.prepend(thumbnail);
      image.onload = () => {
        if (!thumbnail.isConnected) return;
        const follow = nearBottom();
        thumbnail.hidden = false;
        if (follow) scrollBottom();
      };
      previewImages.observe(row);
    }
  } else {
    bubble.append(node("p", "message-text", message.text));
  }
  const time = node("time", "message-time", timeFormat.format(message.sentAt));
  time.dateTime = new Date(message.sentAt).toISOString();
  if (message.outgoing) {
    const delivered = icon("check");
    delivered.setAttribute("aria-label", "对方已接收");
    delivered.title = "对方已接收";
    time.append(delivered);
  }
  bubble.append(time);
  row.append(bubble);
  return row;
}

const previewImages = new IntersectionObserver(entries => {
  for (const { target, isIntersecting } of entries) {
    if (!isIntersecting) continue;
    previewImages.unobserve(target);
    const seq = Number(target.dataset.seq);
    const image = target.querySelector(".image-thumb img");
    if (seq && image) preview(seq).then(data => { if (data && target.isConnected) image.src = data; });
  }
}, { root: $("message-history"), rootMargin: "180px 0px" });

function preview(seq) {
  if (!state.previews.has(seq)) {
    if (state.previews.size >= 16) state.previews.delete(state.previews.keys().next().value);
    state.previews.set(seq, invoke("image_preview", { seq }).catch(() => null));
  }
  return state.previews.get(seq);
}

async function openImage(message) {
  const data = await preview(message.seq);
  if (!data) return;
  state.previewSeq = message.seq;
  $("image-full").src = data;
  $("image-full").alt = message.fileName;
  $("image-title").textContent = message.fileName;
  $("image-dialog").showModal();
}

async function saveFile(seq) {
  try {
    if (await invoke("save_attachment", { seq })) toast("附件已保存");
  } catch (error) {
    toast(`无法保存附件：${error}`);
  }
}

function fileLabel(path) { return path.split(/[\\/]/).at(-1); }

function addFiles(paths, peer = state.view?.peer) {
  if (!peer || !paths.length) return;
  const draft = state.drafts.get(peer);
  if (!draft || draft.sending) return;
  for (const path of paths) {
    if (!draft.files.some(file => file.path === path)) draft.files.push({ path, id: id(), progress: null });
  }
  if (state.view?.peer === peer) {
    renderQueue();
    $("draft").focus({ preventScroll: true });
  }
}

function renderQueue() {
  const draft = activeDraft();
  const queue = $("attachment-queue");
  queue.hidden = !draft?.files.length;
  if (!draft) return;
  queue.replaceChildren(...draft.files.map(file => {
    const item = node("div", "queue-item");
    item.dataset.file = file.id;
    item.append(icon(imagePattern.test(file.path) ? "image" : "file"), node("span", "", fileLabel(file.path)));
    const progress = node("progress");
    progress.max = 100;
    progress.setAttribute("aria-label", "文件传输进度");
    progress.hidden = file.progress === null;
    if (!progress.hidden) progress.value = file.progress;
    item.append(progress);
    const remove = action("close", "移除附件", () => {
      draft.files = draft.files.filter(entry => entry !== file);
      renderQueue();
    });
    remove.disabled = draft.sending;
    item.append(remove);
    return item;
  }));
  refreshComposer();
}

function refreshComposer() {
  const draft = activeDraft();
  if (!draft) return;
  const online = Boolean(currentContact()?.address);
  $("send").disabled = !online || draft.sending || (!draft.text.trim() && !draft.files.length);
  $("attach").disabled = draft.sending;
  $("draft").readOnly = draft.sending;
  $("emoji-toggle").disabled = draft.sending;
  $("compose-hint").firstElementChild.textContent = draft.sending ? "正在发送…" :
    online ? "Enter 发送 · Shift + Enter 换行" : "对方离线 · 仍可编辑草稿";
}

function adjustComposer() {
  const input = $("draft");
  input.style.height = "auto";
  input.style.height = `${Math.min(160, input.scrollHeight + 2)}px`;
}

async function send() {
  if ($("send").disabled || !currentContact()) return;
  closeEmoji();
  const view = state.view;
  const peer = view.peer;
  const draft = activeDraft();
  draft.sending = true;
  renderQueue();
  try {
    if (draft.text.trim()) {
      draft.textId ??= id();
      view.motion.set(draft.textId, $("draft").getBoundingClientRect());
      await invoke("send_text", { peer, id: draft.textId, text: draft.text });
      draft.text = "";
      draft.textId = null;
      if (state.view?.peer === peer) {
        $("draft").value = "";
        adjustComposer();
      }
      void poll();
    }
    for (const file of [...draft.files]) {
      const progress = new tauri.core.Channel();
      progress.onmessage = ({ done, total }) => {
        file.progress = total ? (done / total) * 100 : 100;
        if (state.view?.peer !== peer) return;
        const bar = $("attachment-queue").querySelector(`[data-file="${file.id}"] progress`);
        if (bar) {
          bar.hidden = false;
          bar.value = file.progress;
        }
      };
      await invoke("send_attachment", { peer, id: file.id, path: file.path, progress });
      draft.files = draft.files.filter(item => item !== file);
      if (state.view?.peer === peer) renderQueue();
      void poll();
    }
  } catch (error) {
    view.motion.delete(draft.textId);
    for (const file of draft.files) file.progress = null;
    toast(String(error));
  } finally {
    draft.sending = false;
    if (state.view?.peer === peer) {
      renderQueue();
      $("draft").focus({ preventScroll: true });
    }
  }
}

function addressButton(address) {
  const button = node("button", "", address);
  button.type = "button";
  button.title = "复制连接地址";
  button.append(icon("copy"));
  button.addEventListener("click", async () => {
    if (!(await clipboard(address))) return;
    const content = button.firstChild;
    content.textContent = "已复制";
    setTimeout(() => { content.textContent = address; }, 1000);
  });
  return button;
}

function renderSettings() {
  const device = state.snapshot?.device;
  $("setting-name").textContent = device ? deviceId(device) : "—";
  $("setting-user").textContent = device ? `系统用户 · ${device.name}` : "";
  $("avatar-choose").disabled = state.avatarBusy || !device;
  $("avatar-clear").disabled = state.avatarBusy;
  $("avatar-clear").hidden = !device?.avatarId;
  if (device) avatar($("profile-avatar"), device);
  const addresses = state.snapshot?.addresses;
  $("setting-addresses").replaceChildren(...(addresses?.length ? addresses.map(addressButton) : ["未检测到局域网地址"]));
}

function openSettings() {
  $("avatar-error").hidden = true;
  renderSettings();
  $("settings").showModal();
}

async function editAvatar(command) {
  if (state.avatarBusy) return;
  state.avatarBusy = true;
  $("avatar-error").hidden = true;
  renderSettings();
  try {
    await invoke(command);
    await poll();
  } catch (error) {
    $("avatar-error").textContent = `无法更新头像：${error}`;
    $("avatar-error").hidden = false;
  } finally {
    state.avatarBusy = false;
    renderSettings();
  }
}

function renderPeerInfo() {
  const peer = state.view.device;
  const online = currentContact()?.address;
  $("info-name").textContent = contactTitle(peer);
  $("info-id").textContent = deviceId(peer);
  $("info-user").textContent = peer.name;
  $("info-platform").textContent = platforms[peer.platform];
  $("info-status").textContent = online ? "在线" : "离线";
  $("info-address").replaceChildren(online ? addressButton(online) : "—");
}

function openPeerInfo() {
  $("peer-remark").value = state.view.device.remark ?? "";
  $("remark-error").hidden = true;
  renderPeerInfo();
  $("peer-info").showModal();
}

async function saveRemark(event) {
  event.preventDefault();
  const button = $("remark-save");
  const view = state.view;
  const remark = $("peer-remark").value.trim();
  button.disabled = true;
  $("remark-error").hidden = true;
  try {
    await invoke("set_remark", { peer: view.peer, remark });
    view.device = { ...view.device, remark };
    $("peer-info").close();
    await poll();
  } catch (error) {
    $("remark-error").textContent = `无法保存备注：${error}`;
    $("remark-error").hidden = false;
  } finally {
    button.disabled = false;
  }
}

function openManual() {
  $("connection-error").hidden = true;
  $("manual").showModal();
  $("peer-address").focus();
}

async function copyWholeChat() {
  const peer = state.view?.peer;
  if (!peer) return;
  try {
    const text = await invoke("transcript", { peer });
    if (text) await clipboard(text, "已复制整个对话");
  } catch (error) {
    toast(`复制失败：${error}`);
  }
}

function closeEmoji() {
  $("emoji-picker").hidden = true;
  $("emoji-toggle").setAttribute("aria-expanded", "false");
}

function savedColor(key) {
  const color = localStorage.getItem(key);
  return /^#[0-9a-f]{6}$/i.test(color) ? color.toLowerCase() : null;
}

function contrastInk(color) {
  const rgb = color.slice(1).match(/../g).map(channel => parseInt(channel, 16) / 255);
  const [r, g, b] = rgb.map(value => value <= .04045 ? value / 12.92 : ((value + .055) / 1.055) ** 2.4);
  return r * .2126 + g * .7152 + b * .0722 > .179 ? "#000000" : "#ffffff";
}

function setTheme(preference) {
  const dark = preference === "dark" || (preference === "system" && matchMedia("(prefers-color-scheme: dark)").matches);
  const root = document.documentElement;
  root.dataset.theme = dark ? "dark" : "light";
  root.style.colorScheme = root.dataset.theme;
  root.toggleAttribute("data-custom-accent", Boolean(state.accent));
  const accent = state.accent ?? (dark ? "#7759ed" : "#6247d7");
  const background = state.chatBackground ?? (dark ? "#191624" : "#f7f7fb");
  root.style.setProperty("--picked-accent", accent);
  root.style.setProperty("--picked-accent-ink", contrastInk(accent));
  if (state.chatBackground) {
    root.style.setProperty("--chat-background", background);
    root.style.setProperty("--chat-foreground", contrastInk(background));
  } else {
    root.style.removeProperty("--chat-background");
    root.style.removeProperty("--chat-foreground");
  }
  $("accent-color").value = accent;
  $("accent-value").textContent = accent.toUpperCase();
  $("background-color").value = background;
  $("background-value").textContent = background.toUpperCase();
  $("reset-colors").disabled = !state.accent && !state.chatBackground;
}

function setupAppearance() {
  $("theme").value = localStorage.getItem("appearance") ?? "light";
  state.accent = savedColor("accent");
  state.chatBackground = savedColor("chatBackground");
  const apply = () => setTheme($("theme").value);
  $("theme").addEventListener("change", () => {
    localStorage.setItem("appearance", $("theme").value);
    apply();
  });
  for (const [field, key] of [["accent-color", "accent"], ["background-color", "chatBackground"]]) {
    const input = $(field);
    input.addEventListener("input", () => {
      state[key] = input.value;
      localStorage.setItem(key, input.value);
      apply();
    });
  }
  $("reset-colors").addEventListener("click", () => {
    for (const key of ["accent", "chatBackground"]) {
      localStorage.removeItem(key);
      state[key] = null;
    }
    apply();
  });
  matchMedia("(prefers-color-scheme: dark)").addEventListener("change", apply);
  apply();
}

function windowError(error) { toast(`窗口操作失败：${error}`); }

function setupWindow() {
  const windowHandle = tauri.window.getCurrentWindow();
  async function updateWindowIcon() {
    maximized = await windowHandle.isMaximized();
    $("desktop").classList.toggle("maximized", maximized);
    const button = $("maximize");
    setIcon(button, maximized ? "restore" : "maximize");
    button.title = maximized ? "还原窗口" : "最大化";
    button.setAttribute("aria-label", button.title);
  }
  $("minimize").addEventListener("click", () => windowHandle.minimize().catch(windowError));
  $("maximize").addEventListener("click", () => windowHandle.toggleMaximize().then(updateWindowIcon).catch(windowError));
  $("close").addEventListener("click", () => windowHandle.close().catch(windowError));
  $("titlebar").addEventListener("mousedown", event => {
    if (event.button !== 0 || event.target.closest("button")) return;
    if (event.detail === 2) windowHandle.toggleMaximize().then(updateWindowIcon).catch(windowError);
    else windowHandle.startDragging().catch(windowError);
  });
  for (const handle of document.querySelectorAll("[data-resize]")) {
    handle.addEventListener("mousedown", event => {
      if (event.button === 0 && !maximized) windowHandle.startResizeDragging(handle.dataset.resize).catch(windowError);
    });
  }
  let resizeTimer;
  window.addEventListener("resize", () => {
    clearTimeout(resizeTimer);
    resizeTimer = setTimeout(() => updateWindowIcon().catch(windowError), 90);
  });
  updateWindowIcon().catch(windowError);
}

function setup() {
  document.querySelectorAll("[data-icon]").forEach(element => setIcon(element, element.dataset.icon));
  setupAppearance();
  if (!tauri) {
    $("discovery-label").textContent = "请在邻讯桌面应用中打开";
    return;
  }
  setupWindow();
  $("contact-search").addEventListener("input", renderContacts);
  $("show-online").addEventListener("click", () => { state.onlineOnly = true; renderContacts(); });
  $("show-all").addEventListener("click", () => { state.onlineOnly = false; renderContacts(); });
  $("go-chats").addEventListener("click", closeChat);
  $("back").addEventListener("click", closeChat);
  $("copy-address").addEventListener("click", () => clipboard(state.snapshot.addresses[0], "已复制本机连接地址"));
  $("settings-open").addEventListener("click", openSettings);
  $("own-avatar").addEventListener("click", openSettings);
  $("avatar-choose").addEventListener("click", () => editAvatar("choose_avatar"));
  $("avatar-clear").addEventListener("click", () => editAvatar("clear_avatar"));
  $("chat-info").addEventListener("click", openPeerInfo);
  $("remark-form").addEventListener("submit", saveRemark);
  $("add-peer").addEventListener("click", openManual);
  $("manual-open").addEventListener("click", openManual);
  $("older").addEventListener("click", loadOlder);
  $("copy-chat").addEventListener("click", copyWholeChat);
  $("image-save").addEventListener("click", () => {
    $("image-dialog").close();
    saveFile(state.previewSeq);
  });
  document.querySelectorAll(".dismiss").forEach(button => button.addEventListener("click", () => button.closest("dialog").close()));
  $("refresh").addEventListener("click", async () => {
    const button = $("refresh");
    button.classList.add("refreshing");
    button.disabled = true;
    try {
      await invoke("refresh");
      setTimeout(poll, 650);
    } catch (error) {
      toast(`自动发现请求失败：${error}`);
    } finally {
      setTimeout(() => { button.classList.remove("refreshing"); button.disabled = false; }, 850);
    }
  });
  $("connect-form").addEventListener("submit", async event => {
    event.preventDefault();
    const button = $("connect");
    const errorLabel = $("connection-error");
    errorLabel.hidden = true;
    button.disabled = true;
    button.textContent = "正在连接…";
    try {
      await invoke("connect_address", { address: $("peer-address").value });
      $("manual").close();
      $("peer-address").value = "";
      toast("已连接设备");
      void poll();
    } catch (error) {
      errorLabel.textContent = String(error);
      errorLabel.hidden = false;
    } finally {
      button.disabled = false;
      button.textContent = "连接设备";
    }
  });
  $("attach").addEventListener("click", async () => {
    const peer = state.view?.peer;
    try {
      addFiles(await invoke("pick_attachments"), peer);
    } catch (error) {
      toast(`无法选择附件：${error}`);
    }
  });
  const emojis = ["😀","😄","😂","🥰","😊","😎","🤔","😅","😭","🙃","👀","🎉","👍","👌","🙌","👏","🤝","🙏","💪","❤️","✨","🔥","🚀","✅","📎","💻","☕","🌙"];
  $("emoji-picker").append(...emojis.map(emoji => {
    const button = node("button", "", emoji);
    button.type = "button";
    button.addEventListener("click", () => {
      const input = $("draft");
      input.setRangeText(emoji, input.selectionStart, input.selectionEnd, "end");
      input.dispatchEvent(new Event("input"));
      closeEmoji();
      input.focus();
    });
    return button;
  }));
  $("emoji-toggle").addEventListener("click", () => {
    const picker = $("emoji-picker");
    picker.hidden = !picker.hidden;
    $("emoji-toggle").setAttribute("aria-expanded", String(!picker.hidden));
  });
  $("draft").addEventListener("input", () => {
    const draft = activeDraft();
    if (!draft) return;
    draft.text = $("draft").value;
    draft.textId = null;
    adjustComposer();
    refreshComposer();
  });
  $("draft").addEventListener("keydown", event => {
    if (event.key === "Enter" && !event.shiftKey && !event.isComposing && event.keyCode !== 229) {
      event.preventDefault();
      void send();
    }
  });
  $("send").addEventListener("click", send);
  $("message-history").addEventListener("scroll", markReadIfVisible, { passive: true });
  window.addEventListener("focus", markReadIfVisible);
  setupCopyMenu();
  tauri.webview.getCurrentWebview().onDragDropEvent(({ payload }) => {
    const chat = $("chat");
    if (chat.hidden) return;
    const hover = payload.type === "enter" || payload.type === "over";
    $("drop-target").hidden = !hover || Boolean(activeDraft()?.sending);
    if (payload.type === "drop") addFiles(payload.paths);
  }).catch(error => console.warn("文件拖拽不可用", error));
  void poll();
  setInterval(poll, 1000);
}

function setupCopyMenu() {
  const menu = $("copy-menu");
  const selectionInHistory = () => {
    const selection = getSelection();
    return selection?.anchorNode && selection?.focusNode &&
      $("messages").contains(selection.anchorNode) && $("messages").contains(selection.focusNode)
      ? selection.toString() : "";
  };
  $("message-history").addEventListener("contextmenu", event => {
    const message = state.view?.messages.find(item => item.seq === Number(event.target.closest(".message-row")?.dataset.seq));
    if (!state.view?.messages.length) return;
    event.preventDefault();
    state.menuSelection = selectionInHistory();
    state.menuMessage = message?.text ?? message?.fileName ?? "";
    $("copy-selection").hidden = !state.menuSelection;
    $("copy-message").hidden = !state.menuMessage;
    menu.hidden = false;
    menu.style.left = `${Math.min(event.clientX, innerWidth - menu.offsetWidth - 5)}px`;
    menu.style.top = `${Math.min(event.clientY, innerHeight - menu.offsetHeight - 5)}px`;
  });
  $("copy-selection").addEventListener("click", () => { menu.hidden = true; clipboard(state.menuSelection, "已复制"); });
  $("copy-message").addEventListener("click", () => { menu.hidden = true; clipboard(state.menuMessage, "已复制"); });
  $("copy-all-menu").addEventListener("click", () => { menu.hidden = true; void copyWholeChat(); });
  document.addEventListener("click", event => {
    if (!event.target.closest(".emoji-wrap")) closeEmoji();
    if (!event.target.closest("#copy-menu")) menu.hidden = true;
  });
  document.addEventListener("keydown", event => {
    if (event.key === "Escape") { closeEmoji(); menu.hidden = true; }
    if (!(event.ctrlKey || event.metaKey) || document.querySelector("dialog[open]")) return;
    if (event.key.toLowerCase() === "k") {
      event.preventDefault();
      if ($("contact-search").offsetParent === null) closeChat();
      $("contact-search").focus();
    }
    if (event.key.toLowerCase() === "c" && !event.target.closest?.("textarea, input")) {
      const text = selectionInHistory();
      if (text) { event.preventDefault(); void clipboard(text); }
    }
  });
}

setup();
