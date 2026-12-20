"use strict";
const $ = (id) => document.getElementById(id);
const pages = ["Обзор", "Графики", "Приложения", "Ограничения", "Настройки"];
const icons = [
  "M3 3h7v10H3z M14 3h7v6h-7z M3 17h7v4H3z M14 13h7v8h-7z",
  "M3 18l6-7 4 4 8-10 M16 5h5v5",
  "M3 3h4v4H3z M10 3h4v4h-4z M17 3h4v4h-4z M3 10h4v4H3z M10 10h4v4h-4z M17 10h4v4h-4z M3 17h4v4H3z M10 17h4v4h-4z M17 17h4v4h-4z",
  "M3 19a10 10 0 1 1 18 0H3z M12 14l5-6",
  "M3 6h5m5 0h8M3 12h10m5 0h3M3 18h3m5 0h10 M8 4h5v4H8z M13 10h5v4h-5z M6 16h5v4H6z",
];
const colors = [
  "var(--down)",
  "var(--accent)",
  "var(--purple)",
  "var(--green)",
];
const filters = ["За час", "Сегодня", "Вчера", "За месяц", "Весь трафик"];
const groups = ["Сегодня", "Вчера", "Неделя", "Месяц", "Год"];
const columns = [
  "Приложение",
  "↓ Сейчас",
  "↑ Сейчас",
  "Входящий",
  "Исходящий",
  "Всего",
];
const units = ["Б", "КБ", "МБ", "ГБ", "ТБ", "ПБ", "ЭБ"];
const sum = (b) => b[0] + b[1];
const num = (n, d = 1) =>
  n.toLocaleString("ru-RU", { maximumFractionDigits: d });
const data = (n) => {
  let i = 0;
  while (n >= 1024 && i < 6) {
    n /= 1024;
    i++;
  }
  return num(n) + " " + units[i];
};
const rate = (n) =>
  n >= 1 ? num(n, 2) + " Мбит/с" : num(n * 1000) + " Кбит/с";
const esc = (s) =>
  String(s).replace(
    /[&<>"']/g,
    (c) =>
      ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[
        c
      ],
  );
const send = (msg) =>
  window.ipc?.postMessage(typeof msg === "string" ? msg : JSON.stringify(msg));
let model,
  page = 0,
  period = 1,
  span = 0,
  chart = 0,
  sort = 5,
  order = -1,
  toast,
  editing = false;
const drawGroup = (id, items, selected, change) => {
  $(id).innerHTML = items
    .map(
      (n, i) =>
        '<button type="button" class="' +
        (i === selected ? "active" : "") +
        '" aria-pressed="' +
        (i === selected) +
        '">' +
        n +
        "</button>",
    )
    .join("");
  [...$(id).children].forEach(
    (b, i) =>
      (b.onclick = () => {
        change(i);
        drawGroup(id, items, i, change);
        draw();
      }),
  );
};
document.querySelector("nav").innerHTML = pages
  .map(
    (n, i) =>
      '<button data-page="' +
      i +
      '" title="' +
      n +
      '"><svg viewBox="0 0 24 24"><path d="' +
      icons[i] +
      '"/></svg><span>' +
      n +
      "</span></button>",
  )
  .join("");
document
  .querySelectorAll(".legend")
  .forEach(
    (el) =>
      (el.innerHTML =
        '<span><i class="down"></i>Загрузка</span><span><i class="up"></i>Отдача</span>'),
  );
function navigate(i) {
  page = i;
  document.querySelector("h1").textContent = pages[i];
  document
    .querySelectorAll("section")
    .forEach((el, j) => (el.hidden = j !== i));
  document
    .querySelectorAll("nav button")
    .forEach((el, j) => el.classList.toggle("active", i === j));
  document.querySelector("main").scrollTop = 0;
  draw();
}
document
  .querySelectorAll("[data-page]")
  .forEach((b) => (b.onclick = () => navigate(+b.dataset.page)));
drawGroup("filters", filters, period, (i) => {
  period = i;
  $("rows").scrollTop = 0;
});
drawGroup("periods", groups, chart, (i) => (chart = i));
drawGroup("windows", ["5 минут", "Час"], span, (i) => (span = i));
function bar(b) {
  const amount = sum(b),
    down = amount ? (100 * b[0]) / amount : 0;
  return (
    '<div class="bar"><i style="width:' +
    down +
    '%"></i><i style="width:' +
    (amount ? 100 - down : 0) +
    '%"></i></div>'
  );
}
const split = (b) =>
  '<span class="down">↓ ' +
  data(b[0]) +
  '</span>　<span class="up">↑ ' +
  data(b[1]) +
  "</span>";
function meter() {
  const [d, u] = model.speed,
    max = Math.max(1, 10 ** Math.ceil(Math.log10(Math.max(d, u))));
  let svg = '<svg viewBox="0 0 260 220">';
  const polar = (r, a) => [130 + Math.cos(a) * r, 120 + Math.sin(a) * r];
  for (let i = 0; i < 41; i++) {
    const a = Math.PI * (0.75 + (1.5 * i) / 40);
    svg +=
      '<path d="M' +
      polar(106, a) +
      " L" +
      polar(i % 5 ? 103 : 99, a) +
      '" stroke="var(--muted)" opacity=".48"/>';
  }
  for (const [r, color, n] of [
    [89, "down", d],
    [71, "up", u],
  ]) {
    for (const on of [false, true]) {
      const f = on ? n / max : 1;
      if (!f) continue;
      const end = polar(r, Math.PI * (0.75 + 1.5 * f));
      svg +=
        '<path d="M' +
        polar(r, Math.PI * 0.75) +
        " A" +
        r +
        " " +
        r +
        " 0 " +
        (f > 2 / 3 ? 1 : 0) +
        " 1 " +
        end +
        '" stroke="var(--' +
        (on ? color : "border") +
        ')" stroke-linecap="round" fill="none" stroke-width="8"/>';
      if (on)
        svg +=
          '<circle cx="' +
          end[0] +
          '" cy="' +
          end[1] +
          '" r="3" fill="white"/>';
    }
  }
  $("meter").innerHTML =
    svg +
    "</svg><div>" +
    [d, u]
      .map(
        (n, i) =>
          '<div class="caption" style="color:var(--' +
          (i ? "up" : "down") +
          ');justify-content:center">' +
          (i ? "↑ Отдача" : "↓ Загрузка") +
          "</div><b>" +
          num(n, 2) +
          "</b> <small>Мбит/с</small>",
      )
      .join("") +
    "</div>";
}
function plot(id, points, windowSec, index) {
  const area = $(id),
    w = area.clientWidth,
    h = area.clientHeight;
  const line = !!windowSec;
  if (!points.length || (!line && !points.some(sum))) {
    area.innerHTML =
      '<div class="empty">' +
      (line ? "Ожидание данных" : "За этот период трафик ещё не учтён") +
      "</div>";
    return;
  }
  const left = 65,
    bottom = h - 23,
    width = w - left - 8,
    height = bottom - 12;
  const top =
    Math.max(1, ...points.map((b) => (line ? Math.max(...b[1]) : sum(b)))) *
    1.1;
  let svg = '<svg viewBox="0 0 ' + w + " " + h + '">';
  for (let i = 0; i <= 3; i++) {
    const y = bottom - (i * height) / 3,
      value = (top * i) / 3;
    svg +=
      '<path d="M' +
      left +
      " " +
      y +
      "h" +
      width +
      '" stroke="var(--border)" stroke-dasharray="3 4"/><text y="' +
      (y + 4) +
      '" x="0">' +
      (line ? num(value, 2) : data(value)) +
      "</text>";
  }
  const tick = (x, s) =>
    '<text x="' +
    x +
    '" y="' +
    (h - 5) +
    '" text-anchor="middle">' +
    s +
    "</text>";
  if (line) {
    const end = points.at(-1)[0],
      start = end - windowSec * 1000;
    for (let i = 0; i < 5; i++) {
      const t = new Date(start + (windowSec * 1000 * (i + 0.5)) / 5);
      svg += tick(
        left + (width * (i + 0.5)) / 5,
        t.toLocaleTimeString("ru-RU", { hour: "2-digit", minute: "2-digit" }),
      );
    }
    for (const dir of [0, 1]) {
      const color = dir ? "up" : "down",
        grad = id + dir;
      let path = "",
        prior;
      for (const [t, b] of points) {
        const x = left + ((t - start) * width) / (windowSec * 1000),
          y = bottom - (height * b[dir]) / top;
        if (prior && t - prior[0] > 5000)
          path += " L" + prior[1] + "," + bottom + " L" + x + "," + bottom;
        path += (path ? " L" : "M") + x.toFixed(1) + "," + y.toFixed(1);
        prior = [t, x];
      }
      const first =
        left + ((points[0][0] - start) * width) / (windowSec * 1000);
      svg +=
        '<defs><linearGradient id="' +
        grad +
        '" x2="0" y2="1"><stop stop-color="var(--' +
        color +
        ')" stop-opacity=".24"/><stop offset="1" stop-color="var(--' +
        color +
        ')" stop-opacity="0"/></linearGradient></defs><path d="' +
        path +
        " L" +
        (left + width) +
        " " +
        bottom +
        " L" +
        first +
        " " +
        bottom +
        'Z" fill="url(#' +
        grad +
        ')"/><path d="' +
        path +
        '" stroke="var(--' +
        color +
        ')" stroke-width="2" fill="none" stroke-linejoin="round"/>';
    }
  } else {
    const step = width / points.length;
    points.forEach((b, i) => {
      const label =
        index < 2
          ? String(i).padStart(2, "0") + ":00"
          : index === 2
            ? ["Пн", "Вт", "Ср", "Чт", "Пт", "Сб", "Вс"][i]
            : index === 3
              ? i + 1
              : [
                  "Янв",
                  "Фев",
                  "Мар",
                  "Апр",
                  "Май",
                  "Июн",
                  "Июл",
                  "Авг",
                  "Сен",
                  "Окт",
                  "Ноя",
                  "Дек",
                ][i];
      const x = left + i * step;
      if (i % Math.ceil((index < 2 ? 42 : 27) / step) === 0)
        svg += tick(x + step / 2, label);
      let y = bottom;
      svg +=
        "<g><title>" +
        label +
        " · ↓ " +
        data(b[0]) +
        " · ↑ " +
        data(b[1]) +
        "</title>";
      b.forEach((n, j) => {
        const size = (n * height) / top;
        y -= size;
        svg +=
          '<rect x="' +
          (x + step * 0.17) +
          '" y="' +
          y +
          '" width="' +
          step * 0.66 +
          '" height="' +
          size +
          '" rx="2" fill="var(--' +
          (j ? "up" : "down") +
          ')"/>';
      });
      svg += "</g>";
    });
  }
  area.innerHTML = svg + "</svg>";
}
function samples(seconds) {
  const end = model.history.at(-1)?.[0] || 0;
  return model.history.filter((p) => end - p[0] < seconds * 1000);
}
function dashboard() {
  meter();
  plot("quick", samples(300), 300);
  plot("today", model.charts[0], 0, 0);
  $("adapter").textContent =
    model.adapters.join(", ") || "Нет активных физических адаптеров";
  $("totals").innerHTML = model.summary
    .map(
      (b, i) =>
        '<article class="card metric"><div class="caption"><i style="color:' +
        colors[i] +
        '"></i>' +
        groups[i] +
        "</div><strong>" +
        data(sum(b)) +
        "</strong>" +
        bar(b) +
        "<small>" +
        split(b) +
        "</small></article>",
    )
    .join("");
}
function graphs() {
  const seconds = span ? 3600 : 300,
    pts = samples(seconds),
    bars = model.charts[chart];
  plot("speed", pts, seconds);
  plot("volume", bars, 0, chart);
  $("peaks").innerHTML = [0, 1]
    .map(
      (i) =>
        "<span>" +
        (i ? "Отдача" : "Загрузка") +
        "　" +
        rate(model.speed[i]) +
        "　·　Пик " +
        rate(Math.max(0, ...pts.map((p) => p[1][i]))) +
        "</span>",
    )
    .join("");
  const total = bars.reduce((a, b) => [a[0] + b[0], a[1] + b[1]], [0, 0]);
  $("amount").innerHTML = split(total) + "　 Всего " + data(sum(total));
}
$("search").oninput = () => {
  if (model) applications();
};
function applications() {
  const q = $("search").value.toLowerCase().trim();
  const items = model.apps
    .map(([name, volumes, speed, meta]) => {
      const b = volumes[period];
      return { name, meta, fields: [name, ...(speed || [0, 0]), ...b, sum(b)] };
    })
    .filter(
      (x) =>
        (x.fields[5] || (x.meta && period !== 2)) &&
        x.name.toLowerCase().includes(q),
    );
  items.sort(
    (a, b) =>
      order *
        (sort
          ? a.fields[sort] - b.fields[sort]
          : a.name.localeCompare(b.name, "ru")) ||
      a.name.localeCompare(b.name, "ru"),
  );
  const max = Math.max(1, ...items.map((x) => x.fields[5]));
  $("head").innerHTML = columns
    .map(
      (s, i) =>
        '<button class="' +
        (i === sort ? "sorted" : "") +
        '">' +
        s +
        (i === sort ? (order === 1 ? " ↑" : " ↓") : "") +
        "</button>",
    )
    .join("");
  [...$("head").children].forEach(
    (b, i) =>
      (b.onclick = () => {
        order = sort === i ? -order : i ? -1 : 1;
        sort = i;
        applications();
      }),
  );
  $("rows").innerHTML =
    items
      .map(({ name, meta, fields: f }) => {
        const color = [
          "#247fdd",
          "#0baebd",
          "#9154e7",
          "#ed5786",
          "#e69024",
          "#169e83",
        ][[...name].reduce((v, c) => v + c.charCodeAt(0), 0) % 6];
        const info = meta
          ? "PID " + meta[0] + " · " + meta[1] + " соед."
          : "Нет соединений";
        const live = model.driver && period !== 2;
        return (
          '<div class="row"><div class="app" style="--c:' +
          color +
          '"><div class="avatar">' +
          esc(name[0]?.toUpperCase() || "?") +
          '</div><div class="name" title="' +
          esc(name) +
          '">' +
          esc(name) +
          "<small>" +
          info +
          '</small></div><div class="share"><i style="width:' +
          (100 * f[5]) / max +
          '%"></i></div></div><span class="down">' +
          (live ? rate(f[1]) : "—") +
          '</span><span class="up">' +
          (live ? rate(f[2]) : "—") +
          '</span><span class="down">' +
          data(f[3]) +
          '</span><span class="up">' +
          data(f[4]) +
          "</span><b>" +
          data(f[5]) +
          "</b></div>"
        );
      })
      .join("") ||
    '<div class="empty">' +
      (q ? "Приложения не найдены" : "За этот период данных пока нет") +
      "</div>";
  $("count").textContent = "Приложений · " + items.length;
  $("total").textContent =
    "Всего за период　" + data(items.reduce((v, x) => v + x.fields[5], 0));
}
function option(id, title, note) {
  return (
    '<div class="line option"><div><b>' +
    title +
    "</b>" +
    (note ? "<small>" + note + "</small>" : "") +
    '</div><button type="button" role="switch" aria-label="' +
    title +
    '" class="switch" id="' +
    id +
    '"></button></div>'
  );
}
$("prefs").innerHTML =
  option(
    "autostart",
    "Запускать вместе с Windows",
    "При запуске окно сворачивается в трей",
  ) +
  option("traySpeed", "Показывать скорость в трее") +
  option(
    "limitNotifications",
    "Уведомления о лимитах",
    "Предупреждать при достижении дневного или месячного лимита",
  ) +
  option(
    "diagnostics",
    "Диагностика",
    "Записывать подробную статистику в журнал",
  ) +
  '<div class="line option"><b>Тема оформления</b><div class="group" id="theme"></div></div>';
$("pause").innerHTML = option(
  "autoPauseAtLimit",
  "Автопауза при достижении месячного лимита",
  "Отключать ограничение скорости после исчерпания объёма",
);
document.querySelectorAll(".switch").forEach(
  (b) =>
    (b.onclick = () => {
      if (model) send({ ...model.settings, [b.id]: !model.settings[b.id] });
    }),
);
const keys = ["downloadLimit", "uploadLimit", "dailyLimit", "monthlyLimit"];
keys.forEach((key, i) => {
  const budget = i > 1;
  const label = [
    "↓ Загрузка, Мбит/с",
    "↑ Отдача, Мбит/с",
    "Дневной лимит, ГБ",
    "Месячный лимит, ГБ",
  ][i];
  $(budget ? "budgets" : "rates").insertAdjacentHTML(
    "beforeend",
    '<div class="' +
      (budget ? "card" : i ? "up" : "down") +
      '"><label>' +
      label +
      '<input type="number" step="any" min="' +
      (budget ? 0.001 : 0.1) +
      '" max="' +
      (budget ? 1e9 : 500000) +
      '" required id="' +
      key +
      '"></label><div id="used' +
      i +
      '"></div></div>',
  );
});
$("limitsForm").oninput = () => (editing = true);
function applyLimits(toggle) {
  if (!model || !$("limitsForm").reportValidity()) return;
  const s = { ...model.settings };
  keys.forEach((k) => (s[k] = $(k).valueAsNumber));
  if (toggle) s.limitsEnabled = !s.limitsEnabled;
  editing = false;
  send(s);
}
$("limitsForm").onsubmit = (e) => {
  e.preventDefault();
  applyLimits(false);
};
$("enable").onclick = () => applyLimits(true);
function options() {
  const s = model.settings;
  document
    .querySelectorAll(".switch")
    .forEach((b) => b.setAttribute("aria-checked", s[b.id]));
  $("version").textContent =
    "Версия приложения " + model.version + "　·　Windows x64";
  if ($("theme").dataset.mode !== s.themeMode) {
    $("theme").dataset.mode = s.themeMode;
    drawGroup("theme", ["Тёмная", "Светлая"], +(s.themeMode === "light"), (i) =>
      send({ ...model.settings, themeMode: i ? "light" : "dark" }),
    );
  }
  if (!editing) keys.forEach((k) => ($(k).value = s[k]));
  $("enable").textContent = s.limitsEnabled ? "Отключить" : "Включить";
  $("enable").disabled = !model.online;
  $("limitInfo").textContent = !model.online
    ? "Служба недоступна"
    : s.limitsEnabled
      ? "Ограничение включено"
      : "Ограничение выключено";
  [0, 3].forEach((n, i) => {
    const used = sum(model.summary[n]),
      pct = (used / 1073741824 / s[keys[i + 2]]) * 100;
    $("used" + (i + 2)).innerHTML =
      "<small>Использовано " +
      data(used) +
      " · " +
      num(pct) +
      '%</small><div class="bar"><i style="width:' +
      Math.min(100, pct) +
      '%"></i></div>';
  });
}
function draw() {
  if (!model) return;
  const m = model,
    s = m.settings,
    used = sum(m.summary[3]),
    pct = (used / 1073741824 / s.monthlyLimit) * 100;
  document.documentElement.classList.toggle("light", s.themeMode === "light");
  $("mode").textContent =
    s.limitsEnabled && m.online ? "лимит активен" : "мониторинг";
  $("quota").innerHTML =
    '<div class="ring" style="--pct:' +
    Math.min(pct, 100) +
    '%"><div>' +
    Math.min(999, Math.round(pct)) +
    "%</div></div><div><span>Лимит месяца</span><b>" +
    data(used) +
    "</b><small>из " +
    num(s.monthlyLimit, 3) +
    " ГБ</small></div>";
  $("subtitle").textContent = [
    "Сессия с " +
      m.since +
      "　·　↓ " +
      data(m.session[0]) +
      "　↑ " +
      data(m.session[1]),
    "Скорость соединения и объём по календарю",
    "Трафик по приложениям за выбранный период",
    "Скорость канала и объём трафика",
    "Запуск, уведомления и оформление",
  ][page];
  const status =
    page === 0 || page === 1
      ? !m.net
        ? "Нет данных"
        : m.adapters.length
          ? "В эфире"
          : "Нет сети"
      : !m.online
        ? "Нет связи со службой"
        : page === 2 && !m.driver
          ? "Нет WinDivert"
          : page === 3
            ? s.limitsEnabled
              ? "Лимит включён"
              : "Лимит выключен"
            : "Служба активна";
  $("status").innerHTML =
    '<span class="badge ' +
    (status.startsWith("Нет") ? "warn" : "") +
    '">' +
    status +
    "</span>" +
    (page === 0
      ? '<button class="primary" id="edit">Ограничения</button>'
      : "");
  if ($("edit")) $("edit").onclick = () => navigate(3);
  [dashboard, graphs, applications, options, options][page]();
}
let firstFramePending = true;
window.receive = (m) => {
  model = m;
  draw();
  if (firstFramePending && !document.hidden) {
    firstFramePending = false;
    requestAnimationFrame(() => requestAnimationFrame(() => {
      const area = document.querySelector("section:not([hidden])");
      if (!document.hidden && area?.clientWidth && area.clientHeight && $("quota").childElementCount) {
        send("painted");
      } else {
        firstFramePending = true;
      }
    }));
  }
  if (m.notice) {
    $("toast").textContent = m.notice;
    $("toast").hidden = false;
    clearTimeout(toast);
    toast = setTimeout(() => ($("toast").hidden = true), 3500);
  }
};
$("reset").onclick = () => $("confirm").showModal();
$("cancel").onclick = () => $("confirm").close();
$("erase").onclick = () => {
  $("confirm").close();
  send("reset");
};
for (const id of ["quit", "logs", "export"]) $(id).onclick = () => send(id);
window.onresize = draw;
navigate(0);
send("ready");
