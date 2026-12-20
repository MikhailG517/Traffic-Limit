"use strict";
const $ = (id) => document.getElementById(id);
const pages = ["Обзор", "Графики", "Приложения", "Ограничения", "Настройки"];
const icons = ["overview", "graphs", "apps", "speed", "settings"];
const colors = ["var(--down)", "#8fb0ff", "var(--purple)", "var(--green)"];
const filters = ["За час", "Сегодня", "Вчера", "За месяц", "Весь трафик"];
const groups = ["Сегодня", "Вчера", "Неделя", "Месяц", "Год"];
const columns = [
  "Приложение",
  "↓ Скорость",
  "↑ Скорость",
  "Входящий",
  "Исходящий",
  "Всего",
];
const sum = (b) => b[0] + b[1];
const num = (n, d = 1) =>
  n.toLocaleString("ru-RU", { maximumFractionDigits: d });
const data = (bytes) => {
  const mb = bytes / 1048576;
  if (mb >= 1024) return (mb / 1024).toFixed(1) + " ГБ";
  if (bytes > 0 && mb < 0.05) return num(bytes / 1024, 2) + " КБ";
  return mb.toFixed(mb >= 100 ? 0 : 1) + " МБ";
};
const rate = (n) =>
  n >= 1
    ? n.toFixed(n >= 10 ? 1 : 2) + " Мбит/с"
    : (n * 1000).toFixed(n >= 0.1 ? 0 : 1) + " Кбит/с";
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
// Google Material Icons Round glyph outlines converted to SVG. See assets/fonts/MaterialIcons-LICENSE.txt.
const shapes = {
  overview:
    "M192 64H107C83 64 64 83 64 107V405C64 429 83 448 107 448H192C215 448 235 429 235 405V107C235 83 215 64 192 64ZM320 64H405C429 64 448 83 448 107V213C448 237 429 256 405 256H320C297 256 277 237 277 213V107C277 83 297 64 320 64ZM448 341V405C448 429 429 448 405 448H320C297 448 277 429 277 405V341C277 318 297 299 320 299H405C429 299 448 318 448 341Z",
  graphs:
    "M448 341C417 341 400 311 407 288L331 212C325 214 315 214 309 212L255 266C262 289 244 320 213 320C182 320 165 289 172 266L75 169C52 176 21 159 21 128C21 105 41 85 64 85C95 85 112 116 105 139L202 236C209 234 218 234 224 236L279 182C272 159 289 128 320 128C351 128 368 159 361 182L437 257C460 250 491 268 491 299C491 322 471 341 448 341ZM320 320 340 364 384 384 340 404 320 448 300 404 256 384 300 364 320 320ZM75 277 85 320 128 331 85 341 75 384 64 341 21 331 64 320 75 277Z",
  apps: "M85 341H171V427H85V341ZM213 85H299V171H213V85ZM85 85H171V171H85V85ZM85 213H171V299H85V213ZM213 213H299V299H213V213ZM341 427V341H427V427H341ZM213 341H299V427H213V341ZM341 213H427V299H341V213ZM341 85H427V171H341V85Z",
  speed:
    "M415 299C411 292 410 284 414 277C419 265 423 252 425 239C430 204 425 169 410 138C406 131 399 126 391 127H121C113 126 106 131 102 138C74 194 80 262 116 313C153 364 215 391 277 383C293 381 308 377 322 371C329 367 337 368 344 372C350 377 354 384 353 392C352 400 347 407 340 410C256 446 157 424 96 355C35 286 25 186 71 107C79 94 93 85 108 85H404C419 85 433 93 441 107C474 165 478 235 452 296C449 303 442 308 435 309C427 309 419 305 415 299ZM226 243C209 227 209 200 226 183C243 166 270 166 286 183L407 364L226 243Z",
  settings:
    "M64 128C64 116 74 107 85 107H192V149H85C74 149 64 140 64 128ZM64 384C64 372 74 363 85 363H277V405H85C74 405 64 396 64 384ZM277 85V107H427C438 107 448 116 448 128C448 140 438 149 427 149H277V171C277 182 268 192 256 192C244 192 235 182 235 171V85C235 74 244 64 256 64C268 64 277 74 277 85ZM149 299V277H85C74 277 64 268 64 256C64 244 74 235 85 235H149V213C149 202 159 192 171 192C182 192 192 202 192 213V299C192 310 182 320 171 320C159 320 149 310 149 299ZM448 256C448 268 438 277 427 277H235V235H427C438 235 448 244 448 256ZM341 320C353 320 363 330 363 341V363H427C438 363 448 372 448 384C448 396 438 405 427 405H363V427C363 438 353 448 341 448C330 448 320 438 320 427V341C320 330 330 320 341 320Z",
  today:
    "M405 448H384V469C384 481 374 491 363 491C351 491 341 481 341 469V448H171V469C171 481 161 491 149 491C138 491 128 481 128 469V448H107C83 448 64 429 64 405V107C64 83 83 64 107 64H405C429 64 448 83 448 107V405C448 429 429 448 405 448ZM384 107H128C116 107 107 116 107 128V341H405V128C405 116 396 107 384 107ZM171 299H235C246 299 256 289 256 277V213C256 202 246 192 235 192H171C159 192 149 202 149 213V277C149 289 159 299 171 299Z",
  history:
    "M283 448C174 451 85 364 85 256H47C38 256 33 244 40 238L99 178C103 174 110 174 114 178L174 238C180 244 176 256 166 256H128C128 339 196 406 279 405C359 404 426 337 427 258C428 175 361 107 277 107C243 107 211 118 186 138C177 145 166 144 158 137C149 128 150 112 160 105C192 79 233 64 277 64C385 64 472 153 469 262C467 362 383 445 283 448ZM272 341C263 341 256 334 256 325V247C256 239 260 232 266 228L333 189C341 185 351 187 355 195C359 202 357 212 349 217L288 253V326C288 334 281 341 272 341Z",
  week: "M405 427H384V448C384 460 374 469 363 469C351 469 341 460 341 448V427H171V448C171 460 161 469 149 469C138 469 128 460 128 448V427H107C83 427 64 407 64 384V85C64 62 83 43 107 43H405C429 43 448 62 448 85V384C448 407 429 427 405 427ZM405 107C405 95 396 85 384 85H128C116 85 107 95 107 107V320H405V107ZM149 277H192V235H149V277ZM235 277H277V235H235V277ZM320 277H363V235H320V277Z",
  month:
    "M363 469C351 469 341 460 341 448V427H171V448C171 460 161 469 149 469C138 469 128 460 128 448V427H107C83 427 64 407 64 384V85C64 62 83 43 107 43H405C429 43 448 62 448 85V384C448 407 429 427 405 427H384V448C384 460 374 469 363 469ZM405 85H107V299H405V85ZM235 235C235 246 244 256 256 256C268 256 277 246 277 235C277 223 268 213 256 213C244 213 235 223 235 235ZM149 235C149 246 159 256 171 256C182 256 192 246 192 235C192 223 182 213 171 213C159 213 149 223 149 235ZM320 235C320 246 330 256 341 256C353 256 363 246 363 235C363 223 353 213 341 213C330 213 320 223 320 235ZM235 149C235 161 244 171 256 171C268 171 277 161 277 149C277 138 268 128 256 128C244 128 235 138 235 149ZM149 149C149 161 159 171 171 171C182 171 192 161 192 149C192 138 182 128 171 128C159 128 149 138 149 149ZM320 149C320 161 330 171 341 171C353 171 363 161 363 149C363 138 353 128 341 128C330 128 320 138 320 149Z",
  down: "M390 207C382 215 369 215 360 207L277 124V448C277 460 268 469 256 469C244 469 235 460 235 448V124L152 207C144 215 130 215 122 207C113 199 113 185 122 177L241 58C249 49 263 49 271 58L390 177C399 185 399 199 390 207Z",
  up: "M122 305C130 297 144 297 152 305L235 388V64C235 52 244 43 256 43C268 43 277 52 277 64V388L360 305C368 297 382 297 390 305C399 313 399 327 390 335L271 454C263 463 249 463 241 454L122 335C113 327 113 313 122 305Z",
  autostart:
    "M342 363 341 427C341 438 332 448 320 448C308 448 299 438 299 427V363H213V427C213 438 204 448 192 448C180 448 171 438 171 427V363H170C147 363 128 343 128 320V221C128 209 132 199 140 191L203 128V85C203 74 212 64 224 64H288C300 64 309 74 309 85V128L372 190C380 198 384 209 384 221V320C384 344 365 363 342 363Z",
  traySpeed:
    "M341 149V277C341 289 332 299 320 299C308 299 299 289 299 277V149H260C251 149 246 138 253 131L313 72C317 68 323 68 328 72L387 131C394 138 389 149 380 149H341ZM185 441 125 381C118 374 123 363 132 363H171V235C171 223 180 213 192 213C204 213 213 223 213 235V363H252C261 363 266 374 259 381L199 441C195 445 189 445 185 441Z",
  limitNotifications:
    "M384 171V277C384 343 349 398 288 412V427C288 444 273 459 256 459C238 459 224 444 224 427V412C163 398 128 343 128 277V171L100 143C87 130 96 107 115 107H396C415 107 425 130 411 143L384 171ZM256 43C279 43 298 62 298 85H213C213 62 232 43 256 43ZM144 411C153 419 154 433 145 442C137 450 124 450 115 442C79 409 54 364 46 313C44 300 54 288 67 288C77 288 86 295 88 306C94 347 115 384 144 411ZM397 442C388 450 375 450 367 442C358 433 359 419 368 411C397 384 418 347 424 306C426 296 435 288 445 288C458 288 468 300 466 313C458 364 433 409 397 442Z",
  diagnostics:
    "M405 341H367C357 358 344 372 328 383L348 403C356 411 356 425 348 433C339 441 326 441 318 433L286 402C276 404 266 405 256 405C246 405 236 404 226 402L194 433C186 441 173 441 164 433C156 425 156 411 164 403L184 383C168 372 155 358 145 341H107C95 341 85 332 85 320C85 308 95 299 107 299H130C129 292 128 285 128 277V256H107C95 256 85 246 85 235C85 223 95 213 107 213H128V192C128 185 129 178 130 171H107C95 171 85 161 85 149C85 138 95 128 107 128H145C167 90 209 64 256 64C303 64 345 90 367 128H405C417 128 427 138 427 149C427 161 417 171 405 171H382C383 178 384 185 384 192V213H405C417 213 427 223 427 235C427 246 417 256 405 256H384V277C384 285 383 292 382 299H405C417 299 427 308 427 320C427 332 417 341 405 341ZM277 171H235C223 171 213 180 213 192C213 204 223 213 235 213H277C289 213 299 204 299 192C299 180 289 171 277 171ZM277 256H235C223 256 213 266 213 277C213 289 223 299 235 299H277C289 299 299 289 299 277C299 266 289 256 277 256Z",
  autoPauseAtLimit:
    "M171 107C194 107 213 126 213 149V363C213 386 194 405 171 405C147 405 128 386 128 363V149C128 126 147 107 171 107ZM299 363V149C299 126 318 107 341 107C365 107 384 126 384 149V363C384 386 365 405 341 405C318 405 299 386 299 363Z",
  palette:
    "M256 469C138 469 43 374 43 256C43 138 138 43 256 43C285 43 309 67 309 96C309 109 304 122 296 132C294 134 293 136 293 139C293 145 298 149 304 149H341C412 149 469 207 469 277C469 383 374 469 256 469ZM373 235C356 235 341 249 341 267C341 284 356 299 373 299C391 299 405 284 405 267C405 249 391 235 373 235ZM309 320C292 320 277 334 277 352C277 370 292 384 309 384C327 384 341 370 341 352C341 334 327 320 309 320ZM107 267C107 284 121 299 139 299C156 299 171 284 171 267C171 249 156 235 139 235C121 235 107 249 107 267ZM235 352C235 334 220 320 203 320C185 320 171 334 171 352C171 370 185 384 203 384C220 384 235 370 235 352Z",
  power:
    "M256 448C244 448 235 438 235 427V256C235 244 244 235 256 235C268 235 277 244 277 256V427C277 438 268 448 256 448ZM366 387C357 379 358 366 365 357C390 332 404 298 405 260C407 178 340 108 258 107C175 106 107 173 107 256C107 295 122 331 147 358C154 366 154 379 146 387C138 396 124 395 116 387C85 354 65 310 64 262C61 157 146 67 250 64C359 61 448 148 448 256C448 307 428 352 396 387C388 395 374 396 366 387Z",
  folder:
    "M427 384H256L226 414C218 422 207 427 196 427H85C62 427 43 407 43 384V128C43 105 62 85 85 85H427C450 85 469 105 469 128V341C469 365 450 384 427 384ZM405 128H107C95 128 85 138 85 149V320C85 332 95 341 107 341H405C417 341 427 332 427 320V149C427 138 417 128 405 128Z",
  save: "M405 235V128C405 116 396 107 384 107H128C116 107 107 116 107 128V235C107 246 97 256 85 256C74 256 64 246 64 235V107C64 83 83 64 107 64H405C429 64 448 83 448 107V235C448 246 438 256 427 256C415 256 405 246 405 235ZM277 242 317 282C326 290 339 290 348 282C356 273 356 260 348 252L271 175C263 167 249 167 241 175L164 252C156 260 156 273 164 282C173 290 186 290 194 282L235 242V427C235 438 244 448 256 448C268 448 277 438 277 427V242Z",
  reset:
    "M256 405V444C256 453 244 458 238 451L178 391C174 387 174 381 178 376L238 317C244 310 256 315 256 324V363C327 363 384 305 384 235C384 177 345 128 292 112C283 109 277 101 277 92C277 78 291 67 304 71C375 92 427 157 427 235C427 329 350 405 256 405ZM128 235C128 263 137 290 153 311C160 320 159 332 151 339C143 348 127 347 119 337C98 308 85 273 85 235C85 157 137 92 208 71C221 67 235 78 235 92C235 101 229 109 220 112C167 128 128 177 128 235Z",
  play: "M230 173 330 247C336 252 336 260 330 265L230 339C223 345 213 339 213 331V181C213 173 223 167 230 173ZM256 469C138 469 43 374 43 256C43 138 138 43 256 43C374 43 469 138 469 256C469 374 374 469 256 469ZM256 85C162 85 85 162 85 256C85 350 162 427 256 427C350 427 427 350 427 256C427 162 350 85 256 85Z",
  pause:
    "M213 171C225 171 235 180 235 192V320C235 332 225 341 213 341C202 341 192 332 192 320V192C192 180 202 171 213 171ZM256 469C138 469 43 374 43 256C43 138 138 43 256 43C374 43 469 138 469 256C469 374 374 469 256 469ZM256 85C162 85 85 162 85 256C85 350 162 427 256 427C350 427 427 350 427 256C427 162 350 85 256 85ZM299 171C310 171 320 180 320 192V320C320 332 310 341 299 341C287 341 277 332 277 320V192C277 180 287 171 299 171Z",
  minimize:
    "M384 235H128C116 235 107 244 107 256C107 268 116 277 128 277H384C396 277 405 268 405 256C405 244 396 235 384 235Z",
  maximize:
    "M384 427H128C105 427 85 407 85 384V128C85 105 105 85 128 85H384C407 85 427 105 427 128V384C427 407 407 427 384 427ZM363 128H149C138 128 128 138 128 149V363C128 374 138 384 149 384H363C374 384 384 374 384 363V149C384 138 374 128 363 128Z",
  restore:
    "M43 405C31 405 21 396 21 384V64C21 41 41 21 64 21H384C396 21 405 31 405 43C405 54 396 64 384 64H85C74 64 64 74 64 85V384C64 396 54 405 43 405ZM448 491H149C126 491 107 471 107 448V149C107 126 126 107 149 107H448C471 107 491 126 491 149V448C491 471 471 491 448 491ZM427 149H171C159 149 149 159 149 171V427C149 438 159 448 171 448H427C438 448 448 438 448 427V171C448 159 438 149 427 149Z",
  hide: "M390 390C382 399 369 399 360 390L256 286L152 390C143 399 130 399 122 390C113 382 113 369 122 360L226 256L122 152C113 143 113 130 122 122C130 113 143 113 152 122L256 226L360 122C369 113 382 113 390 122C399 130 399 143 390 152L286 256L390 360C399 368 399 382 390 390Z",
};
const icon = (name) =>
  `<svg aria-hidden="true" viewBox="0 0 512 512"><path transform="translate(0 512) scale(1 -1)" d="${shapes[name]}"/></svg>`;
const badge = (name) => `<div class="icon">${icon(name)}</div>`;
document
  .querySelectorAll("[data-icon]")
  .forEach((el) => el.insertAdjacentHTML("afterbegin", icon(el.dataset.icon)));
for (const id of ["minimize", "maximize", "hide", "reset"]) {
  $(id).innerHTML = icon(id);
  if (id !== "reset") $(id).onclick = () => send("frame:" + id);
}
window.setMaximized = (maximized) => {
  if (document.body.classList.contains("maximized") === maximized) return;
  document.body.classList.toggle("maximized", maximized);
  const el = $("maximize");
  el.innerHTML = icon(maximized ? "restore" : "maximize");
  el.title = maximized ? "Восстановить" : "Развернуть";
  el.setAttribute("aria-label", el.title);
};
for (const el of [$("drag"), document.querySelector(".brand")]) {
  let start;
  el.onpointerdown = (e) => {
    if (e.button === 0) start = [e.screenX, e.screenY];
  };
  el.onpointerup = el.onpointercancel = () => {
    start = null;
  };
  el.onpointermove = (e) => {
    if (
      start &&
      e.buttons & 1 &&
      Math.hypot(e.screenX - start[0], e.screenY - start[1]) >= 4
    ) {
      start = null;
      send("frame:drag");
    }
  };
}
$("drag").ondblclick = () => send("frame:maximize");
for (const side of [
  "left",
  "right",
  "top",
  "bottom",
  "topLeft",
  "topRight",
  "bottomLeft",
  "bottomRight",
]) {
  const edge = document.createElement("div");
  edge.className = side;
  edge.onpointerdown = (e) => {
    if (e.button === 0) send("frame:" + side);
  };
  $("edges").append(edge);
}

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
      `<button data-page="${i}" title="${n}">${icon(icons[i])}<span>${n}</span></button>`,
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
  if (i === 2) firewall({ op: "list" });
  document.querySelector("nav").style.setProperty("--index", i);
  document.querySelector("h1").textContent = pages[i];
  document
    .querySelectorAll("section")
    .forEach((el, j) => (el.hidden = j !== i));
  document
    .querySelectorAll("nav button")
    .forEach((el, j) => el.classList.toggle("active", i === j));
  document.querySelector("main").scrollTop = 0;
  syncMotion();
  draw();
}
document
  .querySelectorAll("[data-page]")
  .forEach((b) => (b.onclick = () => navigate(+b.dataset.page)));
drawGroup("filters", filters, period, (i) => {
  period = i;
  $("rows").scrollTop = 0;
});
drawGroup(
  "periods",
  ["Сутки", "Неделя", "Месяц", "Год"],
  0,
  (i) => (chart = [0, 2, 3, 4][i]),
);
drawGroup("windows", ["5 минут", "1 час"], span, (i) => (span = i));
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
function niceScale(n, chart = false) {
  const base = 10 ** Math.floor(Math.log10(n));
  return (
    base *
    (chart ? [1, 2, 2.5, 5, 10] : [1, 2, 5, 10]).find((v) => v * base >= n)
  );
}
const streams = [
  "M0 34 C60 10 110 54 170 32 S290 8 340 30 S390 44 400 36",
  "M0 26 C50 46 120 14 180 30 S280 50 330 26 S380 18 400 24",
  "M0 40 C70 30 130 46 200 38 S300 22 350 38 S385 40 400 42",
];
function buildGauge() {
  const polar = (r, a) => [140 + Math.cos(a) * r, 140 + Math.sin(a) * r];
  let svg = '<svg class="dial" viewBox="0 0 280 280" fill="none">';
  for (let i = 0; i <= 40; i++) {
    const a = Math.PI * (0.75 + (1.5 * i) / 40);
    svg += `<path d="M${polar(132, a)} L${polar(i % 5 ? 135 : 139, a)}" stroke="var(--muted)" stroke-width="1.4" opacity=".55"/>`;
  }
  svg +=
    '<circle class="orbit" cx="140" cy="140" r="82" stroke="var(--border)" pathLength="12" stroke-dasharray="3 1"/><circle class="dot" cx="222" cy="140" r="2.5" fill="var(--purple)"/>';
  for (const [r, color, stroke] of [
    [122, "down", 12],
    [100, "up", 8],
  ]) {
    const path = `M${polar(r, 0.75 * Math.PI)} A${r} ${r} 0 1 1 ${polar(r, 2.25 * Math.PI)}`;
    svg += `<defs><linearGradient id="tint-${color}" x1="0" x2="0" y1="1" y2="0"><stop stop-color="var(--${color})" stop-opacity=".35"/><stop offset=".75" stop-color="var(--${color})"/></linearGradient></defs>
    <g stroke-width="${stroke}" stroke-linecap="round">
    <path d="${path}" stroke="var(--soft)"/>
    <path id="arc-${color}" pathLength="1" stroke-dasharray="1" stroke-dashoffset="1" d="${path}" class="arc ${color}" stroke="url(#tint-${color})"/>
    <circle id="tip-${color}" class="tip" cx="${140 + r}" cy="140" r="${stroke * 0.45}" fill="white"/></g>`;
  }
  const flows = streams
    .map(
      (
        path,
        i,
      ) => `<g class="${i === 1 ? "up" : "down"}"><path d="${path}" stroke="currentColor" vector-effect="non-scaling-stroke" opacity=".18" fill="none"/>
 ${Array.from({ length: 6 }, (_, j) => `<circle r="2" fill="currentColor" opacity=".65"><animateMotion path="${path}" dur="5s" begin="-${((j + i * 0.17) * 5) / 6}s" keyPoints="${i === 1 ? "1;0" : "0;1"}" keyTimes="0;1" calcMode="linear" repeatCount="indefinite"/></circle>`).join("")}</g>`,
    )
    .join("");
  $("meter").innerHTML =
    `<svg class="flow" viewBox="0 0 400 60" preserveAspectRatio="none">${flows}</svg>${svg}</svg><div id="readout"></div>`;
}
// Pause SVG motion when the page is hidden or the dashboard is inactive.
function syncMotion() {
  const paused =
    document.hidden || matchMedia("(prefers-reduced-motion: reduce)").matches;
  document.querySelectorAll(".brand svg,.flow").forEach((svg) => {
    if (paused || (page !== 0 && svg.classList.contains("flow")))
      svg.pauseAnimations();
    else svg.unpauseAnimations();
  });
}
document.addEventListener("visibilitychange", syncMotion);
function meter() {
  if (!$("readout")) {
    buildGauge();
    syncMotion();
  }
  const scale = niceScale(
    Math.max(1, ...samples(300).map((p) => Math.max(...p[1])), ...model.speed),
  );
  $("readout").innerHTML =
    model.speed
      .map((n, i) => {
        const color = i ? "up" : "down",
          frac = Math.min(1, n / scale),
          [digits, units] = rate(n).split(" ");
        const arc = $("arc-" + color),
          tip = $("tip-" + color);
        arc.style.strokeDashoffset = 1 - frac;
        tip.style.transform = `rotate(${135 + 270 * frac}deg)`;
        tip.style.opacity = arc.style.opacity = frac ? 1 : 0;
        return `<div class="caption ${color}">${icon(color)}${i ? "Отдача" : "Загрузка"}</div><div class="reading"><b>${digits}</b> ${units}</div>`;
      })
      .join("<hr>") + `<small>шкала ${rate(scale)}</small>`;
}
const pad = (n) => String(n).padStart(2, "0");
const dateText = (t) => pad(t.getDate()) + "." + pad(t.getMonth() + 1);
function calendar() {
  const now = new Date(model.history.at(-1)?.[0] ?? Date.now());
  const back = (n) =>
    new Date(now.getFullYear(), now.getMonth(), now.getDate() - n);
  return { now, yesterday: back(1), monday: back((now.getDay() + 6) % 7) };
}

// Retain both directional peaks for each of the 300 time buckets.
function downsample(points, seconds) {
  if (points.length <= 300) return points;
  const start = points.at(-1)[0] - seconds * 1000;
  const result = [];
  let last = -1;
  for (const [t, b] of points) {
    const bucket = Math.min(
      299,
      Math.floor(((t - start) * 300) / (seconds * 1000)),
    );
    if (bucket !== last) result.push([t, b]);
    else {
      const prev = result.at(-1)[1];
      result[result.length - 1] = [
        t,
        [Math.max(prev[0], b[0]), Math.max(prev[1], b[1])],
      ];
    }
    last = bucket;
  }
  return result;
}
function plot(id, points, seconds, index) {
  if (seconds) points = downsample(points, seconds);
  const area = $(id),
    w = area.clientWidth,
    h = area.clientHeight,
    line = seconds > 0;
  area.onpointermove = area.onpointerleave = null;
  if (w < 90 || h < 36) return;
  if (
    (line && points.length < 2 && id === "speed") ||
    (!line && !points.some(sum) && id === "volume")
  ) {
    area.innerHTML = `<div class="empty">${line ? "Скорость появится через пару секунд" : "За этот период трафик ещё не учтён"}</div>`;
    return;
  }
  const left = w > 400 ? (line ? 78 : 70) : 57,
    bottom = h - 20,
    width = w - left - 12,
    height = bottom - 7,
    unit = line ? 0.001 : 1048576,
    peak = Math.max(
      0,
      ...points.map((b) => (line ? Math.max(...b[1]) : sum(b))),
    ),
    top = unit * niceScale(Math.max(line ? 100 : 1, (peak * 1.1) / unit), true),
    { now, yesterday, monday } = calendar();
  let svg = `<svg viewBox="0 0 ${w} ${h}">`;
  const divisions = height < 50 ? 2 : 4;
  for (let i = 1; i < divisions; i++) {
    const y = bottom - (i * height) / divisions,
      value = (top * i) / divisions;
    svg += `<path d="M${left} ${y}h${width}" stroke="var(--border)" stroke-dasharray="4 4"/><text y="${y + 3}" x="0">${line ? rate(value) : data(value)}</text>`;
  }
  const tick = (x, label, active = false) =>
    `<text x="${x}" y="${h - 3}" text-anchor="middle" class="${active ? "current" : ""}">${label}</text>`;
  const hits = [];
  if (line) {
    const end = now.getTime(),
      start = end - seconds * 1000;
    const step = (seconds === 300 ? 60 : 600) * 1000;
    for (let t = Math.ceil(start / step) * step; t <= end; t += step) {
      const x = left + ((t - start) * width) / (seconds * 1000);
      if (x > w - 16 || x < left + 6) continue;
      svg +=
        `<path d="M${x} 7V${bottom}" stroke="var(--border)" opacity=".45"/>` +
        tick(
          x,
          new Date(t).toLocaleTimeString("ru-RU", {
            hour: "2-digit",
            minute: "2-digit",
          }),
        );
    }
    const segments = [];
    let last;
    for (const [t, b] of points) {
      const x = left + ((t - start) * width) / (seconds * 1000);
      if (!last || t - last > Math.max(6000, seconds * 10)) segments.push([]);
      segments.at(-1).push([x, b]);
      last = t;
      hits.push([x, new Date(t).toLocaleTimeString("ru-RU"), ...b.map(rate)]);
    }
    for (const dir of [0, 1]) {
      const color = dir ? "up" : "down",
        grad = id + dir;
      svg += `<defs><linearGradient id="${grad}" x2="0" y2="1"><stop stop-color="var(--${color})" stop-opacity=".30"/><stop offset="1" stop-color="var(--${color})" stop-opacity="0"/></linearGradient></defs>`;
      for (const segment of segments) {
        let path = "",
          px,
          py;
        for (const [x, b] of segment) {
          const y = bottom - (height * b[dir]) / top;
          if (!path) path = `M${x.toFixed(1)},${y.toFixed(1)}`;
          else {
            const k = (x - px) * 0.18;
            path += `C${(px + k).toFixed(1)},${py.toFixed(1)} ${(x - k).toFixed(1)},${y.toFixed(1)} ${x.toFixed(1)},${y.toFixed(1)}`;
          }
          px = x;
          py = y;
        }
        svg += `<path d="${path}L${segment.at(-1)[0]},${bottom} L${segment[0][0]},${bottom}Z" fill="url(#${grad})"/><path d="${path}" stroke="var(--${color})" stroke-width="2.4" fill="none" stroke-linejoin="round"/>`;
      }
    }
  } else {
    const step = width / points.length,
      bw = Math.min(34, 0.62 * step);
    const current = [
      now.getHours(),
      -1,
      (now.getDay() + 6) % 7,
      now.getDate() - 1,
      now.getMonth(),
    ][index];
    const every = [3, 3, 1, 3, 1][index];
    points.forEach((b, i) => {
      const x = left + (i + 0.5) * step;
      const day = new Date(monday);
      day.setDate(day.getDate() + i);
      const label =
        index < 2
          ? pad(i)
          : index === 2
            ? ["Пн", "Вт", "Ср", "Чт", "Пт", "Сб", "Вс"][i]
            : index === 3
              ? String(i + 1)
              : [
                  "янв",
                  "фев",
                  "мар",
                  "апр",
                  "май",
                  "июн",
                  "июл",
                  "авг",
                  "сен",
                  "окт",
                  "ноя",
                  "дек",
                ][i];
      if (i % every === 0 || i === current)
        svg += tick(x, label, i === current);
      const title =
        index < 2
          ? `${dateText(index ? yesterday : now)}, ${label}:00–${pad((i + 1) % 24)}:00`
          : index === 2
            ? label + ", " + dateText(day)
            : index === 3
              ? label + " " + now.toLocaleString("ru", { month: "short" })
              : label + " " + now.getFullYear();
      hits.push([x, title, ...b.map(data), data(sum(b))]);
      if (i === current)
        svg += `<rect x="${x - bw / 2}" y="7" width="${bw}" height="${height}" rx="${bw / 3}" fill="var(--blue)" opacity=".08"/>`;
      let y = bottom;
      b.forEach((n, j) => {
        const size = (n * height) / top;
        y -= size;
        svg += `<rect x="${x - bw / 2}" y="${y}" width="${bw}" height="${size}" rx="2" fill="var(--${j ? "up" : "down"})" />`;
      });
    });
  }
  area.innerHTML = svg + '</svg><div class="hint" hidden></div>';
  const hint = area.lastElementChild;
  area.onpointermove = (e) => {
    const x = e.clientX - area.getBoundingClientRect().left;
    if (x < left || !hits.length) {
      hint.hidden = true;
      return;
    }
    const [pos, title, d, u, total] = hits.reduce((a, b) =>
      Math.abs(a[0] - x) < Math.abs(b[0] - x) ? a : b,
    );
    hint.innerHTML = `${title}<div class="down">↓ ${d}</div><div class="up">↑ ${u}</div>${total ? "Всего " + total : ""}`;
    hint.hidden = false;
    hint.style.left =
      Math.max(0, Math.min(w - hint.offsetWidth, pos + 8)) + "px";
  };
  area.onpointerleave = () => (hint.hidden = true);
}
function samples(seconds) {
  const end = model.history.at(-1)?.[0] || 0;
  return model.history.filter((p) => end - p[0] < seconds * 1000);
}
function dashboard() {
  const { now, yesterday, monday } = calendar(),
    limit = model.settings.monthlyLimit,
    percent = (model.usage.monthly / 1073741824 / limit) * 100;
  const dates = [
    "с 00:00, " + dateText(now),
    dateText(yesterday),
    "с пн, " + dateText(monday),
    Math.min(999, Math.round(percent)) + "% от лимита " + num(limit, 3) + " ГБ",
  ];
  $("totals").innerHTML = model.summary
    .map(
      (
        b,
        i,
      ) => `<article class="card metric" style="--tone:${i === 3 && percent >= 100 ? "var(--up)" : colors[i]}">
 <div class="caption">${badge(["today", "history", "week", "month"][i])}${groups[i]}</div>
 <strong>${data(sum(b))}</strong><small>${dates[i]}</small>
 ${bar(b)}<div class="split">↓ ${data(b[0])}　↑ ${data(b[1])}</div></article>`,
    )
    .join("");
  $("adapter").textContent = model.adapters[0] || "";
  meter();
  plot("quick", samples(300), 300);
  plot("today", model.charts[0], 0, 0);
}
function graphs() {
  const seconds = span ? 3600 : 300,
    pts = samples(seconds),
    bars = model.charts[chart],
    { now, monday } = calendar();
  const fig = (title, value, color = "") =>
    `<div><small>${title}</small><b class="${color}">${value}</b></div>`;
  const total = bars.reduce((a, b) => [a[0] + b[0], a[1] + b[1]], [0, 0]);
  $("volumeHeading").textContent =
    "Объём трафика · " +
    [
      "сегодня по часам",
      "вчера по часам",
      "с " + dateText(monday),
      now.toLocaleString("ru", { month: "long" }) + " " + now.getFullYear(),
      now.getFullYear() + " год",
    ][chart];
  $("peaks").innerHTML = ["Сейчас ↓", "Сейчас ↑", "Пик ↓", "Пик ↑"]
    .map((label, i) =>
      fig(
        label,
        rate(
          i < 2 ? model.speed[i] : Math.max(0, ...pts.map((p) => p[1][i % 2])),
        ),
        i % 2 ? "up" : "down",
      ),
    )
    .join("");
  $("amount").innerHTML =
    fig("Всего", data(sum(total))) +
    fig("Загрузка", data(total[0]), "down") +
    fig("Отдача", data(total[1]), "up");
  plot("speed", pts, seconds);
  plot("volume", bars, 0, chart);
}

$("search").oninput = () => {
  if (model) applications();
};
let selected = "",
  pending = false,
  rules = [],
  ruleName = "",
  paths = [];
const isExe = (name) => /\.exe$/i.test(name);
const file = (path) => path.split("\\").pop().toLowerCase();
const hasRule = (name) =>
  rules.some(([path]) => file(path) === name.toLowerCase());

function buttons() {
  $("blockApp").disabled = pending || !isExe(selected);
  $("blockApp").textContent = hasRule(selected)
    ? "Блокировка…"
    : "Заблокировать";
  $("blockApp").title = selected
    ? isExe(selected)
      ? "Управление доступом к сети для " + selected
      : "Для блокировки нужен файл EXE"
    : "Выберите приложение в списке";
  $("allRules").textContent =
    "Блокировки" + (rules.length ? " · " + rules.length : "");
  $("allRules").disabled = pending;
}
function firewall(request) {
  if (pending) return;
  pending = true;
  buttons();
  $("ruleStatus").textContent =
    request.op === "list" || request.op === "select"
      ? "Проверяем правила…"
      : "Ожидание подтверждения…";
  $("ruleDialog")
    .querySelectorAll("button:not(#closeRules)")
    .forEach((b) => (b.disabled = true));
  send("firewall:" + JSON.stringify(request));
}
function openRules(name) {
  $("ruleItems").replaceChildren();
  $("browse").hidden = true;
  $("ruleTitle").textContent = name || "Блокировки";
  $("ruleDialog").showModal();
  firewall(name ? { op: "select", name } : { op: "list" });
}
$("blockApp").onclick = () => openRules(selected);
$("allRules").onclick = () => openRules("");
$("closeRules").onclick = () => $("ruleDialog").close();
$("browse").onclick = () => firewall({ op: "browse" });

function ruleState(index) {
  const [, complete, id] = rules[index];
  if (!complete)
    return "Неполная пара правил. Снимите и задайте блокировку заново";
  if (!model?.online) return "Нет связи со службой. Фильтры не подтверждены";
  const report = model.firewall;
  if (!report) return "Нет подтверждения от службы";
  if (report.error) return report.error;
  if (report.errors?.[id]) return report.errors[id];
  return report.verified?.includes(id)
    ? "Фильтры активны · IPv4 и IPv6"
    : "Фильтры ещё не подтверждены";
}
function syncRules() {
  $("ruleItems")
    .querySelectorAll("[data-rule]")
    .forEach((node) => {
      const i = +node.dataset.rule;
      node.textContent = ruleState(i);
      node.classList.toggle(
        "confirmed",
        !!(
          rules[i][1] &&
          model?.online &&
          model.firewall?.verified?.includes(rules[i][2])
        ),
      );
    });
}

window.firewallResult = (result) => {
  pending = false;
  rules = result.rules || [];
  paths = result.paths || [];
  ruleName = result.name || "";
  buttons();
  if (page === 2 && model) applications();
  $("ruleStatus").textContent = result.error || result.message || "";
  const list = $("ruleItems");
  list.replaceChildren();
  $("browse").hidden = !!result.error || !ruleName;
  $("browse").disabled = false;
  if (result.error) return;
  function entry(path, index, block) {
    const row = document.createElement("div");
    row.className = "line rule";
    const text = document.createElement("div");
    const status = document.createElement("small");
    if (block) status.textContent = "Выберите файл для блокировки";
    else status.dataset.rule = index;
    text.append(status, document.createTextNode(path));
    const action = document.createElement("button");
    action.textContent = block ? "Заблокировать" : "Разблокировать";
    action.className = block ? "danger" : "";
    action.onclick = () => firewall({ op: block ? "block" : "unblock", index });
    row.append(text, action);
    list.append(row);
  }
  rules.forEach(([path], i) => {
    if (!ruleName || file(path) === ruleName.toLowerCase())
      entry(path, i, false);
  });
  paths.forEach((path, i) => {
    if (!rules.some(([p]) => p.toLowerCase() === path.toLowerCase()))
      entry(path, i, true);
  });
  syncRules();
  if (
    ruleName &&
    hasRule(ruleName) &&
    paths.some(
      (path) => !rules.some(([p]) => p.toLowerCase() === path.toLowerCase()),
    )
  ) {
    $("ruleStatus").textContent +=
      " Другая копия программы не заблокирована. Проверьте путь к EXE.";
  }
  if (!list.childElementCount)
    list.textContent = ruleName
      ? "Программа не запущена или её путь недоступен. Выберите EXE вручную."
      : "Нет правил Traffic Limit";
};

function choose(row) {
  selected = row.dataset.name;
  for (const item of $("rows").querySelectorAll(".row")) {
    item.setAttribute("aria-selected", item === row);
    item.tabIndex = item === row ? 0 : -1;
  }
  row.focus({ preventScroll: true });
  buttons();
}
$("rows").onclick = (e) => {
  const row = e.target.closest(".row");
  if (row) choose(row);
};
$("rows").onkeydown = (e) => {
  const row = e.target.closest(".row");
  if (!row) return;
  const next = {
    ArrowDown: row.nextElementSibling,
    ArrowUp: row.previousElementSibling,
    Enter: row,
    " ": row,
  }[e.key];
  if (next) {
    e.preventDefault();
    choose(next);
    next.scrollIntoView({ block: "nearest" });
  }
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
  if (!items.some((x) => x.name === selected)) selected = "";
  buttons();
  const focus = $("rows").contains(document.activeElement);
  $("rows").innerHTML =
    items
      .map(({ name, meta, fields: f }, i) => {
        const color = [
          "#5b8cff",
          "#22d3ee",
          "#8b5cf6",
          "#ff5d8f",
          "#ffb547",
          "#2ee6a6",
        ][[...name].reduce((v, c) => v + c.charCodeAt(0), 0) % 6];
        const info =
          meta && period !== 2
            ? "PID " + meta[0] + " · " + meta[1] + " соед."
            : period === 2
              ? "Вчера"
              : "Нет соединений";
        const live = model.online && model.driver && period !== 2 && meta;
        return (
          `<div class="row" role="option" data-name="${esc(name)}" tabindex="${(selected ? selected === name : i === 0) ? 0 : -1}" aria-selected="${selected === name}">` +
          '<div class="app" style="--c:' +
          color +
          '"><div class="avatar">' +
          esc(name[0]?.toUpperCase() || "?") +
          '</div><div class="name" title="' +
          esc(name) +
          '">' +
          esc(name) +
          "<small>" +
          (hasRule(name) ? "Есть правило" : info) +
          '<span class="share"><i style="width:' +
          (100 * f[5]) / max +
          '%"></i></span></small></div></div><span class="down">' +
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
  if (focus)
    $("rows").querySelector('[tabindex="0"]')?.focus({ preventScroll: true });
  $("count").textContent = "Приложений · " + items.length;
  $("total").textContent =
    "Всего за период　" + data(items.reduce((v, x) => v + x.fields[5], 0));
}
function option(id, title, note) {
  return `<div class="line option">${badge(id)}<div class="grow"><b>${title}</b><small>${note}</small></div>
 <button type="button" role="switch" aria-label="${title}" class="switch" id="${id}"></button></div>`;
}
$("prefs").innerHTML =
  option(
    "autostart",
    "Запускать вместе с системой",
    "Запись создаётся в реестре Windows для текущего пользователя",
  ) +
  option(
    "traySpeed",
    "Показывать скорость в трее",
    "Tooltip иконки в системном трее обновляется каждую секунду",
  ) +
  option(
    "limitNotifications",
    "Уведомления о лимитах",
    "Показывать предупреждение при достижении лимита",
  ) +
  option(
    "diagnostics",
    "Диагностика",
    "Подробное логирование запуска, трея, лимита и скорости приложений",
  );
$("pause").innerHTML = option(
  "autoPauseAtLimit",
  "Автопауза при достижении лимита",
  "Остановить ограничение при достижении месячного лимита",
);
document.querySelectorAll(".switch").forEach(
  (b) =>
    (b.onclick = () => {
      if (model) send({ ...model.settings, [b.id]: !model.settings[b.id] });
    }),
);
const keys = ["downloadLimit", "uploadLimit", "dailyLimit", "monthlyLimit"];
const quotaColor = (p, normal = "var(--green)") =>
  p >= 100 ? "var(--up)" : p >= 80 ? "var(--amber)" : normal;
keys.forEach((key, i) => {
  const budget = i > 1,
    label = ["Входящая", "Исходящая", "Дневной лимит", "Месячный лимит"][i];
  const range = `<input type="range" id="range${i}" aria-label="${label}" min="${budget ? 1 : 0.1}" max="${budget ? 100 : 500}" step="${budget ? 1 : 0.1}">`;
  if (budget) {
    $("budgets").insertAdjacentHTML(
      "beforeend",
      `<div class="card"><div class="line">${badge(i === 2 ? "today" : "month")}<b class="grow">${label}</b>
  <label class="volumeInput"><input type="number" step="any" min=".001" max="1000000000" required aria-label="${label}, ГБ" id="${key}"> ГБ</label></div>
  <div id="used${i}"></div>${range}</div>`,
    );
  } else {
    $("sliders").insertAdjacentHTML(
      "beforeend",
      `<div class="line" style="--tone:var(--${i ? "up" : "down"})">${badge(i ? "up" : "down")}<b>${label}</b>${range}<output id="out${i}"></output></div>`,
    );
    $("rates").insertAdjacentHTML(
      "beforeend",
      `<label><span>${label}, Мбит/с</span><input type="number" step="any" min=".1" max="500000" required id="${key}">Мбит/с</label>`,
    );
  }
  const field = $(key),
    slider = $("range" + i);
  field.oninput = () => {
    editing = true;
    updateSliders();
  };
  slider.oninput = () => {
    field.value = slider.value;
    editing = true;
    updateSliders();
  };
  slider.onchange = field.onchange = () => applyLimits(false);
  field.onkeydown = (e) => {
    if (e.key === "Enter") {
      e.preventDefault();
      field.blur();
    }
  };
});
function updateSliders() {
  keys.forEach((key, i) => {
    const field = $(key),
      slider = $("range" + i);
    if (!field.validity.valid) return;
    const n = field.valueAsNumber;
    slider.value = n;
    slider.style.setProperty(
      "--filled",
      (100 * (slider.valueAsNumber - Number(slider.min))) /
        (Number(slider.max) - Number(slider.min)) +
        "%",
    );
    if (i < 2) {
      $("out" + i).textContent = n.toFixed(1) + " Мбит/с";
    } else {
      field.style.width = Math.max(2, field.value.length + 0.4) + "ch";
      const used = i === 2 ? model.usage.daily : model.usage.monthly,
        pct = Math.min(100, (used / 1073741824 / n) * 100);
      const area = $("used" + i);
      area.parentElement.style.setProperty("--tone", quotaColor(pct));
      area.innerHTML = `<div class="bar"><i style="width:${pct}%"></i></div><small>Использовано ${data(used)} · ${Math.round(pct)}%</small>`;
    }
  });
}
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
    .forEach((b) => b.setAttribute("aria-checked", !!s[b.id]));
  $("version").textContent =
    "Traffic Limit · Версия приложения " + model.version;
  if ($("theme").dataset.mode !== s.themeMode) {
    $("theme").dataset.mode = s.themeMode;
    drawGroup("theme", ["Тёмная", "Светлая"], +(s.themeMode === "light"), (i) =>
      send({ ...model.settings, themeMode: i ? "light" : "dark" }),
    );
  }
  if (!editing)
    keys.forEach((k) => {
      if (document.activeElement !== $(k)) $(k).value = s[k];
    });
  updateSliders();
  $("enable").innerHTML = s.limitsEnabled
    ? icon("pause") + "Отключить"
    : icon("play") + "Включить";
  $("enable").disabled = !model.online;
  $("speedControls").classList.toggle("enabled", !!s.limitsEnabled);
  $("limitInfo").textContent = !model.online
    ? "Служба недоступна"
    : s.limitsEnabled
      ? "Применяется ко всему трафику через WinDivert"
      : "Ограничение не действует";
}
function draw() {
  if (!model) return;
  const m = model,
    s = m.settings,
    used = m.usage.monthly,
    pct = Math.min(100, (used / 1073741824 / s.monthlyLimit) * 100);
  document.documentElement.classList.toggle("light", s.themeMode === "light");
  $("mode").classList.toggle("warning", !!s.limitsEnabled && m.online);
  $("mode").textContent =
    s.limitsEnabled && m.online ? "лимит активен" : "мониторинг";
  $("quota").style.setProperty("--tone", quotaColor(pct, "var(--down)"));
  $("quota").innerHTML =
    `<div class="ring"><svg viewBox="0 0 52 52"><circle cx="26" cy="26" r="22"/><circle cx="26" cy="26" r="22" pathLength="100" stroke-dasharray="${pct} 100"/></svg>${Math.round(pct)}%</div>
 <div><span>Лимит месяца</span><b>${data(used)}</b><small>из ${num(s.monthlyLimit, 3)} ГБ</small></div>`;
  $("subtitle").textContent = [
    `Сессия с ${m.since} · ↓ ${data(m.session[0])} · ↑ ${data(m.session[1])}`,
    "Скорость — с реальной шкалой времени, объём — по календарю",
    "Процессы и трафик за выбранный период",
    "Скорость канала и лимиты объёма трафика",
    "Запуск, трей, журнал и оформление",
  ][page];
  const active =
    page === 0
      ? m.net && m.adapters.length
      : m.online && (page === 2 ? m.driver : s.limitsEnabled);
  const label =
    page === 0
      ? active
        ? "В эфире"
        : "Недоступно"
      : !m.online
        ? "Нет связи со службой"
        : page === 2
          ? m.driver
            ? "Телеметрия"
            : "Нет WinDivert"
          : active
            ? "Лимит включён"
            : "Лимит выключен";
  $("reset").hidden = page !== 1;
  $("resetLimits").hidden = page !== 3;
  $("status").hidden = page === 1 || page === 4;
  const status =
    `<span class="badge ${active ? "" : "warn"}">${label}</span>` +
    (page === 0
      ? `<button class="primary" id="edit">${icon("speed")}Ограничения</button>`
      : "");
  if ($("status").dataset.state !== status) {
    $("status").dataset.state = status;
    $("status").innerHTML = status;
    if ($("edit")) $("edit").onclick = () => navigate(3);
  }
  [dashboard, graphs, applications, options, options][page]();
}

let firstFramePending = true;
window.receive = (m) => {
  model = m;
  if ($("ruleDialog").open) syncRules();
  if ($("limitDialog").open) resetPreview();
  draw();
  if (firstFramePending && !document.hidden) {
    firstFramePending = false;
    requestAnimationFrame(() =>
      requestAnimationFrame(() => {
        const area = document.querySelector("section:not([hidden])");
        if (
          !document.hidden &&
          area?.clientWidth &&
          area.clientHeight &&
          $("quota").childElementCount
        ) {
          send("painted");
        } else {
          firstFramePending = true;
        }
      }),
    );
  }
  if (m.notice) {
    $("toast").textContent = m.notice;
    $("toast").hidden = false;
    clearTimeout(toast);
    toast = setTimeout(() => ($("toast").hidden = true), 3500);
  }
};
let periodReset = false;
function resetPreview() {
  const { daily, monthly, today, days } = model.usage;
  for (const field of [$("limitFrom"), $("limitTo")]) {
    field.min = today.slice(0, 8) + "01";
    field.max = today;
  }
  const from = $("limitFrom").value,
    to = $("limitTo").value;
  const defaults = !periodReset && $("restoreLimits").checked;
  const error =
    periodReset &&
    (!$("limitFrom").validity.valid ||
      !$("limitTo").validity.valid ||
      from > to)
      ? "Выберите даты текущего месяца по порядку."
      : defaults && !model.online
        ? "Для отключения ограничения скорости нужна связь со службой."
        : "";
  $("limitDates").hidden = !periodReset;
  $("limitDefaults").hidden = periodReset;
  $("resetProblem").textContent = error;
  $("resetProblem").hidden = !error;
  $("limitPreview").hidden = !!error;
  $("confirmLimits").disabled = !!error;
  if (error) return;
  const included = (date) => !periodReset || (date >= from && date <= to);
  const amount = Object.entries(days).reduce(
    (total, [date, bytes]) => total + (included(date) ? bytes : 0),
    0,
  );
  const afterDay = included(today) ? 0 : daily;
  const afterMonth = periodReset ? Math.max(0, monthly - amount) : 0;
  $("dailyAfter").textContent = data(daily) + " → " + data(afterDay);
  $("monthlyAfter").textContent = data(monthly) + " → " + data(afterMonth);
  $("resetImpact").textContent =
    periodReset && amount === 0
      ? "За эти даты нет расхода для сброса."
      : "Из месячного расхода будет вычтено " +
        data(monthly - afterMonth) +
        ".";
  $("confirmLimits").disabled = periodReset && amount === 0;
  return periodReset
    ? { scope: "period", from, to }
    : { scope: "all", settings: defaults };
}
$("resetLimits").onclick = () => {
  const { today } = model.usage;
  periodReset = false;
  $("restoreLimits").checked = false;
  for (const field of [$("limitFrom"), $("limitTo")]) {
    field.value = today;
  }
  drawGroup("resetScope", ["Полностью", "За период"], 0, (i) => {
    periodReset = i === 1;
    resetPreview();
  });
  resetPreview();
  $("limitDialog").showModal();
};
for (const id of ["limitFrom", "limitTo", "restoreLimits"])
  $(id).oninput = resetPreview;
$("cancelLimits").onclick = () => $("limitDialog").close();
$("confirmLimits").onclick = () => {
  if (!$("limitDialog").open) return;
  const request = resetPreview();
  if (!request || $("confirmLimits").disabled) return;
  $("limitDialog").close();
  if (request.settings) editing = false;
  send("resetLimits:" + JSON.stringify(request));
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
