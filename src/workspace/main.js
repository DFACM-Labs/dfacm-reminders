"use strict";
// The document receives only data for its active page. Mutations return to Rust by stable ID.
const $ = (id) => document.getElementById(id);
const bridge = window.chrome.webview;
const send = (action, params = {}) => bridge.postMessage({ action, ...params });
const esc = (s) =>
  String(s ?? "").replace(
    /[&<>"']/g,
    (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c],
  );
const symbols = {
  tasks: "M20 12v6a3 3 0 0 1-3 3H6a3 3 0 0 1-3-3V7a3 3 0 0 1 3-3h9 M8 11l4 4 9-10",
  list: "M9 6h12M9 12h12M9 18h12M3 5l1 1 2-2M3 11l1 1 2-2M3 17l1 1 2-2",
  calendar: "M5 5h14q2 0 2 2v12q0 2-2 2H5q-2 0-2-2V7q0-2 2-2ZM7 3v4M17 3v4M3 10h18M8 14h2M14 14h2M8 17h2",
  github:
    "M5 9v6M5 9a3 3 0 1 0 0-6 3 3 0 0 0 0 6ZM5 21a3 3 0 1 0 0-6 3 3 0 0 0 0 6ZM19 21a3 3 0 1 0 0-6 3 3 0 0 0 0 6ZM19 15V9q0-3-3-3h-5M14 3l-3 3 3 3",
  codex: "M4 4h16q2 0 2 2v12q0 2-2 2H4q-2 0-2-2V6q0-2 2-2ZM6 8l4 4-4 4M13 16h5",
  search: "M17 17l4 4M18 10.5a7.5 7.5 0 1 1-15 0 7.5 7.5 0 0 1 15 0Z",
  sun: "M17 12a5 5 0 1 1-10 0 5 5 0 0 1 10 0ZM12 2v2M12 20v2M2 12h2M20 12h2M5 5l1.5 1.5M17.5 17.5 19 19M5 19l1.5-1.5M17.5 6.5 19 5",
  moon: "M21 14a9 9 0 0 1-11-11A9.4 9.4 0 1 0 21 14Z",
  screen: "M4 4h16q2 0 2 2v10q0 2-2 2H4q-2 0-2-2V6q0-2 2-2ZM12 18v3M8 21h8",
  plus: "M5 12h14M12 5v14",
  close: "M6 6l12 12M6 18 18 6",
  check: "M4 12l5 5L20 6",
  clock: "M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0ZM12 7v5l3 2",
  edit: "M15 5l4 4M4 16l13-13a2 2 0 0 1 3 0l1 1a2 2 0 0 1 0 3L8 20l-5 1ZM13 21h8",
  bell: "M9 19a3 3 0 0 0 6 0M5 10a7 7 0 0 1 14 0v3l2 4H3l2-4ZM12 2v1",
  sort: "M4 5h10M4 10h7M4 15h4M17 4v16M13 16l4 4 4-4",
  next: "M9 5l7 7-7 7",
  prev: "M15 5l-7 7 7 7",
  external: "M14 4h6v6M20 4 10 14M10 5H5q-2 0-2 2v12q0 2 2 2h12q2 0 2-2v-5",
  refresh: "M20 4v6h-6M4 20v-6h6M20 10A8 8 0 0 0 5 8M4 14a8 8 0 0 0 15 2",
  cloud: "M7 19a5 5 0 0 1-1-10 7 7 0 0 1 13 1 4.5 4.5 0 0 1-1 9ZM9 13l2 2 4-4",
  lock: "M6 10h12q2 0 2 2v7q0 2-2 2H6q-2 0-2-2v-7q0-2 2-2ZM8 10V7a4 4 0 0 1 8 0v3M12 14v3",
  undo: "M8 4 3 9l5 5M3 9h12a6 6 0 1 1 0 12h-3",
};
const icon = (name) => `<svg viewBox="0 0 24 24" aria-hidden="true"><path d="${symbols[name]}"></path></svg>`;
const pages = { tasks: "我的待办", calendar: "赛事日历", github: "GitHub", codex: "Codex" };
const themes = { system: ["跟随系统", "screen"], light: ["浅色", "sun"], dark: ["深色", "moon"] };
const pad = (n) => String(n).padStart(2, "0");
const date = (t) => new Date(t * 1000);
const ymd = (d) => `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
const hm = (t) => `${pad(date(t).getHours())}:${pad(date(t).getMinutes())}`;
const full = (t) => `${ymd(date(t))} ${hm(t)}`;
const day = (t) => ymd(date(t));
const shortDate = (d) => `${d.getMonth() + 1} 月 ${d.getDate()} 日`;
const dateHeading = (d) =>
  `${d.getFullYear()} 年 ${shortDate(d)} <i></i> 星期${"日一二三四五六"[d.getDay()]}`;
const relative = (t) => {
  const d = date(t),
    today = date(state.now),
    tomorrow = date(state.now);
  tomorrow.setDate(today.getDate() + 1);
  if (day(t) === ymd(today)) return "今天";
  if (day(t) === ymd(tomorrow)) return "明天";
  return d.getFullYear() === today.getFullYear() ? `${d.getMonth() + 1}/${d.getDate()}` : ymd(d);
};
const stamp = (t) => `${relative(t)} ${hm(t)}`;
const badge = (text, tone = "") => `<span class="tag ${tone}">${esc(text)}</span>`;
const small = (name, text) => `<span class="subtle">${icon(name)}${esc(text)}</span>`;
const button = (name, label, action, value = "") =>
  `<button class="icon-btn" data-click="${action}" data-value="${esc(value)}" aria-label="${label}" title="${label}">${icon(name)}</button>`;
const matches = (...parts) =>
  parts.join(" ").toLocaleLowerCase().includes($("query").value.trim().toLocaleLowerCase());
let state,
  reviewId = "",
  filter = "all",
  selectedDay = "",
  month,
  selected = "",
  byTime = false,
  edit,
  toastTimer;
const noResults = () => !!($("query").value.trim() || selectedDay || filter !== "all");
const reset = () => {
  filter = "all";
  selectedDay = "";
  selected = "";
  $("query").value = "";
};
function empty(title, text = "", action = "") {
  return `<div class="empty"><div class="illustration"></div><strong>${esc(title)}</strong><p>${esc(text)}</p>${action}</div>`;
}
function nothing(title, text, action = "") {
  return noResults()
    ? empty("没有符合条件的内容", "", '<button class="neutral" data-click="reset">清除筛选</button>')
    : empty(title, text, action);
}
function notice(text, undo = false) {
  clearTimeout(toastTimer);
  $("toast").innerHTML = esc(text) + (undo ? '<button data-click="undo">撤销</button>' : "");
  $("toast").hidden = false;
  toastTimer = setTimeout(() => ($("toast").hidden = true), 3500);
}
function tabs(options) {
  return Object.entries(options)
    .map(
      ([key, label]) =>
        `<button data-click="filter" data-value="${key}" class="${filter === key ? "active" : ""}" aria-pressed="${filter === key}">${label}</button>`,
    )
    .join("");
}
function renderHeader() {
  document.documentElement.classList.toggle("dark", state.dark);
  document.title = state.title;
  $("account").hidden = !state.dfacm;
  document.querySelector("nav").innerHTML = state.pages.map((key) => [key, pages[key]])
    .map(
      ([key, name]) =>
        `<button data-page="${key}" ${state.page === key ? 'aria-current="page"' : ""}>${icon(key)}${name}${key === "github" && state.prCount ? `<span class="badge">${state.prCount}</span>` : ""}</button>`,
    )
    .join("");
  $("theme").innerHTML = icon(state.dark ? "moon" : "sun");
  $("theme").title = `切换主题 · ${themes[state.theme][0]}`;
  $("themes").innerHTML = Object.entries(themes)
    .map(
      ([key, [label, symbol]]) =>
        `<button data-click="appearance" data-value="${key}" aria-pressed="${key === state.theme}">${icon(symbol)}${label}${key === state.theme ? icon("check") : ""}</button>`,
    )
    .join("");
  $("account").innerHTML = `${state.bound ? icon("cloud") : icon("external")}工作台`;
  $("query").placeholder = { tasks: "搜索待办", github: "搜索 PR", codex: "搜索任务", calendar: "搜索赛事" }[
    state.page
  ];
}
function hero(title, actions) {
  return `<section class="glass hero ${state.page}"><div>
    <div class="eyebrow">${icon("calendar")}${dateHeading(date(state.now))}</div>
    <h1>${title}</h1><div class="actions">${actions}</div></div></section>`;
}
const refresh = (loading) =>
  `<button data-click="refresh" class="primary" ${loading ? "disabled" : ""}>${icon("refresh")}${loading ? "刷新中…" : "刷新"}</button>`;
const warning = (message) => (message ? `<div role="alert" class="warning">${esc(message)}</div>` : "");
const resetDay = () =>
  selectedDay
    ? `<span class="small-filter">${selectedDay.slice(5)}<button data-click="clearDate" aria-label="取消日期筛选">${icon("close")}</button></span>`
    : "";
function monthCard(entries, calendar) {
  const first = new Date(month.getFullYear(), month.getMonth(), 1);
  const offset = (first.getDay() + 6) % 7;
  const total =
    Math.ceil((offset + new Date(first.getFullYear(), first.getMonth() + 1, 0).getDate()) / 7) * 7;
  const counts = new Map();
  for (const item of entries) counts.set(day(item.at), (counts.get(day(item.at)) || 0) + 1);
  let cells = [..."一二三四五六日"].map((w) => `<span>${w}</span>`).join("");
  for (let i = 0; i < total; i++) {
    const d = new Date(first.getFullYear(), first.getMonth(), 1 - offset + i);
    const key = ymd(d),
      count = counts.get(key),
      current = key === day(state.now);
    const classes = [
      current ? "today" : "",
      !selectedDay ? "solo" : "",
      i % 7 > 4 ? "weekend" : "",
      d.getMonth() !== month.getMonth() ? "other" : "",
      selectedDay === key ? "chosen" : "",
      count ? "marked" : "",
    ].join(" ");
    const label = `${key}，${count || 0} 项${calendar ? "赛事" : "提醒"}`;
    cells += `<button data-click="date" data-value="${key}" class="${classes}" aria-pressed="${selectedDay === key}" title="${label}" aria-label="${label}">${d.getDate()}</button>`;
  }
  const agenda = entries
    .filter((t) => (selectedDay ? day(t.at) === selectedDay : t.at >= state.now))
    .sort((a, b) => a.at - b.at)
    .slice(0, 3);
  return `<aside class="glass panel month"><div class="heading"><h2>${icon("calendar")}${month.getFullYear()} 年 ${month.getMonth() + 1} 月</h2>
    <div class="actions"><button class="chevron" data-click="prev" aria-label="上个月">${icon("prev")}</button>
    <button data-click="today" class="link">今天</button><button class="chevron" data-click="next" aria-label="下个月">${icon("next")}</button></div></div>
    <div class="days">${cells}</div><div class="agenda"><h3>${icon(calendar ? "calendar" : "bell")}${selectedDay ? "当日" : "近期"}${calendar ? "赛事" : "提醒"}</h3>
    ${agenda.map((t) => `<button data-click="${calendar ? "locate" : t.canOpen ? "openTask" : "edit"}" data-value="${esc(t.id)}"><time>${stamp(t.at)}</time><span>${esc(t.title)}</span></button>`).join("") || `<span class="subtle">${selectedDay ? "这一天没有" : "暂无"}${calendar ? "赛事安排" : "待提醒的事项"}</span>`}
    </div></aside>`;
}
function taskRow(t) {
  const id = esc(t.id),
    at = t.remind_at,
    late = at && at <= state.now;
  const info = t.done
    ? "已完成"
    : late
      ? "已到期"
      : at && day(at) === day(state.now)
        ? "今天"
        : t.event_at
          ? "赛事"
          : at
            ? "已安排"
            : "待完成";
  const tone = t.done ? "mint" : late ? "red" : info === "今天" ? "peach" : at ? "" : "soft";
  let meta = "";
  if (at)
    meta += `<span class="${t.done ? "" : late ? "late" : "time"}" title="${full(at)}">${icon("bell")}${stamp(at)}</span>`;
  if (t.event_at) meta += `<span>${icon("calendar")}赛事时间 ${stamp(t.event_at)}</span>`;
  if (!meta) meta = t.done ? "" : `<span>${icon("clock")}未设置提醒</span>`;
  return `<div class="row"><button class="check ${t.done ? "done" : ""}" data-click="toggle" data-value="${id}" aria-label="${t.done ? "恢复" : "完成"} ${esc(t.title)}" aria-pressed="${t.done}">${t.done ? icon("check") : ""}</button>
    <button data-click="${t.canOpen ? "openTask" : "edit"}" data-value="${id}" class="row-main" title="${t.canOpen ? "打开比赛 · " : "编辑待办 · "}${esc(t.title)}"><strong>${esc(t.title)}</strong>${meta ? `<span class="meta">${meta}</span>` : ""}</button>
    <div class="row-actions">${badge(info, tone)}${button("edit", "编辑待办", "edit", t.id)}</div></div>`;
}
function tasks() {
  const all = state.tasks,
    pending = all.filter((t) => !t.done),
    done = all.length - pending.length;
  const reminders = pending.filter((t) => t.remind_at).map((t) => ({ ...t, at: t.remind_at }));
  const late = reminders.filter((t) => t.at <= state.now).length;
  const due = reminders.filter((t) => t.at > state.now && day(t.at) === day(state.now)).length;
  const list = all.filter(
    (t) =>
      matches(t.title) &&
      (!selectedDay || (t.remind_at && day(t.remind_at) === selectedDay)) &&
      {
        all: true,
        todo: !t.done,
        scheduled: !t.done && t.remind_at,
        done: t.done,
        late: !t.done && t.remind_at && t.remind_at <= state.now,
      }[filter],
  );
  if (byTime) list.sort((a, b) => a.done - b.done || (a.remind_at || Infinity) - (b.remind_at || Infinity));
  const title = pending.length
    ? `还有 <b>${pending.length}</b> 项待办`
    : done
      ? "待办已全部完成"
      : "我的待办";
  const extra = late
    ? `<button class="link late" data-click="overdue">${icon("clock")}${late} 项已到期 ${icon("next")}</button>`
    : small("bell", due ? `今天还有 ${due} 项提醒` : "今天暂无提醒");
  const sync = state.bound
    ? `<button class="link" data-click="refresh" ${state.syncing ? "disabled" : ""}>${icon("refresh")}立即同步</button>`
    : "";
  const status = state.sample ? "演示清单" : state.bound ? state.sync || "账号待办" : "本机清单";
  return (
    hero(title, `<button data-click="add" class="primary">${icon("plus")}新建待办</button>${extra}`) +
    warning(state.syncFailed ? state.sync : "") +
    `<div class="grid"><section class="glass panel"><div class="heading"><h2>${icon("tasks")}待办清单</h2>
    <div class="summary"><span>已完成 ${done} / ${all.length}</span><span class="bar"><i style="width:${(done / Math.max(1, all.length)) * 100}%"></i></span></div></div>
    <div class="toolbar">${tabs({ all: "全部", todo: "待完成", scheduled: "有提醒", done: "已完成", ...(late || filter === "late" ? { late: "已到期" } : {}) })}${resetDay()}
    <button class="sort" data-click="sort" aria-label="切换排序" title="按提醒时间或清单顺序排列">${icon("sort")}${byTime ? "提醒时间" : "默认排序"}</button></div>
    <div class="rows">${list.map(taskRow).join("") || nothing("清单还是空的", "添加第一项待办，也可以从赛事日历导入提醒。", '<button class="link" data-click="add">新建待办</button>')}</div>
    <div class="panel-foot">${small(state.bound ? "cloud" : "screen", status)}${state.undo ? `<button class="link" data-click="undo">${icon("undo")}撤销删除</button>` : ""}${sync}</div>
    </section>${monthCard(reminders, false)}</div>`
  );
}
function calendar() {
  const { events, loading, error } = state.calendar;
  const list = events.filter(
    (t) =>
      matches(t.title, t.kind) &&
      (!selectedDay || day(t.at) === selectedDay) &&
      (filter === "all" || t.kind === filter || (filter === "added" && t.added)),
  );
  const row = (
    e,
  ) => `<div class="row" data-event="${esc(e.key)}"><span class="event-date ${e.kind === "开赛" ? "" : "deadline"}">${date(e.at).getMonth() + 1}月<b>${pad(date(e.at).getDate())}</b></span>
    <div class="row-main"><strong>${esc(e.title)}</strong><span class="meta"><span class="time">${e.kind} ${hm(e.at)}</span><span>${e.added ? "已在待办清单" : `${stamp(e.alarm)} 提醒`}</span></span></div>
    <div class="row-actions">${e.added ? `<button class="event-add neutral" disabled>${icon("check")}已添加</button>` : `<button class="event-add neutral" data-click="import" data-value="${esc(e.key)}" title="${full(e.alarm)} 提醒">${icon("plus")}加提醒</button>`}</div></div>`;
  return (
    hero(
      "赛事日历",
      refresh(loading) + `<button class="link" data-site="calendar">官网日历 ${icon("external")}</button>`,
    ) +
    warning(error) +
    `<div class="grid"><section class="glass panel"><div class="heading"><h2>${icon("list")}近期赛程</h2><span class="summary">${list.length} 个时间点</span></div>
    <div class="toolbar">${tabs({ all: "全部", 开赛: "开赛", 报名截止: "报名截止", added: "已添加" })}${resetDay()}</div>
    <div class="rows">${loading ? empty("正在读取赛程…") : error ? empty("暂时无法读取日历", "", refresh(false)) : list.map(row).join("") || nothing("暂无可添加的赛程", "仅展示有明确时间的开赛及报名截止提醒。")}</div>
    <div class="panel-foot">${small("clock", "默认提前 15 分钟提醒开赛，提前 1 小时提醒报名截止")}</div></section>
    ${monthCard(error ? [] : events.map((e) => ({ ...e, id: e.key })), true)}</div>`
  );
}
function github() {
  const g = state.github;
  const matchPR = (e) => matches(e.repo, e.title, e.body, e.label, "#" + e.number);
  const representative = (group) =>
    group.items.find((e) => e.id === group.first && matchPR(e)) || group.items.find(matchPR);
  const list = g.groups.filter((group) => {
    const todo = group.items.some((e) => e.actionable && !e.marked);
    const pending = group.items.some((e) => e.actionable);
    return (
      (filter === "archive"
        ? group.archived
        : !group.archived &&
          (filter === "all" ||
            (filter === "todo" && todo) ||
            (filter === "wait" && !pending) ||
            (filter === "done" && pending && !todo))) && group.items.some(matchPR)
    );
  });
  const active = list.find((group) => group.items.some((e) => e.id === selected)) || list[0];
  const entry = active && (active.items.find((e) => e.id === selected) || representative(active));
  const row = (group) => {
    const e = representative(group),
      done = group.items.every((t) => t.marked);
    return `<div class="row ${group === active ? "selected" : ""}"><button data-click="select" data-value="${esc(e.id)}" class="row-main">
      <strong>${esc(e.body || e.title)}</strong><span class="meta">${esc(group.label)}</span></button>
      ${badge(done ? "已处理" : e.label, done || group.archived ? "mint" : e.actionable ? "peach" : "")} </div>`;
  };
  const detail = (
    e,
  ) => `<aside class="glass panel detail"><div class="heading"><h2>${icon("github")}协作详情</h2>${badge(e.label)}</div>
    <div class="meta">${esc(e.repo)} · #${e.number}</div>
    ${active.items.length > 1 ? `<div class="members">${active.items.map((t) => `<button class="${t === e ? "active" : ""}" data-click="member" data-value="${esc(t.id)}">#${t.number}${t.marked ? icon("check") : t.alarm ? icon("bell") : ""}</button>`).join("")}</div>` : ""}
    <h3>${esc(e.title)}</h3>
    <dl>${[
      ["建议操作", e.body !== e.title ? e.body : ""],
      ["依据", e.reason || (e.detail !== e.body ? e.detail : "")],
      ["下一步", e.step],
      ["检查", e.checks],
      ["评审摘要", e.summary !== e.body ? e.summary : ""],
    ]
      .filter(([, text]) => text)
      .map(([k, v]) => `<dt>${k}</dt><dd>${esc(v)}</dd>`)
      .join("")}</dl>
    <div class="actions"><button class="primary" data-click="pr" data-value="action">${esc(e.link)}</button>
      ${!e.link.startsWith("原 PR") ? `<button class="link" data-click="pr" data-value="original">原 PR ${icon("external")}</button>` : ""}
      ${e.related ? `<button class="link" data-click="pr" data-value="related">${e.upstream ? "看上游" : "对照"} #${e.related} ${icon("external")}</button>` : ""}</div>
    <div class="actions section"><button class="neutral" data-click="rereview">增量复审</button></div>
    ${
      e.actionable
        ? `<div class="actions section"><button class="neutral" data-click="mark">${icon(e.marked ? "undo" : "check")}${e.marked ? "恢复待处理" : "标为已处理"}</button>
      <button class="neutral" data-click="delay">${icon("bell")}${e.alarm ? "取消提醒" : "30 分钟后提醒"}</button></div>${e.alarm ? `<p class="subtle">${stamp(e.alarm)} 提醒</p>` : ""}`
        : ""
    }</aside>`;
  selected = entry?.id || "";
  const message =
    g.error ||
    (!g.installed
      ? "未安装本机 Patchlyra 组件，请将组件放在程序目录后重启。"
      : g.partial
        ? "仅返回了部分协作记录，请稍后刷新。"
        : g.paused
          ? "自动刷新已暂停，可手动刷新。"
          : "");
  return (
    hero(`GitHub <b>${g.pending}</b> 组待处理`, refresh(g.loading) + small("lock", "仅本机")) +
    warning(message) +
    `<div class="grid split"><section class="glass panel"><div class="heading"><h2>${icon("list")}协作清单</h2><span class="summary">${g.open} 条开放 PR</span></div>
    <div class="toolbar">${tabs({ all: "开放", todo: "待处理", wait: "跟踪中", done: "已处理", archive: "归档" })}</div>
    <div class="rows">${list.map(row).join("") || nothing(g.loading ? "正在读取 GitHub…" : "当前没有开放的 PR", g.installed ? "" : "请检查本机组件。")}</div>
    <div class="panel-foot">${small("clock", state.sample ? "演示数据" : g.synced ? "上次更新 " + stamp(g.synced) : "尚未同步")}</div></section>
    ${entry ? detail(entry) : ""}</div>`
  );
}
function codex() {
  const { items, loading, error } = state.codex;
  const list = items.filter(
    (t) =>
      matches(t.project, t.title, t.update, t.status) &&
      (filter === "all" ||
        filter === t.status ||
        (filter === "other" && !["进行中", "已回复"].includes(t.status))),
  );
  const active = list.find((e) => e.id === selected) || list[0];
  selected = active?.id || "";
  const status = (e) =>
    badge(
      e.status,
      e.status === "进行中" ? "mint" : e.status === "已回复" ? "" : e.status === "失败" ? "red" : "peach",
    );
  const row = (
    e,
  ) => `<div class="row ${e === active ? "selected" : ""}"><button data-click="select" data-value="${esc(e.id)}" class="row-main"><strong>${esc(e.title)}</strong>
    <span class="meta">${esc(e.project)} · ${stamp(e.time)}</span></button>${status(e)}</div>`;
  return (
    hero(
      `Codex <b>${items.filter((t) => t.status === "进行中").length}</b> 项进行中`,
      refresh(loading) + small("lock", "仅本机"),
    ) +
    warning(error) +
    `<div class="grid split"><section class="glass panel"><div class="heading"><h2>${icon("codex")}任务进度</h2><span class="summary">最近 ${items.length} 项</span></div>
    <div class="toolbar">${tabs({ all: "全部", 进行中: "进行中", 已回复: "已回复", other: "其他状态" })}</div>
    <div class="rows">${list.map(row).join("") || nothing(loading ? "正在读取本机进度…" : "暂无任务记录", "仅显示本机未归档的主会话。")}</div>
    <div class="panel-foot">${small("refresh", state.sample ? "演示数据" : "查看时每 10 秒刷新")}</div></section>
    ${
      active
        ? `<aside class="glass panel detail"><div class="heading"><h2>${icon("list")}任务详情</h2>${status(active)}</div><h3>${esc(active.title)}</h3>
    <div class="meta">${esc(active.project)} ${active.count > 1 ? " · " + active.count + " 段会话" : ""}</div>
    <dl><dt>最新进度</dt><dd>${esc(active.update || "还没有进度消息")}</dd></dl>
    ${small("clock", full(active.time))}</aside>`
        : ""
    }</div>`
  );
}
function render(resetScroll = false) {
  const rows = document.querySelector(".rows");
  const offset = resetScroll ? 0 : rows?.scrollTop || 0;
  const focus = document.activeElement;
  const hadFocus = $("view").contains(focus) || focus.closest("nav");
  const target = hadFocus ? { ...focus.dataset } : null;
  renderHeader();
  if ($("review").open) renderReview();
  if ($("connections").open) renderConnections();
  $("view").innerHTML =
    warning(state.failed ? "最近的改动未能写入磁盘，请检查数据目录。" : "") +
    { tasks, calendar, github, codex }[state.page]();
  const next = document.querySelector(".rows");
  if (next) next.scrollTop = offset;
  if (target && (target.click || target.page)) {
    [...document.querySelectorAll("#view button,nav button")]
      .find(
        (b) =>
          b.dataset.click === target.click &&
          b.dataset.page === target.page &&
          b.dataset.value === target.value,
      )
      ?.focus({ preventScroll: true });
  }
}
function focusRow(selector, value) {
  const el = [...document.querySelectorAll(selector)].find(
    (e) => (e.dataset.event || e.dataset.value) === value,
  );
  el?.scrollIntoView({ block: "nearest" });
}
function editTask(t) {
  edit = { ...t, list: state.list };
  $("title").value = t?.title || "";
  $("length").textContent = `${$("title").value.length} / 120`;
  $("when").value = t?.remind_at ? full(t.remind_at).replace(" ", "T") : "";
  edit.initial = $("when").value;
  if (!t && selectedDay && selectedDay > day(state.now)) $("when").value = selectedDay + "T09:00";
  $("editor-title").textContent = t ? "编辑待办" : "新建待办";
  $("event-time").textContent = t?.event_at ? "赛事时间 " + full(t.event_at) : "";
  $("remove").hidden = !t;
  $("submit").disabled = false;
  $("form-error").textContent = "";
  $("quick").innerHTML = [
    ["10", "10 分钟后"],
    ["60", "1 小时后"],
    ["tomorrow", "明早 9 点"],
    ["clear", "不提醒"],
  ]
    .map(([v, label]) => `<button type="button" data-click="quick" data-value="${v}">${label}</button>`)
    .join("");
  $("editor").showModal();
  $("title").focus();
}
function chooseTime(value) {
  $("form-error").textContent = "";
  if (value === "clear") {
    $("when").value = "";
    return;
  }
  const d = new Date();
  if (value === "tomorrow") {
    d.setDate(d.getDate() + 1);
    d.setHours(9, 0, 0, 0);
  } else d.setMinutes(d.getMinutes() + Number(value));
  $("when").value = full(d.getTime() / 1000).replace(" ", "T");
  $("form-error").textContent = "";
}
$("title").addEventListener("input", () => {
  $("length").textContent = `${$("title").value.length} / 120`;
});
$("task-form").addEventListener("submit", (event) => {
  event.preventDefault();
  if ($("submit").disabled) return;
  if (!$("title").value.trim()) {
    $("form-error").textContent = "请输入待办内容";
    $("title").focus();
    return;
  }
  if ($("when").validity.badInput) {
    $("form-error").textContent = "请填写完整的日期和时间";
    return;
  }
  $("submit").disabled = true;
  const at = $("when").value;
  send("save", {
    list: edit.list,
    id: edit.id,
    title: $("title").value,
    at: at === edit.initial ? null : at,
    original: edit.id ? { title: edit.title, remind_at: edit.remind_at } : null,
  });
});
function themeMenu(show) {
  $("themes").hidden = !show;
  $("theme").setAttribute("aria-expanded", show);
}
function renderConnections() {
  const own = { dfacm: "dfacm", reader: "github", codex: "codex" }[state.product];
  const labels = {
    dfacm: ["DFACM 待办与赛事", "连接算法网账号、待办与赛事日历"],
    github: ["GitHub 协作 · Patchlyra", "需要 Patchlyra 组件、Python 和 GitHub CLI"],
    codex: ["Codex 进度", "只在查看时读取本机 Codex 任务记录"],
  };
  $("connection-list").innerHTML = Object.entries(labels).filter(([key]) => key !== own).map(([key, [title, text]]) =>
    '<button class="connection" data-click="connect" data-value="' + key + '" aria-pressed="' + !!state.integrations[key] + '"><span><strong>' + title + '</strong><small>' + text + '</small></span><b>' + (state.integrations[key] ? "已开启" : "开启") + '</b></button>'
  ).join("");
}
function renderReview() {
  const result = state.review, report = result?.id === reviewId && result.report;
  $("review-mark").disabled = !report || result.loading || result.marked || !!result.error;
  $("review-status").textContent = result?.marked ? "已保存本机阅读位置" : "";
  if (!result || result.id !== reviewId || result.loading) { $("review-text").textContent = "正在读取复审信息…"; return; }
  if (result.error) { $("review-text").textContent = result.error; return; }
  if (!report) { $("review-text").textContent = "暂无复审信息"; return; }
  const r = report, files = r.changes?.files || [];
  const evidence = { lines_changed: "原评审行已改动", file_changed: "文件有改动", no_file_delta: "该路径无净改动", on_head: "意见针对当前提交", unknown: "改动范围待核对" };
  const sources = { local: "本机阅读位置", "my-review": "我的 GitHub 评审", "last-request": "最近一次修改请求", explicit: "指定提交" };
  const lines = [r.url, "当前提交 " + r.headSha];
  if (r.baselineSha) lines.push((sources[r.baselineSource] || "起点") + " " + r.baselineSha);
  else lines.push("尚无复审起点。请先完整阅读 PR，再记录本机阅读位置。");
  if (r.changes) lines.push("新增 " + r.changes.commits + " 个提交，涉及 " + files.length + " 个文件");
  lines.push("检查：" + (r.checks || "未知"), "");
  for (const f of files) lines.push(f.path + "   +" + f.additions + " / -" + f.deletions);
  lines.push("", "评审与讨论（讨论关闭或代码改动仍需人工复核）");
  for (const t of r.threads || []) {
    lines.push((t.resolved ? "[已解决讨论] " : "[待核对] ") + (t.path || "") + " · " + (evidence[t.evidence] || "待核对"), t.author + ": " + t.text);
    for (const symbol of t.symbols || []) for (const place of symbol.locations || []) lines.push("  " + symbol.name + " → " + place.path + ":" + place.lines.join(", "));
    lines.push("");
  }
  for (const t of r.reviews || []) lines.push(t.author + ": " + t.text, "");
  if ((r.warnings || []).length) lines.push("部分信息达到查询上限或未能核实，请结合原 PR 查看。");
  $("review-text").textContent = lines.join("\n");
}
document.addEventListener("click", (event) => {
  const b = event.target.closest("button") || event.target.closest(".row")?.querySelector("button.row-main");
  if (!event.target.closest("#theme")) themeMenu(false);
  if (!b || !state || b.disabled) return;
  const { click, page, site, value } = b.dataset;
  if (site) return send("site", { site });
  if (page) {
    if (page === state.page) {
      reset();
      render(true);
    } else send("visit", { page });
    return;
  }
  switch (click) {
    case "rereview":
      reviewId = selected;
      $("review-text").textContent = "正在读取复审信息…";
      $("review-mark").disabled = true;
      $("review-status").textContent = "";
      $("review").showModal();
      return send("rereview", { id: reviewId });
    case "closeReview":
      return $("review").close();
    case "markReviewed":
      return send("rereview", { id: reviewId, mark: true });
    case "home":
      return send("visit", { page: state.pages[0] });
    case "integrations":
      renderConnections();
      return $("connections").showModal();
    case "closeConnections":
      return $("connections").close();
    case "connect":
      return send("integration", { integration: value, enabled: !state.integrations[value] });
    case "theme":
      return themeMenu($("themes").hidden);
    case "appearance":
      return send("theme", { theme: value });
    case "add":
      return editTask();
    case "edit":
      return editTask(state.tasks.find((t) => t.id === value));
    case "openTask":
      return send("openTask", { list: state.list, id: value });
    case "toggle":
      return send("toggle", {
        list: state.list,
        id: value,
        done: !state.tasks.find((t) => t.id === value).done,
      });
    case "cancel":
      return $("editor").close();
    case "quick":
      return chooseTime(value);
    case "delete":
      $("editor").close();
      return send("delete", { list: edit.list, id: edit.id });
    case "undo":
      $("toast").hidden = true;
      return send("undo");
    case "filter":
      filter = value;
      selected = "";
      break;
    case "reset":
      reset();
      break;
    case "sort":
      byTime = !byTime;
      break;
    case "date":
      selectedDay = selectedDay === value ? "" : value;
      if (selectedDay) month = new Date(value + "T12:00:00");
      break;
    case "clearDate":
      selectedDay = "";
      break;
    case "today":
      month = date(state.now);
      selectedDay = day(state.now);
      break;
    case "prev":
    case "next":
      month = new Date(month.getFullYear(), month.getMonth() + (click === "next" ? 1 : -1), 1);
      selectedDay = "";
      break;
    case "refresh":
      return send("refresh");
    case "overdue":
      reset();
      filter = "late";
      break;
    case "import":
      return send("import", { list: state.list, key: value });
    case "locate":
      reset();
      render();
      return focusRow("[data-event]", value);
    case "select":
    case "member":
      selected = value;
      render();
      if (click === "select" && innerWidth <= 870)
        document.querySelector(".detail")?.scrollIntoView({ block: "start" });
      return;
    case "mark":
    case "delay":
      return send("mark", { id: selected, delay: click === "delay" });
    case "pr":
      return send("openPr", { id: selected, link: value });
    default:
      return;
  }
  render(true);
});
$("query").addEventListener("input", () => {
  if (state) {
    selected = "";
    render(true);
  }
});
document.addEventListener("keydown", (e) => {
  if (e.isComposing || !state) return;
  if ($("editor").open) {
    if (e.key === "Enter" && e.target === $("title") && !e.shiftKey) {
      e.preventDefault();
      $("task-form").requestSubmit();
    }
    return;
  }
  if (e.key === "Escape") {
    themeMenu(false);
    if ($("query").value) {
      $("query").value = "";
      render(true);
    }
  }
  if (e.ctrlKey && e.key.toLowerCase() === "f") {
    e.preventDefault();
    $("query").focus();
    $("query").select();
  }
  if (e.ctrlKey && e.key.toLowerCase() === "n" && state.page === "tasks") {
    e.preventDefault();
    editTask();
  }
});
bridge.addEventListener("message", ({ data }) => {
  if (data.type === "state") {
    const changed = state?.page !== data.page;
    const switched = state && state.list !== data.list;
    state = data;
    if (switched && $("editor").open) {
      $("form-error").textContent = "已切换清单，请复制需要保留的文字后重新编辑";
      $("submit").disabled = true;
      $("remove").hidden = true;
    }
    if (changed) {
      reset();
      month = date(data.now);
      window.scrollTo(0, 0);
      $("toast").hidden = true;
    }
    if (changed && data.page === "github") {
      selected = data.github.initialPr || "";
      if (data.github.archive) filter = "archive";
    }
    render(changed);
  } else if (data.type === "feedback") {
    if (data.form) {
      $("submit").disabled = false;
      if (!data.ok) {
        $("form-error").textContent = data.text;
        return;
      }
      $("editor").close();
      if (!edit.id && state.tasks) {
        reset();
        render(true);
        const added = state.tasks.filter((t) => !t.done).at(-1);
        if (added) focusRow(".row-main[data-value]", added.id);
      }
    }
    if (data.text)
      notice(
        state.failed && data.ok ? "最近的改动未能写入磁盘" : data.text,
        data.ok && data.text === "已删除待办",
      );
  }
});
document.querySelectorAll("[data-symbol]").forEach((el) => (el.innerHTML = icon(el.dataset.symbol)));
send("ready");
