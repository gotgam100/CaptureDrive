'use strict';
/** 설정에서 고른 밝기. 첫 화면을 그리기 전에 맞춘다. */
const theme = t => {
  if (t) document.documentElement.dataset.theme = t; else delete document.documentElement.dataset.theme;
  window.__TAURI__?.window.getCurrentWindow().setTheme(t || null).catch(() => {});
};
theme(localStorage.theme);
const $ = id => document.getElementById(id);
const T = window.__TAURI__;
const api = T ? (cmd, args = {}) => T.core.invoke('api', { cmd, args }) : async (cmd, args = {}) => {
  const r = await fetch('/api', { method: 'POST', body: JSON.stringify({ cmd, args }) });
  if (!r.ok) throw await r.text();
  return r.json();
};
const shot = (scan, id) => (T ? 'preview://localhost/' : '/preview/') + scan + '/' + id;

// ── 글자와 숫자 ──
const ICON = { back: 'M10 3l-5 5 5 5', fwd: 'M6 3l5 5-5 5', cols: 'M2 3h12v10h-12zM6 3v10M10 3v10', x: 'M4 4l8 8M12 4l-8 8', gear: 'M2.500 4.500h6M12 4.500h1.500M2.500 11.500h1.500M7.500 11.500h6M10.200 2.800a1.700 1.700 0 1 0 0 3.400a1.700 1.700 0 1 0 0-3.400M5.700 9.800a1.700 1.700 0 1 0 0 3.400a1.700 1.700 0 1 0 0-3.400', eye: 'M8 2.800a5.200 5.200 0 1 0 0 10.400a5.200 5.200 0 1 0 0-10.400M8 2.800v10.400', rec: 'M8 2.500a5.500 5.500 0 1 0 0 11a5.500 5.500 0 1 0 0-11M8 6.500a1.500 1.500 0 1 0 0 3a1.500 1.500 0 1 0 0-3', keys: 'M1.800 4h12.400v8h-12.400zM4.500 6.500h.010M7 6.500h.010M9.500 6.500h.010M12 6.500h.010M5 9.500h6', info: 'M8 2.500a5.500 5.500 0 1 0 0 11a5.500 5.500 0 1 0 0-11M8 7.500v3.500M8 5.200h.010', all: 'M2 3h12v4h-12zM2 9h12v4h-12zM11.500 5h.010M11.500 11h.010', list: 'M2.500 4h11M2.500 8h11M2.500 12h11', grid: 'M2.500 2.500h4.500v4.500h-4.500zM9 2.500h4.500v4.500h-4.500zM2.500 9h4.500v4.500h-4.500zM9 9h4.500v4.500h-4.500z', dup: 'M2 2h8.500v8.500h-8.500zM5.500 13.500h8v-8', big: 'M3 13.500v-3M8 13.500v-6.500M13 13.500v-11', one: 'M8 1.800l5.500 2v4.200c0 3.200-2.300 5.300-5.500 6.300c-3.200-1-5.500-3.100-5.500-6.300v-4.200zM8 5v3.500M8 10.800h.010', swap: 'M2.500 5.500h10M10 3l2.500 2.500-2.500 2.500M13.500 10.500h-10M6 8l-2.500 2.500 2.500 2.500', cmp: 'M2 3.500h4.500v9h-4.500zM9.500 3.500h4.500v9h-4.500zM8 1.500v13', out: 'M8 9.500v-7.500M5 4.800l3-3 3 3M3 9v4.500h10v-4.500', down: 'M5 6.500l3 3 3-3', next: 'M6 4l4 4-4 4', find: 'M7 2.500a4.500 4.500 0 1 0 0 9a4.500 4.500 0 1 0 0-9zM10.300 10.300l3.200 3.200', eject: 'M8 3.2L3.2 9.2h9.6L8 3.2zM3.2 12.2h9.6' };
const PAGE = 'M9 1.500h-5.500v13h9v-9.500zM9 1.500v3.500h3.500';
const KIND = [[L('폴더', 'Folder'), 'M1.5 4a1 1 0 0 1 1-1h3.300l1.400 1.500h6.300a1 1 0 0 1 1 1v6.500a1 1 0 0 1-1 1h-11a1 1 0 0 1-1-1z'], [L('사진', 'Photo'), 'M2 3h12v10h-12zM2 11l3.500-3.500 3 3 2-2 3.500 3.500'], [L('영상', 'Video'), 'M2 3.500h12v9h-12zM6.800 6l3 2-3 2z'], [L('문서', 'Document'), PAGE + 'M5.500 8.500h5M5.500 11h5'], [L('소리', 'Audio'), 'M6 12V3.500l6.500-1.500v8.500M6 12a1.700 1.700 0 1 1-3.400 0a1.700 1.700 0 1 1 3.400 0M12.500 10.500a1.700 1.700 0 1 1-3.400 0a1.700 1.700 0 1 1 3.400 0'], [L('파일', 'File'), PAGE]];
const svg = (d, c = '') => `<svg viewBox="0 0 16 16" class="${c}" aria-hidden="true"><path d="${d}"/></svg>`;
const esc = s => String(s).replace(/[&<>"]/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]);
const num = n => n.toLocaleString('ko-KR');
const size = n => {
  if (n < 1000) return n + ' B';
  let i = -1;
  do { n /= 1000; i++; } while (n >= 999.5 && i < 4);
  return (n < 10 && i ? n.toFixed(1) : Math.round(n)) + ' ' + ['KB', 'MB', 'GB', 'TB', 'PB'][i];
};
const day = t => { const d = new Date(t * 1000); return L(`${d.getFullYear()}. ${d.getMonth() + 1}. ${d.getDate()}.`, d.toLocaleDateString('en-US', { year: 'numeric', month: 'short', day: 'numeric' })); };
const clock = t => { const d = new Date(t * 1000); return `${String(d.getHours()).padStart(2, '0')}:${String(d.getMinutes()).padStart(2, '0')}`; };
const two = n => String(n).padStart(2, '0');
const span = s => { s = Math.round(s); const h = s / 3600 | 0, m = (s / 60 | 0) % 60; return [(h ? h + ':' : '') + two(m) + ':' + two(s % 60), [h && h + L('시간', ' hr'), m && m + L('분', ' min'), (s % 60 || !(h + m)) && s % 60 + L('초', ' sec')].filter(Boolean).join(' ')]; };
const ext = n => { const i = n.lastIndexOf('.'); return i > 0 && n.length - i < 8 ? n.slice(i + 1) : ''; };
const kindName = x => {
  const e = ext(x.name).toLowerCase();
  if (x.kind === 3) return ({ hwp: L('한글', 'Hangul'), hwpx: L('한글', 'Hangul'), doc: L('워드', 'Word'), docx: L('워드', 'Word'), xls: L('엑셀', 'Excel'), xlsx: L('엑셀', 'Excel'), ppt: L('파워포인트', 'PowerPoint'), pptx: L('파워포인트', 'PowerPoint'), pdf: 'PDF', txt: L('텍스트', 'Text') }[e] || e.toUpperCase()) + L(' 문서', ' document');
  return x.kind && e ? `${e.toUpperCase()} ${L(KIND[x.kind][0], KIND[x.kind][0].toLowerCase())}` : KIND[x.kind][0];
};
const TOP = L('맨 위', 'Top level');
const order = new Intl.Collator('ko', { numeric: true, sensitivity: 'base' }).compare;

// ── 상태 ──
let S = { drives: [], tags: [], job: {} };
let uuid = null;                  // 보고 있는 드라이브
let page = '', arg = '';          // 여러 드라이브를 모아 보는 화면: all, dup, big, one, cmp, two, tag. arg는 one에서 고른 드라이브, tag에서 고른 태그
let at = { scan: null, path: [] }; // 보고 있는 기록과 연 폴더들 [{id, name}]
let sel = null;                   // 고른 항목. in은 들어 있는 폴더의 id
let view = localStorage.view || 'cols';
let sort = { by: 'name', dir: 1 };
let find = null;                  // 검색 중이면 {q, kind, view, sort, items, counts, drives, at, tree}
const back = [], fwd = [];
const kids = new Map();           // '기록/폴더' → 항목
const drive = () => S.drives.find(d => d.uuid === uuid);
const scanOf = id => { for (const d of S.drives) for (const s of d.scans) if (s.id === id) return [d, s]; return []; };
const here = () => at.path.length ? at.path.at(-1).id : 0;
/** 내용이 같으면 그대로 둔다. 누르는 중에 단추가 바뀌면 눌리지 않으므로, 손을 뗀 뒤에 다시 그린다. */
let held = null, late = false;
const put = (e, html) => { if (e.html === html) return; if (held && e.contains(held)) late = true; else e.innerHTML = e.html = html; };
const letGo = () => { held = null; if (late) { late = false; draw().catch(fail); } };
document.addEventListener('pointerdown', e => { held = e.target; }, true);
for (const k of ['pointerup', 'pointercancel']) document.addEventListener(k, () => setTimeout(letGo), true);
window.addEventListener('blur', letGo);
const fail = e => say(String(e), 'err');
function say(text, tone = '') { const m = $('msg'); m.hidden = !text; m.dataset.tone = text ? tone : ''; m.firstChild.textContent = text || ''; }
$('msg').lastChild.onclick = () => say('');

async function load(scan, parent, fresh) {
  const k = scan + '/' + parent;
  if (!fresh && kids.has(k)) return kids.get(k);
  const v = await api('children', { scan, parent });
  v.sort((a, b) => (a.kind > 0) - (b.kind > 0) || order(a.name, b.name));
  if (kids.size > 60) kids.delete(kids.keys().next().value);
  kids.set(k, v);
  return v;
}

// ── 화면에 보이는 만큼만 그리는 목록 ──
class Rows {
  constructor(box, h, draw, cell = 0) {
    Object.assign(this, { box, h, draw, cell, items: [], live: new Map() });
    this.in = document.createElement('div');
    this.in.className = 'v';
    const pad = () => Object.assign(document.createElement('div'), { className: 'pad' });
    box.replaceChildren(pad(), this.in, pad());
    box.onscroll = () => this.paint();
    new ResizeObserver(() => this.paint()).observe(box);
  }
  set(items) { this.items = items; this.paint(); }
  paint() {
    // 스크롤 막대가 자리를 차지하는 설정에서도 머리글과 줄을 맞춘다.
    const top = this.box.previousElementSibling;
    if (top?.classList.contains('h')) top.style.marginRight = 8 + this.box.offsetWidth - this.box.clientWidth + 'px';
    const n = this.n = this.cell ? Math.max(1, Math.floor(this.in.clientWidth / this.cell)) : 1;
    this.in.style.height = Math.ceil(this.items.length / n) * this.h + 'px';
    const from = Math.max(0, Math.floor(this.box.scrollTop / this.h) - 4) * n;
    const to = Math.min(this.items.length, (Math.ceil((this.box.scrollTop + this.box.clientHeight) / this.h) + 4) * n);
    for (const [i, e] of this.live) if (i < from || i >= to) { e.remove(); this.live.delete(i); }
    for (let i = from; i < to; i++) {
      let e = this.live.get(i);
      const html = this.draw(this.items[i]);
      if (e?.html !== html) {
        const t = document.createElement('template');
        t.innerHTML = html;
        const x = t.content.firstChild;
        x.html = html;
        x.dataset.i = i;
        e ? e.replaceWith(x) : this.in.append(x);
        this.live.set(i, e = x);
      }
      e.style.top = Math.floor(i / n) * this.h + 'px';
      if (this.cell) { e.style.width = 100 / n + '%'; e.style.left = i % n * 100 / n + '%'; }
    }
  }
  show(i) {
    const y = Math.floor(i / this.n) * this.h, b = this.box;
    if (y < b.scrollTop) b.scrollTop = y;
    else if (y + this.h + 16 > b.scrollTop + b.clientHeight) b.scrollTop = y + this.h + 16 - b.clientHeight;
    this.paint();
  }
}
const pick = (rows, e) => { const t = e.target.closest('[data-i]'); return t && rows.items[t.dataset.i]; };

// ── 그리기 ──
const isSel = x => sel && sel.id === x.id && sel.scan === (x.scan ?? at.scan);
const SAME = ['', L('이름과 크기가 같은 것이 있음(내용은 확인하지 못함)', 'Another item has the same name and size (contents not checked)'), L('같은 것이 있음', 'There is an identical item')];
const twin = n => `<i class="tw${n === 1 ? ' may' : ''}" role="img" aria-label="${SAME[n]}" title="${SAME[n]}">${svg(ICON.dup)}</i>`;
const level = x => marking && (find || page !== 'dup') ? marks.get((x.scan ?? at.scan) + '/' + x.id) || 0 : 0;
const HUE = [[L('빨강', 'Red'), '#e5484d'], [L('주황', 'Orange'), '#ec8136'], [L('노랑', 'Yellow'), '#d9a514'], [L('초록', 'Green'), '#3fa35f'], [L('파랑', 'Blue'), '#3f86dc'], [L('보라', 'Purple'), '#9160d2'], [L('분홍', 'Pink'), '#dd5f9c']];
const hue = t => `style="background:${HUE[S.tags.find(x => x.name === t)?.color ?? 0][1]}"`;
const tagDots = x => x.tags?.length ? `<span class="tg" title="${L('태그', 'Tags')}: ${esc(x.tags.join(', '))}">${x.tags.slice(0, 3).map(t => `<i ${hue(t)}></i>`).join('')}</span>` : '';
const dot = x => (level(x) ? twin(level(x)) : '') + tagDots(x) + (x.memo ? '<i class="memo" title="' + L('메모 있음', 'Has a note') + '"></i>' : '');
const colRow = depth => x => {
  const open = route()[depth]?.id === x.id;
  return `<div class="r ${isSel(x) ? 'hit' : open ? 'path' : ''}" title="${esc(x.name)}">${svg(x.drv ? ICON.all : KIND[x.kind][1])}<span>${hit(x.name)}</span>${dot(x)}${x.found ? `<small>${num(x.found)}</small>` : ''}${x.kind ? '' : svg(ICON.next, 'a')}</div>`;
};
const name = x => `<div class="n" title="${esc(x.name)}">${svg(KIND[x.kind][1])}<b>${hit(x.name)}</b>${dot(x)}</div>`;
const listRow = x => `<div class="l ${isSel(x) ? 'hit' : ''}">${name(x)}<span>${kindName(x)}</span><span class="z">${size(x.size)}</span><span>${x.mtime == null ? '' : day(x.mtime)}</span></div>`;
const findRow = x => `<div class="l ${isSel(x) ? 'hit' : ''}">${name(x)}<span>${esc(x.drive)}</span><span title="${esc(x.where)}">${esc(x.where)}</span><span class="z">${size(x.size)}</span><span>${x.mtime == null ? '' : day(x.mtime)}</span></div>`;
const gridCell = x => `<div class="g ${isSel(x) ? 'hit' : ''}" title="${esc(find ? [x.drive, x.where, x.name].filter(Boolean).join(' / ') : x.name)}"><div class="t">${x.pv ? `<img src="${shot(x.scan ?? at.scan, x.id)}" alt="">` : svg(KIND[x.kind][1])}</div><p>${hit(x.name)}${level(x) ? twin(level(x)) : ''}${tagDots(x)}</p></div>`;
function hit(n) {
  const w = find && find.q.normalize('NFC').split(/\s+/).filter(Boolean);
  if (!w?.length) return esc(n);
  return n.split(new RegExp('(' + w.map(x => x.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')).join('|') + ')', 'i')).map((p, i) => i % 2 ? `<mark>${esc(p)}</mark>` : esc(p)).join('');
}

let cols = [];   // 칸 보기: [{key, rows}]
let rows = null; // 목록, 그림, 검색
let shape = '';
let turn = 0;
const pane = document.createElement('div');
pane.className = 'pv';

/** 지금 쓰는 보기 방식. 검색은 따로 기억하고, 모아 보는 화면은 목록뿐이다. */
const mode = () => find ? find.view : page ? 'list' : view;
/** 칸 보기에서 열려 있는 항목들. 검색에서는 첫 칸이 드라이브다. */
const route = () => !find ? at.path : find.at.scan ? [{ id: 'd' + find.at.scan }, ...find.at.path] : [];
function heads(list, s, on) {
  const h = document.querySelector('.l.h');
  put(h, list.map(([k, t, c = '']) => k ? `<button data-by="${k}" class="${c}">${t}${s.by === k ? s.dir > 0 ? ' ▴' : ' ▾' : ''}</button>` : `<span class="${c}">${t}</span>`).join(''));
  h.onclick = e => { const by = e.target.dataset.by; if (by) on({ by, dir: s.by === by ? -s.dir : ['size', 'mtime', 'count', 'extra'].includes(by) ? -1 : 1 }); };
}
/** 목록이나 그림을 놓을 자리를 만든다. top은 그 위에 붙는 줄이다. */
function table(key, cls, h, row, open, top = '') {
  if (shape === key) return;
  shape = key; cols = [];
  const tb = Object.assign(document.createElement('div'), { className: 'tb ' + cls, innerHTML: top + (cls === 'gr' ? '' : '<div class="l h"></div>') + `<div class="${cls === 'gr' ? 'grid' : 'rows'}"></div>` });
  $('body').replaceChildren(tb, pane);
  const r = rows = new Rows(tb.lastChild, h, row, cls === 'gr' ? 148 : 0);
  r.box.onmousedown = e => { if (e.button === 0) choose(pick(r, e) || null); };
  r.box.ondblclick = e => { const x = pick(r, e); if (x) open(x); };
}
/** 칸의 너비. 몇 번째 칸인지마다 기억한다. */
const WIDE = 226;
let widths = [];
try { widths = JSON.parse(localStorage.widths || '[]'); } catch { /* 망가진 값은 버린다. */ }
function widen(i, w) {
  widths[i] = Math.round(Math.max(120, Math.min(700, w)));
  if (cols[i]) cols[i].rows.box.style.width = widths[i] + 'px';
}
const saveWidths = () => { localStorage.widths = JSON.stringify(widths); };
/** 칸 사이의 경계선. 끌면 왼쪽 칸의 너비가 바뀌고, 두 번 누르면 가장 긴 이름에 맞춘다. */
function grip(i) {
  const g = Object.assign(document.createElement('div'), { className: 'grip', title: L('끌어서 너비 조절, 두 번 눌러 이름에 맞추기', 'Drag to resize, double-click to fit names') });
  g.onpointerdown = e => {
    if (e.button) return;
    e.preventDefault();
    g.setPointerCapture(e.pointerId);
    const wrap = g.parentNode, w = cols[i].rows.box.offsetWidth, x = e.clientX + wrap.scrollLeft;
    g.classList.add('on');
    g.onpointermove = m => widen(i, w + m.clientX + wrap.scrollLeft - x);
    g.onlostpointercapture = () => { g.onpointermove = g.onlostpointercapture = null; g.classList.remove('on'); saveWidths(); };
  };
  g.ondblclick = () => {
    const c = document.createElement('canvas').getContext('2d');
    c.font = getComputedStyle(cols[i].rows.box).font;
    widen(i, Math.max(0, ...cols[i].rows.items.map(x => c.measureText(x.name).width + (x.kind ? 0 : 20) + (level(x) ? 21 : 0) + (x.tags?.length ? 24 : 0) + (x.memo ? 14 : 0) + (x.found ? 40 : 0))) + 60);
    saveWidths();
  };
  return g;
}
/** lists: [{key, items}] */
function columns(key, lists) {
  const body = $('body');
  if (shape !== key) {
    shape = key; cols = []; rows = null;
    body.innerHTML = '<div class="cols"></div>';
    body.append(pane);
  }
  const wrap = body.firstChild, before = cols.length;
  let same = 0;
  while (same < cols.length && same < lists.length && cols[same].key === lists[same].key) same++;
  cols.splice(same).forEach(c => { c.rows.box.nextSibling.remove(); c.rows.box.remove(); });
  lists.slice(same).forEach(({ key }, i) => {
    const box = document.createElement('div');
    box.className = 'col';
    box.style.width = (widths[same + i] || WIDE) + 'px';
    wrap.append(box, grip(same + i));
    const depth = same + i, r = new Rows(box, 28, colRow(depth));
    box.onmousedown = e => { const x = pick(r, e); if (x && e.button === 0) choose(x, depth); };
    box.ondblclick = e => { const x = pick(r, e); if (x?.kind) find ? go(x) : reveal(); };
    cols.push({ key, rows: r });
  });
  cols.forEach((c, i) => c.rows.set(lists[i].items));
  if (same < lists.length || before !== cols.length) wrap.scrollLeft = wrap.scrollWidth;
}

async function draw() {
  const me = ++turn;
  head();
  if (find) return drawFind(me);
  if (page) return drawPage(me);
  const body = $('body');
  if (!at.scan) { if (shape !== 'empty') body.replaceChildren(document.createElement('div')); shape = 'empty'; cols = []; rows = null; body.firstChild.className = 'empty'; put(body.firstChild, emptyText()); return; }
  if (view === 'cols') {
    const ids = [0, ...at.path.map(p => p.id)];
    const lists = await Promise.all(ids.map(id => load(at.scan, id)));
    if (me !== turn) return;
    columns('cols', ids.map((id, i) => ({ key: at.scan + '/' + id, items: lists[i] })));
  } else {
    const items = sorted(await load(at.scan, here()));
    if (me !== turn) return;
    const key = view + at.scan + '/' + here(), open = x => x.kind ? reveal() : enter(x);
    if (view === 'grid') table(key, 'gr', 164, gridCell, open); else table(key, '', 30, listRow, open);
    if (view === 'list') heads([['name', L('이름', 'Name')], ['kind', L('종류', 'Kind')], ['size', L('크기', 'Size'), 'z'], ['mtime', L('수정일', 'Modified')]], sort, s => { sort = s; draw(); });
    rows.set(items);
    note(items.length ? '' : L('빈 폴더예요.', 'This folder is empty.'));
  }
  drawPane();
}
/** 목록에 보여 줄 것이 없을 때의 안내 */
function note(text) {
  let p = rows.box.querySelector('.none');
  if (!text) return p?.remove();
  if (!p) rows.box.append(p = Object.assign(document.createElement('p'), { className: 'none' }));
  p.textContent = text;
}
const compare = { count: (x, y) => x.count - y.count, extra: (x, y) => x.extra - y.extra, name: (x, y) => order(x.name, y.name), kind: (x, y) => order(kindName(x), kindName(y)), size: (x, y) => x.size - y.size, mtime: (x, y) => (x.mtime ?? 0) - (y.mtime ?? 0), drive: (x, y) => order(x.drive, y.drive), where: (x, y) => order(x.where, y.where) };
function sorted(a) {
  if (view !== 'list' || (sort.by === 'name' && sort.dir > 0)) return a;
  return [...a].sort((x, y) => (x.kind > 0) - (y.kind > 0) || compare[sort.by](x, y) * sort.dir);
}
async function drawFind(me) {
  const key = 'find/' + find.view;
  if (find.view === 'cols') {
    const f = find, lists = [{ key: 'drives', items: f.drives.map(d => ({ ...d, id: 'd' + d.scan, kind: 0, drv: true })) }];
    if (f.at.scan) {
      const ids = [0, ...f.at.path.map(p => p.id)], got = await Promise.all(ids.map(id => branch(f, f.at.scan, id)));
      if (me !== turn) return;
      ids.forEach((id, i) => lists.push({ key: f.at.scan + '/' + id, items: got[i] }));
    }
    columns(`${key}/${f.kind}/${f.q}`, lists);
  } else {
    if (find.view === 'grid') table(key, 'gr', 164, gridCell, go); else table(key, 's', 30, findRow, go);
    if (find.view === 'list') heads([['name', L('이름', 'Name')], ['drive', L('드라이브', 'Drive')], ['where', L('위치', 'Location')], ['size', L('크기', 'Size'), 'z'], ['mtime', L('수정일', 'Modified')]], find.sort, s => { find.sort = s; search(true); });
    rows.set(find.items);
    note(find.items.length ? '' : L('찾은 것이 없어요.', 'Nothing found.'));
  }
  drawPane();
}
async function branch(f, scan, parent) {
  const k = scan + '/' + parent;
  if (!f.tree.has(k)) {
    const v = await api('searchTree', { q: f.q, kind: f.kind, scan, parent });
    v.sort((a, b) => (a.kind > 0) - (b.kind > 0) || order(a.name, b.name));
    v.forEach(x => Object.assign(x, { scan, parent }));
    f.tree.set(k, v);
  }
  return f.tree.get(k);
}

// ── 중복 파일, 큰 파일, 한 곳에만 있는 파일 ──
const PAGES = [['all', L('모든 드라이브', 'All Drives')], ['dup', L('중복 파일', 'Duplicates')], ['big', L('큰 파일', 'Large Files')], ['one', L('한 곳에만 있는 파일', 'Files in One Place')], ['cmp', L('비교', 'Compare')]];
const MINS = [[1e8, L('100 MB 이상', '100 MB or more')], [1e9, L('1 GB 이상', '1 GB or more')], [1e10, L('10 GB 이상', '10 GB or more')], [5e10, L('50 GB 이상', '50 GB or more')]];
let across = false, dupSort = { by: 'extra', dir: -1 };
let big = { folders: false, min: +localStorage.bigMin || 1e9, uuid: '' }, bigSort = { by: 'size', dir: -1 };
let tagSort = { by: 'name', dir: 1 };
let pair = { a: 0, b: 0, part: 0 }, pairSort = { by: 'size', dir: -1 }; // 견주는 두 기록. part는 서버가 나눈 묶음의 번호
let got = { key: '' }; // 마지막으로 받은 결과
const stamp = () => S.printed + JSON.stringify(S.drives.map(d => d.scans[0] && [d.scans[0].id, d.scans[0].at]));
let marking = localStorage.marking === '1'; // 파일 이름 옆에 중복 표시를 붙이는 중
let marks = new Map(), marked = '';         // '기록/항목' → 2(수정일까지 같음) 또는 1
async function loadMarks() {
  const k = stamp();
  if (!marking || marked === k) return;
  marked = k;
  try {
    const v = await api('marks');
    if (marked !== k) return;
    marks = new Map();
    for (const [scan, [same, may]] of Object.entries(v)) { may.forEach(id => marks.set(scan + '/' + id, 1)); same.forEach(id => marks.set(scan + '/' + id, 2)); }
    repaint();
    if (sel && !sel.places && document.activeElement?.tagName !== 'TEXTAREA') drawPane(true);
  } catch (e) { marked = ''; fail(e); }
}
/** 상단 도구. 켜져 있는 것을 다시 누르면 끄고 보던 곳으로 돌아간다. */
const TOOLS = [['dup', L('중복 파일 표시', 'Mark duplicates')], ['big', L('용량 큰 파일', 'Large files')], ['one', L('한 곳에만 있는 파일', 'Files in one place')], ['cmp', L('두 날짜나 두 외장하드 비교', 'Compare two dates or two drives')], ['out', L('내보내기', 'Export')]];
const toolOn = k => k === 'dup' ? marking || page === 'dup' && !find : page === k && !find;
const leave = () => back.length ? travel(back, fwd) : openPage('all');
function tool(k) {
  if (k === 'out') return openOut();
  const on = toolOn(k), there = page === k && !find;
  if (k === 'dup') {
    marking = !on;
    localStorage.marking = marking ? '1' : '';
    // 파일 이름이 보이는 화면이면 그 자리에 표시하고, 아니면 목록을 연다.
    if (!on && (find || at.scan || page === 'big' || page === 'one' && arg)) { draw().then(() => { repaint(); if (sel) drawPane(true); }).catch(fail); return; }
    if (on && !there) { draw().then(() => { repaint(); if (sel) drawPane(true); }).catch(fail); return; }
  }
  if (k === 'cmp' && !there) pairUp();
  if (there) leave(); else openPage(k);
}
/** 처음 견줄 두 기록: 보던 드라이브의 최근 두 날짜, 기록이 하나뿐이면 다른 드라이브의 최근 기록 */
function pairUp() {
  const d = find ? null : drive(), all = S.drives.filter(x => x.scans[0]), twice = d?.scans[1] ? d : d ? null : all.find(x => x.scans[1]);
  if (scanOf(pair.a)[0] && scanOf(pair.b)[0] && !d) return;
  const o = twice || (d?.scans[0] ? d : all[0]), b = twice ? twice.scans[0] : all.find(x => x !== o)?.scans[0];
  pair = { a: (twice ? twice.scans[1] : o?.scans[0])?.id || 0, b: b?.id || 0, part: twice ? 0 : 1 };
}
/** 같은 드라이브면 오래된 기록을 앞에 둔다. */
function setPair(side, id) {
  const was = sameDrive();
  pair = { ...pair, [side]: id };
  const [[d, a], [e, b]] = [scanOf(pair.a), scanOf(pair.b)];
  if (d === e && a.at > b.at) pair = { ...pair, a: pair.b, b: pair.a };
  if (was !== sameDrive()) pair.part = was ? 1 : 0;
}
const sameDrive = () => scanOf(pair.a)[0] === scanOf(pair.b)[0];
const scanName = id => { const [d, s] = scanOf(id); return d ? `${d.name} / ${day(s.at)} ${clock(s.at)}` : L('기록 고르기', 'Choose a scan'); };
function strip() {
  const show = marking && (find || at.scan || page === 'big' || page === 'tag' || page === 'two' || page === 'one' && !!arg), old = !find && at.scan && at.scan !== drive()?.scans[0]?.id;
  $('strip').hidden = !show;
  if (show) put($('strip'), old ? `<span>${L('중복은 가장 최근 기록에만 표시해요.', 'Duplicates are marked only in the latest scan.')}</span><button class="link" data-act="dup">${L('중복 목록 보기', 'Show duplicates')}</button>`
    : `<span>${twin(2)}${L('같은 파일', 'Identical')}</span><span>${twin(1)}${L('같을 수 있음(이름과 크기만 같음)', 'May be identical (same name and size)')}</span><button class="link" data-act="dup">${L('중복 목록 보기', 'Show duplicates')}</button>`);
}
/** 이름 아래에 작은 글씨로 한 줄을 더 적는 칸 */
const named = (x, sub) => `<div class="n two" title="${esc(x.name)}">${svg(KIND[x.kind][1])}<div><b>${esc(x.name)}</b>${dot(x)}<small title="${esc(sub)}">${esc(sub)}</small></div></div>`;
const row = (x, html) => `<div class="l ${isSel(x) ? 'hit' : ''}">${html}</div>`;
const whole = x => x.kind ? '' : L(`, 파일 ${num(x.files)}개`, ', ' + some(x.files, 'file'));
const ROWS = {
  dup: x => row(x, named(x, (x.places.every(p => p.drive === x.drive) ? x.drive : [...new Set(x.places.map(p => p.drive))].join(', ')) + whole(x)) + `<span class="z">${num(x.count)}${L('개', '')}</span><span class="z">${size(x.size)}</span><span class="z f">${size(x.extra)}</span>`),
  big: x => row(x, named(x, x.where || TOP) + `<span>${esc(x.drive)}</span><span class="z f">${size(x.size)}</span><span>${x.mtime ? day(x.mtime) : ''}</span>`),
  one: x => row(x, named(x, (x.where || TOP) + whole(x)) + `<span class="z f">${size(x.size)}</span><span>${x.mtime ? day(x.mtime) : ''}</span>`),
};
ROWS.tag = ROWS.big;
ROWS.cmp = x => {
  const p = x.pair?.loose ? null : x.pair, spot = w => w || TOP, a = scanOf(pair.a)[0]?.name;
  const sub = !p ? pair.part === 3 ? L('사본은 다른 위치에 있음', 'copies are elsewhere') : '' : pair.part === 2 ? `${sameDrive() ? L('이전', 'Before:') : a} ${size(p.size)}${p.mtime ? ', ' + day(p.mtime) : ''}`
    : pair.part === 3 && sameDrive() ? L('이전 위치 ', 'was in ') + spot(p.where) + (p.name !== x.name ? L(', 이전 이름 ', ', named ') + p.name : '')
    : p.where !== x.where || p.name !== x.name ? L(`${scanOf(pair.b)[0]?.name}에서는 `, `on ${scanOf(pair.b)[0]?.name}: `) + spot(p.where) + (p.name !== x.name ? L(', 이름 ', ', named ') + p.name : '') : L('같은 위치', 'same location');
  return row(x, named(x, spot(x.where) + whole(x) + (sub && ` (${sub})`)) + `<span class="z f">${size(x.size)}</span><span>${x.mtime ? day(x.mtime) : ''}</span>`);
};
const choice = (a, on) => `<div class="seg">${a.map(([k, n]) => `<button data-set="${k}" class="${k === on ? 'on' : ''}" aria-pressed="${k === on}">${n}</button>`).join('')}</div>`;
const drop = (id, t) => `<button class="btn" id="${id}" aria-haspopup="menu" title="${esc(t)}"><span>${esc(t)}</span>${svg(ICON.down)}</button>`;
async function drawPage(me) {
  if (page === 'all') return drawAll();
  if (page === 'cmp') return drawCompare(me);
  if (page === 'two') return drawTwo(me);
  if (page === 'tag') return drawTag(me);
  const name = page === 'dup' ? 'dups' : page === 'big' ? 'big' : 'alone';
  const args = page === 'dup' ? { across, by: dupSort.by, down: dupSort.dir < 0 } : page === 'big' ? big : { uuid: arg };
  const key = JSON.stringify([name, args, stamp()]);
  if (page === 'one' && !arg) { if (shape !== 'one') { shape = 'one'; cols = []; rows = null; $('body').innerHTML = '<div class="tb ones"><div class="top"></div><div class="ov"></div></div>'; } }
  else table(page + arg, { dup: 'dup', big: 'bg', one: 'al' }[page], 44, ROWS[page], go, '<div class="top"></div>');
  const top = document.querySelector('.top');
  const tools = page === 'dup' ? choice([['same', L('한 드라이브 안', 'Within a drive')], ['across', L('드라이브 사이', 'Across drives')]], across ? 'across' : 'same')
    : page === 'big' ? choice([['files', L('파일', 'Files')], ['folders', L('폴더', 'Folders')]], big.folders ? 'folders' : 'files') + drop('min', MINS.find(m => m[0] === big.min)?.[1] || MINS[1][1]) + drop('from', S.drives.find(d => d.uuid === big.uuid)?.name || L('모든 드라이브', 'All drives')) : '';
  const title = (a, b = '') => put(top, `<b>${a}</b><p>${b}</p>${tools}`);
  if (page !== 'one' || arg) heads({ dup: [['name', L('이름', 'Name')], ['count', L('개수', 'Count'), 'z'], ['size', L('크기', 'Size'), 'z'], ['extra', L('겹친 용량', 'Extra'), 'z']], big: [['name', L('이름', 'Name')], ['drive', L('드라이브', 'Drive')], ['size', L('크기', 'Size'), 'z'], ['mtime', L('수정일', 'Modified')]], one: [['', L('이름', 'Name')], ['', L('크기', 'Size'), 'z'], ['', L('수정일', 'Modified')]] }[page], page === 'big' ? bigSort : page === 'dup' ? dupSort : {}, s => { if (page === 'dup') dupSort = s; else bigSort = s; draw(); });
  if (got.key !== key) {
    title(L('찾는 중', 'Searching'));
    const v = await api(name, args);
    if (me !== turn) return;
    // 서버는 글자 코드 순서로 앞의 것을 골라 준다. 보이는 순서는 사람이 읽는 순서로 맞춘다.
    if (page === 'dup') v.items.sort((x, y) => compare[dupSort.by](x, y) * dupSort.dir);
    got = { key, v };
    if (rows) rows.box.scrollTop = 0;
  }
  const v = got.v;
  if (page === 'one' && !arg) {
    const only = v.reduce((n, d) => n + d.only, 0), safe = v.reduce((n, d) => n + d.safe, 0);
    title(size(only), L('다른 드라이브에 사본이 없는 용량, 기록한 파일의 ', 'with no copy on another drive, ') + (Math.round(only / (only + safe) * 100) || 0) + L('%', '% of scanned files'));
    put(document.querySelector('.ones .ov'), `<div class="l h"><span>${L('드라이브', 'Drive')}</span><span>${L('사본이 있는 비율', 'Share with copies')}</span><span class="z">${L('사본 있음', 'Copied')}</span><span class="z">${L('한 곳에만', 'One place')}</span><i></i></div>`
      + [...v].sort((a, b) => b.only - a.only).map(d => { const n = S.drives.find(x => x.uuid === d.uuid)?.name || ''; return `<button class="l" data-alone="${esc(d.uuid)}" title="${L(`${esc(n)}에서 한 곳에만 있는 파일 보기`, `Show files found only on ${esc(n)}`)}"><span class="f">${esc(n)}</span>${bar({ used: d.safe, total: d.only + d.safe })}<span class="z">${d.safe ? size(d.safe) : L('없음', 'None')}</span><span class="z f">${size(d.only)}</span>${svg(ICON.next)}</button>`; }).join(''));
    foot();
    return;
  }
  if (page === 'dup') title(size(v.sum) + L(' 겹침', ' duplicated'));
  else if (page === 'big') big.folders ? title(L(`${num(v.count)}개`, some(v.count, 'folder'))) : title(size(v.sum), L(`파일 ${num(v.count)}개`, some(v.count, 'file')));
  else title(size(v.sum), L('다른 드라이브에 사본이 없는 용량', 'with no copy on another drive'));
  rows.set(page === 'big' && (bigSort.by !== 'size' || bigSort.dir > 0) ? [...v.items].sort((x, y) => compare[bigSort.by](x, y) * bigSort.dir) : v.items);
  note(v.items.length ? '' : { dup: L('겹치는 파일이 없어요.', 'No duplicates.'), big: L('기준보다 큰 것이 없어요.', 'Nothing is this large.'), one: L('모두 다른 드라이브에 사본이 있어요.', 'Everything has a copy on another drive.') }[page]);
  foot();
  drawPane();
}
async function drawTag(me) {
  if (!S.tags.some(t => t.name === arg)) return openPage('all');
  table('tag' + arg, 'bg', 44, ROWS.tag, go, '<div class="top"></div>');
  heads([['name', L('이름', 'Name')], ['drive', L('드라이브', 'Drive')], ['size', L('크기', 'Size'), 'z'], ['mtime', L('수정일', 'Modified')]], tagSort, s => { tagSort = s; draw(); });
  const key = JSON.stringify(['tag', arg, stamp(), S.tags]);
  if (got.key !== key) {
    const v = await api('tagged', { tag: arg });
    if (me !== turn) return;
    got = { key, v };
  }
  const v = got.v;
  put(document.querySelector('.top'), `<b><i class="dotb" ${hue(arg)}></i>${esc(arg)}</b><p>${L(`${num(v.count)}개`, some(v.count, 'item'))}${v.missing ? L(`, 최근 기록에 없는 것 ${num(v.missing)}개`, `, ${num(v.missing)} not in the latest scan`) : ''}</p><button class="btn" id="tagedit" aria-haspopup="menu">${L('태그 편집', 'Edit tag')}${svg(ICON.down)}</button>`);
  rows.set([...v.items].sort((x, y) => compare[tagSort.by](x, y) * tagSort.dir || order(x.name, y.name)));
  note(v.items.length ? '' : L('이 태그가 붙은 파일이 최근 기록에 없어요.', 'No files with this tag in the latest scans.'));
  foot();
  drawPane();
}
/** 짝이 있는 항목은 양쪽의 들어 있는 폴더를 나란히 연다. */
let duo = [], side = 0; // duo: [{scan, path, id}] id는 처음에 가리킨 항목
async function openTwo(x) {
  if (!x.pair) return go(x);
  try {
    const at2 = await Promise.all([x, x.pair].map(async o => ({ scan: o.scan, path: await api('path', { scan: o.scan, node: o.parent }), id: o.id })));
    openPage('two', '', () => { duo = at2; side = 0; sel = x; });
  } catch (e) { fail(e); }
}
let duoRows = [];
const twoRow = k => x => `<div class="l ${isSel(x) ? 'hit' : duo[k]?.id === x.id ? 'path' : ''}">${name(x)}<span class="z">${size(x.size)}</span><span>${x.mtime == null ? '' : day(x.mtime)}</span></div>`;
async function drawTwo(me) {
  if (duo.some(d => !scanOf(d.scan)[0])) return openPage('cmp');
  const lists = await Promise.all(duo.map(d => load(d.scan, d.path.at(-1)?.id || 0)));
  if (me !== turn) return;
  if (shape !== 'two') {
    shape = 'two'; cols = []; rows = null;
    const w = Object.assign(document.createElement('div'), { className: 'two' });
    duoRows = [0, 1].map(k => {
      const s = Object.assign(document.createElement('section'), { className: 'half', innerHTML: '<div class="crumb"></div><div class="rows"></div>' });
      w.append(s);
      const r = new Rows(s.lastChild, 30, twoRow(k));
      s.addEventListener('mousedown', () => { side = k; rows = r; }, true);
      r.box.onmousedown = e => { if (e.button === 0) choose(pick(r, e) || null); };
      r.box.ondblclick = e => { const x = pick(r, e); if (x) x.kind ? reveal() : twoTo(k, [...duo[k].path, { id: x.id, name: x.name }]); };
      return r;
    });
    $('body').replaceChildren(w, pane);
  }
  rows = duoRows[side];
  duo.forEach((d, k) => {
    const [v, s] = scanOf(d.scan), r = duoRows[k], at = d.scan + '/' + (d.path.at(-1)?.id || 0);
    put(r.box.previousSibling, `<h2>${state(v)}<span>${esc(v.name)}</span><small>${L(`${day(s.at)} 기록`, `Scanned ${day(s.at)}`)}</small></h2><p>` + [{ name: TOP }, ...d.path].map((p, i, a) => i === a.length - 1 ? `<b>${esc(p.name)}</b>` : `<button data-side="${k}" data-to="${i}">${esc(p.name)}</button>`).join(' <i>/</i> ') + '</p>');
    lists[k].forEach(x => { x.scan = d.scan; });
    const fresh = r.at !== at;
    r.at = at;
    r.set(lists[k]);
    if (fresh) { const i = lists[k].findIndex(x => x.id === d.id); if (i >= 0) r.show(i); else r.box.scrollTop = 0; }
  });
  foot();
  drawPane();
}
function twoTo(k, path) {
  remember();
  duo = duo.map((d, i) => i === k ? { ...d, path } : d);
  side = k;
  sel = null;
  draw().catch(fail);
}
/** 연결된 쪽만 Finder에서 연다. */
async function revealTwo(x) {
  const off = [];
  say('');
  for (const o of [x, x.pair]) {
    const d = scanOf(o.scan)[0];
    if (d?.connected) await api('reveal', { scan: o.scan, node: o.id }).catch(fail); else if (d) off.push(d.name);
  }
  if (off.length) say(L(`${off.join(', ')}는 연결되어 있지 않아 Finder에서 열지 못했어요.`, `Couldn’t open in Finder because it isn’t connected: ${off.join(', ')}`));
}
async function drawCompare(me) {
  if (!scanOf(pair.a)[0] || !scanOf(pair.b)[0]) pairUp();
  if (!scanOf(pair.a)[0] || !scanOf(pair.b)[0]) {
    shape = 'few'; cols = []; rows = null;
    $('body').innerHTML = `<div class="empty"><h2>${L('비교할 기록이 부족해요', 'Not enough scans to compare')}</h2><p>${L('기록이 두 개 이상 있으면 두 날짜나 두 외장하드를 비교할 수 있어요.', 'With two or more scans, you can compare two dates or two drives.')}</p></div>`;
    return;
  }
  table('cmp', 'al', 44, ROWS.cmp, openTwo, '<div class="top"></div><div class="chips"></div>');
  heads([['name', L('이름', 'Name')], ['size', L('크기', 'Size'), 'z'], ['mtime', L('수정일', 'Modified')]], pairSort, s => { pairSort = s; draw(); });
  put(document.querySelector('.top'), (sameDrive() ? `<em>${L('이전', 'Before')}</em>` : '') + drop('pa', scanName(pair.a)) + (sameDrive() ? `<em>${L('이후', 'After')}</em>` : `<button class="ico" id="swap" title="${L('자리 바꾸기', 'Swap sides')}" aria-label="${L('비교하는 두 외장하드의 자리 바꾸기', 'Swap the two drives')}">${svg(ICON.swap)}</button>`) + drop('pb', scanName(pair.b)));
  const args = { a: pair.a, b: pair.b, part: pair.part, by: pairSort.by, down: pairSort.dir < 0 }, key = JSON.stringify(['cmp', args, stamp()]), chips = document.querySelector('.tb .chips');
  if (got.key !== key) {
    if (got.pair !== pair.a + '/' + pair.b) { put(chips, `<span>${L('비교하는 중', 'Comparing')}</span>`); rows.set([]); note(''); }
    const v = await api('compare', args);
    if (me !== turn) return;
    if (pairSort.by === 'name') v.items.sort((x, y) => order(x.name, y.name) * pairSort.dir);
    got = { key, v, pair: pair.a + '/' + pair.b };
    rows.box.scrollTop = 0;
  }
  const v = got.v, a = scanOf(pair.a)[0].name, b = scanOf(pair.b)[0].name;
  const tabs = v.across ? [[1, L(`${a}에만`, `Only on ${a}`)], [0, L(`${b}에만`, `Only on ${b}`)], [3, L('둘 다 있음', 'On both')], [2, L('내용이 다름', 'Different')]] : [[0, L('새로 생김', 'Added')], [1, L('없어짐', 'Removed')], [2, L('바뀜', 'Changed')], [3, L('옮김', 'Moved')]];
  put(chips, tabs.map(([i, n]) => `<button data-part="${i}" class="${i === pair.part ? 'on' : ''}" aria-pressed="${i === pair.part}">${esc(n)} ${num(v.parts[i].files)}</button>`).join('') + `<span>${size(v.parts[pair.part].size)}</span>`);
  rows.set(v.items);
  note(v.items.length ? '' : L('해당하는 파일이 없어요.', 'No files here.'));
  foot();
  drawPane();
}
$('body').addEventListener('click', e => {
  const b = e.target.closest('button');
  if (!b) return;
  if (b.dataset.part) { pair.part = +b.dataset.part; sel = null; return draw().catch(fail); }
  if (b.dataset.to) { const k = +b.dataset.side; return twoTo(k, duo[k].path.slice(0, +b.dataset.to)); }
  if (b.id === 'swap') { pair = { a: pair.b, b: pair.a, part: [1, 0][pair.part] ?? pair.part }; sel = null; return draw().catch(fail); }
  if (b.dataset.tag) return openPage('tag', b.dataset.tag);
  if (b.id === 'pa' || b.id === 'pb') {
    e.stopPropagation();
    const side = b.id[1], other = side === 'a' ? pair.b : pair.a;
    return menu(b, S.drives.filter(d => d.scans[0]).map(d => `<h6>${esc(d.name)}</h6>` + d.scans.map(s => `<button role="menuitem" class="${s.id === pair[side] ? 'on' : ''}" data-pair="${side}${s.id}" ${s.id === other ? 'disabled' : ''}>${day(s.at)} ${clock(s.at)}</button>`).join('')).join(''));
  }
  if (b.id === 'tagedit') { e.stopPropagation(); return tagEdit(arg, b); }
  if (b.id === 'addtag') { e.stopPropagation(); return tagMenu(sel, b); }
  if (b.dataset.alone) return openPage('one', b.dataset.alone);
  if (b.dataset.place) return go((sel.places || sel.twins.items)[+b.dataset.place]);
  const k = b.dataset.set;
  if (k) {
    if (page === 'dup') across = k === 'across'; else big = { ...big, folders: k === 'folders' };
    sel = null;
    return draw().catch(fail);
  }
  const item = (n, t, on) => `<button role="menuitem" class="${on ? 'on' : ''}" ${n}>${esc(t)}</button>`;
  if (b.id === 'min') { e.stopPropagation(); menu(b, MINS.map(([n, t]) => item(`data-min="${n}"`, t, n === big.min)).join('')); }
  if (b.id === 'from') { e.stopPropagation(); menu(b, item('data-from=""', L('모든 드라이브', 'All drives'), !big.uuid) + S.drives.filter(d => d.scans[0]).map(d => item(`data-from="${esc(d.uuid)}"`, d.name, d.uuid === big.uuid)).join('')); }
});
function emptyText() {
  const d = drive();
  if (!d) return `<div><h2>${L('외장하드를 연결해 주세요', 'Connect a drive')}</h2>${L('연결하면 왼쪽에 나타나요. 기록을 누르면 파일 목록과 작은 미리보기를 담아 둬요.', 'It will appear on the left. Click Scan to save its file list and small previews.')}</div>`;
  const busy = S.job.running && S.job.uuid === uuid;
  return `<h2>${busy ? L('목록을 기록하는 중이에요', 'Scanning the file list') : L('아직 기록하지 않은 외장하드예요', 'This drive hasn’t been scanned yet')}</h2><p>${busy ? L('목록이 끝나면 바로 볼 수 있어요.', 'You can browse as soon as the list is done.') : L('기록해 두면 연결하지 않아도 파일을 볼 수 있어요. 외장하드는 읽기만 해요.', 'Once scanned, you can browse its files without connecting it. The drive is only read.')}</p>${busy ? '' : queued(uuid) ? `<button class="btn" style="margin-top:16px" data-unq="${esc(uuid)}">${L(`${queued(uuid)}번째로 기다리는 중, 취소`, `Number ${queued(uuid)} in line, cancel`)}</button>` : `<button class="rec big" data-rec="${esc(d.uuid)}">${L('기록', 'Scan')}</button>`}`;
}

// ── 드라이브 정보 ──
/** 지금 연결된 것이 먼저다. 연결한 때를 모르면 마지막으로 기록한 때로 본다. */
const seen = d => (d.connected ? 1e12 : 0) + Math.max(d.seen ?? 0, d.scans[0]?.at ?? 0);
const CARDS = [['name', L('이름순', 'By name'), (a, b) => order(a.name, b.name)], ['free', L('남은 용량순', 'By free space'), (a, b) => free(b) - free(a)], ['total', L('전체 용량순', 'By capacity'), (a, b) => (cap(b)?.total ?? -1) - (cap(a)?.total ?? -1)], ['seen', L('최근 연결순', 'By last connected'), (a, b) => seen(b) - seen(a)], ['at', L('최근 기록순', 'By last scan'), (a, b) => (b.scans[0]?.at ?? 0) - (a.scans[0]?.at ?? 0)]];
let cards = CARDS.find(c => c[0] === localStorage.cards) || CARDS[1];
let listed = CARDS.find(c => c[0] === localStorage.listed) || CARDS[0]; // 사이드바의 순서
const arranged = by => [...S.drives].sort((a, b) => by[2](a, b) || order(a.name, b.name));
const orders = (on, key) => CARDS.map(c => `<button role="menuitem" class="${c === on ? 'on' : ''}" data-${key}="${c[0]}">${c[1]}</button>`).join('');
/** 연결되어 있으면 지금, 아니면 마지막으로 기록한 때의 용량 */
const cap = d => d.now || d.scans[0];
const free = d => cap(d) ? cap(d).total - cap(d).used : -1;
const bar = c => `<div class="b"><i style="width:${(c.used / c.total * 100 || 0).toFixed(1)}%"></i></div>`;
/** 남은 비율: 25% 이상이면 넉넉함(ok), 10%보다 적으면 부족함(low) */
const room = c => { const p = (c.total - c.used) / c.total; return p < .1 ? 'low' : p < .25 ? 'mid' : 'ok'; };
const gauge = c => bar(c).replace('"b"', `"b ${room(c)}"`);
const short = n => size(n).replace('.0 ', ' ');
const ofAll = c => L(`전체 ${short(c.total)}`, `of ${short(c.total)}`);
/** 고른 것이 없으면 제품에 맞는 모양과 서로 다른 색을 쓴다. */
function iconOf(d) {
  const [s, c] = (d.cover || '').split('/');
  if (SHAPE[s] && COLOR[c]) return [s, c];
  const k = Object.keys(COLOR);
  return [/sandisk extreme/i.test(d.info.product) ? 'loop' : d.info.kind === 'SSD' ? 'tile' : 'slim', k[(d.id || 0) % k.length]];
}
const photoOf = d => d.photo && (T ? 'preview://localhost/' : '/preview/') + 'cover/' + d.photo;
const usesPhoto = d => d.photo && (d.cover === 'photo' || !d.cover);
const cover = d => usesPhoto(d) ? `<img src="${photoOf(d)}" alt="">` : icon(...iconOf(d));
const state = d => `<i class="st ${d.connected ? 'c' : ''}"></i>`;
/** 몇 번째로 차례를 기다리는지. 기다리지 않으면 0 */
const queued = id => (S.job.queue || []).indexOf(id) + 1;
const SAME_TOL = 5e6; // 5 MB 미만 차이는 시스템 파일 변동으로 보고 같은 용량으로 친다.
const sameUsage = d => !!(d.connected && d.now && d.scans[0] && Math.abs(d.now.used - d.scans[0].used) < SAME_TOL);
function action(d) {
  const j = S.job;
  if (j.running && j.uuid === d.uuid) return `<small class="pct">${j.phase === 'list' ? L('목록', 'List') : j.total ? Math.floor(j.done / j.total * 100) + '%' : ''}</small>`;
  const n = queued(d.uuid);
  if (n) return `<button class="rec wait" data-unq="${esc(d.uuid)}" title="${L('누르면 차례에서 빼요', 'Click to remove from the line')}" aria-label="${L(`${esc(d.name)}, ${n}번째로 기다리는 중. 누르면 차례에서 빼요`, `${esc(d.name)}, number ${n} in line. Click to remove`)}">${L('대기', 'Wait')} ${n}</button>`;
  if (!d.connected) return '';
  if (sameUsage(d)) return `<button class="rec same" data-rec="${esc(d.uuid)}" title="${L('최근 기록과 용량이 같아요. 누르면 다시 기록해요', 'Same usage as the latest scan. Click to scan again')}" aria-label="${L(`${esc(d.name)} 다시 기록`, `Scan ${esc(d.name)} again`)}">${L('최신', 'Same')}</button>`;
  const diff = d.scans[0] && d.now ? d.now.used - d.scans[0].used : 0;
  const tip = !d.scans[0] ? L('아직 기록하지 않은 드라이브예요', 'Not scanned yet') : diff > 0 ? L(`지난 기록보다 ${size(diff)} 늘었어요`, `${size(diff)} more used since last scan`) : L(`지난 기록보다 ${size(-diff)} 줄었어요`, `${size(-diff)} less used since last scan`);
  return `<button class="rec" data-rec="${esc(d.uuid)}" title="${tip}" aria-label="${L(`${esc(d.name)} 기록`, `Scan ${esc(d.name)}`)}">${L('기록', 'Scan')}</button>`;
}
function drawAll() {
  shown = null; // 여기서 대표 이미지를 바꾸고 드라이브를 열면 정보 칸을 새로 그린다.
  const body = $('body');
  if (shape !== 'all') { shape = 'all'; cols = []; rows = null; body.innerHTML = '<div class="ov"></div>'; }
  const list = arranged(cards), known = list.map(cap).filter(Boolean);
  const total = known.reduce((n, c) => n + c.total, 0), used = known.reduce((n, c) => n + c.used, 0);
  put(body.firstChild, `<div class="tot"><b>${size(total - used)} ${L('남음', 'free')}</b><p>${L(`드라이브 ${list.length}개, 전체 ${size(total)}`, `${some(list.length, 'drive')}, ${size(total)} total`)}</p><button id="order" aria-haspopup="menu">${cards[1]} ▾</button></div><div class="cs">`
    + list.map(d => `<div class="cd" data-card="${esc(d.uuid)}"><div class="im">${cover(d)}</div><div class="nm">${state(d)}<button class="d" data-drive="${esc(d.uuid)}" title="${esc(d.name)}${d.connected ? L(', 연결됨', ', connected') : ''}">${esc(d.name)}</button>${action(d)}</div>`
      + (cap(d) ? `<div class="cp"><span>${size(free(d))} ${L('남음', 'free')}</span><em>${ofAll(cap(d))}</em></div>${gauge(cap(d))}` : '')
      + `<div class="dt">${d.scans[0] ? L(`${day(d.scans[0].at)} 기록`, `Scanned ${day(d.scans[0].at)}`) : L('아직 기록하지 않음', 'Not scanned yet')}</div>${noteOf(d) ? `<div class="nt" title="${esc(noteOf(d))}">${esc(noteOf(d))}</div>` : ''}</div>`).join('') + '</div>');
}
const FORMAT = [[/extended/i, L('Mac OS 확장', 'Mac OS Extended')], [/apfs/i, 'APFS'], [/exfat/i, 'ExFAT'], [/ntfs/i, 'NTFS'], [/fat/i, 'FAT']];
const notes = new Map(); // 이 창에서 고친 드라이브 메모. 저장하기 전에 받은 상태가 새 글을 덮지 않게 한다.
const noteOf = d => (notes.get(d.uuid) ?? d.note ?? '').trim();
const contents = new Map(); // 기록 → [[종류, 개수, 크기]]
/** 디스크에 전원이 들어와 있던 시간을 모두 더한 값 */
function ran(d) {
  const h = d.info.hours;
  return `<small title="${L('디스크에 전원이 들어와 있던 시간을 모두 더한 값이에요.', 'Total time this disk has been powered on.')}">${h ? L(`켜짐 ${num(h)}시간`, `On for ${some(h, 'hour')}`) : d.connected ? L('켜진 시간을 알 수 없어요', 'Power-on time unavailable') : L('켜진 시간은 연결하면 채워져요', 'Connect to read power-on time')}</small>`;
}
function driveInfo(d, scan) {
  const i = d.info, c = cap(d), k = contents.get(scan);
  if (!k) api('contents', { scan }).then(v => { contents.set(scan, v); drawPane(true); }, fail);
  const type = [{ SSD: 'SSD', HDD: L('하드디스크', 'Hard disk') }[i.kind], i.bus && i.bus + L(' 연결', ''), i.format && (FORMAT.find(f => f[0].test(i.format))?.[1] || i.format)].filter(Boolean).join(', ');
  const unknown = d.connected ? L('이 제품에서는 알 수 없어요', 'Not available for this product') : L('외장하드를 연결하면 채워져요', 'Connect the drive to fill this in');
  const inside = [2, 1, 3, 4].map(n => k?.find(x => x[0] === n)).filter(Boolean).map(([n, m, z]) => L(`${KIND[n][0]} ${num(m)}개 ${size(z)}`, `${n === 4 ? num(m) + ' audio' : some(m, KIND[n][0].toLowerCase())} ${size(z)}`)).join(', ');
  return `<div class="tp"><button class="ph" data-act="cover" title="${L('대표 이미지 바꾸기', 'Change picture')}" aria-label="${L('대표 이미지 바꾸기', 'Change picture')}">${cover(d)}</button><div><div class="hd"><h2>${esc(d.name)}</h2>${ran(d)}</div><div class="big">${size(free(d))} ${L('남음', 'free')}</div>${gauge(c)}<div class="ends"><span>${size(c.used)} ${L('사용', 'used')}</span><span>${ofAll(c)}</span></div></div></div>
    <dl><dt>${L('모델', 'Model')}</dt><dd>${esc(i.product || unknown)}</dd><dt>${L('종류', 'Type')}</dt><dd>${esc(type || unknown)}</dd><dt>${L('내용', 'Contents')}</dt><dd>${k ? inside || L('파일 없음', 'No files') : ''}</dd></dl>
    <textarea placeholder="${L('이 외장하드에 메모 쓰기', 'Write a note for this drive')}" aria-label="${L('외장하드 메모', 'Drive note')}" maxlength="2000"></textarea>
    <h3>${L('기록', 'Scans')}</h3>${d.scans.map(s => `<button class="rc ${s.id === scan ? 'on' : ''}" data-open="${s.id}"><span>${day(s.at)} ${clock(s.at)}</span><em>${s.pvTotal == null ? L('목록만', 'List only') : L('미리보기 ', '') + num(s.pvDone) + (s.pvDone < s.pvTotal ? ' / ' + num(s.pvTotal) : '') + L('개', ' previews')}</em></button>`).join('')}`;
}

// ── 대표 이미지 고르기 ──
const CLOSE = `<button class="x" data-no aria-label="${L('닫기', 'Close')}" title="${L('닫기', 'Close')}">${svg(ICON.x)}</button>`;
let edit = null; // {d, tab, shape, color, file, url}
function editCover(d) {
  const [s, c] = iconOf(d);
  edit = { d, tab: usesPhoto(d) ? 'photo' : 'icon', shape: s, color: c, file: null, url: photoOf(d) };
  drawCover();
  $('pick').showModal();
}
function drawCover(text) {
  const e = edit, p = e.tab === 'photo', now = p ? e.url ? `<img src="${e.url}" alt="">` : `<em>${L('사진 없음', 'No photo')}</em>` : icon(e.shape, e.color);
  const tab = (k, n) => `<button data-tab="${k}" class="${e.tab === k ? 'on' : ''}" aria-pressed="${e.tab === k}">${n}</button>`;
  $('pick').innerHTML = `<h4>${L('대표 이미지', 'Drive Picture')}<div class="seg">${tab('icon', L('아이콘', 'Icon'))}${tab('photo', L('사진', 'Photo'))}</div>${CLOSE}</h4><div class="pk"><div class="now">${now}<p>${esc(e.d.name)}</p></div><div>`
    + (p ? `<div class="up"><p>${L('외장하드를 찍은 사진을 넣으면 실물을 찾기 쉬워요.', 'A photo of the drive makes it easier to find on your shelf.')}</p><button class="btn" data-file>${e.url ? L('다른 사진 고르기', 'Choose another photo') : L('사진 고르기', 'Choose a photo')}</button><p role="alert">${text || ''}</p></div>`
      : `<div class="sh">${Object.entries(SHAPE).map(([k, n]) => `<button data-shape="${k}" class="${k === e.shape ? 'on' : ''}" aria-pressed="${k === e.shape}">${icon(k, e.color)}${n}</button>`).join('')}</div><div class="cl">${Object.entries(COLOR).map(([k, c]) => `<button data-color="${k}" class="${k === e.color ? 'on' : ''}" aria-pressed="${k === e.color}" aria-label="${TINT[k]}" title="${TINT[k]}" style="background:${c[0]}"></button>`).join('')}</div>`)
    + `</div></div><div class="bt"><button class="btn" data-no>${L('취소', 'Cancel')}</button><button class="btn go" data-ok ${p && !e.url ? 'disabled' : ''}>${L('적용', 'Apply')}</button></div>`;
}
const TINT = { graphite: L('진회색', 'Graphite'), navy: L('남색', 'Navy'), blue: L('파랑', 'Blue'), sky: L('하늘색', 'Sky blue'), silver: L('은색', 'Silver'), black: L('검정', 'Black'), red: L('빨강', 'Red'), orange: L('주황', 'Orange'), green: L('초록', 'Green') };
const base64 = file => new Promise((ok, no) => { const r = new FileReader(); r.onload = () => ok(r.result.slice(r.result.indexOf(',') + 1)); r.onerror = no; r.readAsDataURL(file); });
$('pick').onclick = async ev => {
  const b = ev.target.closest('button'), e = edit;
  if (!b) return;
  const { tab, shape: s, color: c } = b.dataset;
  if (tab) e.tab = tab; else if (s) e.shape = s; else if (c) e.color = c;
  if (tab || s || c) { drawCover(); return $('pick').querySelector(tab ? `[data-tab=${tab}]` : s ? `[data-shape=${s}]` : `[data-color=${c}]`).focus({ focusVisible: false }); }
  if ('file' in b.dataset) return $('file').click();
  if ('no' in b.dataset) return $('pick').close();
  b.disabled = true;
  try {
    await api('cover', { uuid: e.d.uuid, cover: e.tab === 'photo' ? 'photo' : e.shape + '/' + e.color, photo: e.tab === 'photo' && e.file ? await base64(e.file) : null });
    $('pick').close();
    await refresh();
  } catch (x) { if (edit === e && e.tab === 'photo') drawCover(esc(x)); else { $('pick').close(); fail(x); } }
};
$('pick').onclose = () => { if (edit?.file) URL.revokeObjectURL(edit.url); edit = null; $('pick').innerHTML = ''; };
$('file').onchange = () => {
  const f = $('file').files[0];
  $('file').value = '';
  if (!f || !edit) return;
  if (f.size > 60e6) return drawCover(L('60 MB보다 큰 사진은 넣을 수 없어요.', 'Photos larger than 60 MB can’t be used.'));
  if (edit.file) URL.revokeObjectURL(edit.url);
  Object.assign(edit, { file: f, url: URL.createObjectURL(f) });
  drawCover();
};

function head() {
  const d = drive();
  $('back').disabled = !back.length; $('fwd').disabled = !fwd.length;
  $('views').hidden = !find && !at.scan;
  for (const b of $('tools').children) { b.className = toolOn(b.dataset.tool) ? 'on' : ''; if (b.dataset.tool !== 'out') b.setAttribute('aria-pressed', toolOn(b.dataset.tool)); }
  strip();
  loadMarks();
  for (const b of $('views').children) { b.className = b.dataset.v === mode() ? 'on' : ''; b.setAttribute('aria-pressed', b.dataset.v === mode()); }
  $('date').hidden = !!find || !at.scan;
  if (at.scan) { const s = scanOf(at.scan)[1]; $('date').innerHTML = (s ? L('', 'Scanned ') + day(s.at) + (d.scans.some(x => x !== s && day(x.at) === day(s.at)) ? ' ' + clock(s.at) : '') + L(' 기록', '') : '') + svg(ICON.down); }
  const t = $('title');
  if (find) put(t, L('검색', 'Search'));
  else if (page === 'tag') put(t, L('태그', 'Tag'));
  else if (page === 'two') put(t, `<button data-act="cmp">${L('비교', 'Compare')}</button> <i>/</i> ${L('들어 있는 폴더', 'Enclosing folders')}`);
  else if (page) put(t, arg ? `<button data-act="one">${L('한 곳에만 있는 파일', 'Files in One Place')}</button> <i>/</i> ${esc(S.drives.find(x => x.uuid === arg)?.name || '')}` : PAGES.find(p => p[0] === page)[1]);
  else if (view === 'cols' || !at.path.length) put(t, d ? esc(d.name) : 'CaptureDrive');
  else {
    const p = [{ name: d.name }, ...at.path], cut = p.length > 4;
    put(t, p.map((x, i) => i === p.length - 1 ? esc(x.name) : cut && i === 1 ? '<i>…</i>' : cut && i < p.length - 2 ? '' : `<button data-up="${i}">${esc(x.name)}</button>`).filter(Boolean).join(' <i>/</i> '));
  }
  put($('listed'), S.drives.length > 1 ? listed[1] + svg(ICON.down) : '');
  put($('drives'), arranged(listed).map(x => {
    const c = cap(x);
    return `<div class="it ${!find && x.uuid === uuid ? 'on' : ''}"><button class="d" data-drive="${esc(x.uuid)}" title="${esc(x.name)}${x.connected ? L(', 연결됨', ', connected') : ''}">${state(x)}<span>${esc(x.name)}</span>${c ? `<div class="u">${gauge(c)}<small><b class="${room(c)}">${short(free(x))}</b> ${L('남음', 'free')}</small><small>${ofAll(c)}</small></div>` : ''}</button>${action(x)}</div>`;
  }).join(''));
  put($('all'), `<button class="all ${page === 'all' && !find ? 'on' : ''}" data-act="all">${svg(ICON.all)}${L('모든 드라이브', 'All Drives')}</button>`);
  const idle = S.drives.filter(x => x.connected && !queued(x.uuid) && !(S.job.running && S.job.uuid === x.uuid));
  menuState();
  put($('recall'), idle.length > 1 ? `<button class="link" data-act="recall">${L('모두 기록', 'Scan all')}</button>` : '');
  put($('tags'), S.tags.length ? `<h6>${L('태그', 'Tags')}</h6>` + S.tags.map(t => `<button class="all ${page === 'tag' && arg === t.name && !find ? 'on' : ''}" data-tagpage="${esc(t.name)}" title="${esc(t.name)}"><i class="dotb" ${hue(t.name)}></i><span>${esc(t.name)}</span><small>${num(t.count)}</small></button>`).join('') : '');
  $('chips').hidden = !find;
  if (find) put($('chips'), [['all', L('전체', 'All')], [0, L('폴더', 'Folders')], [1, L('사진', 'Photos')], [2, L('영상', 'Videos')], [3, L('문서', 'Documents')]].map(([k, n]) => `<button data-k="${k}" class="${String(k) === find.kind ? 'on' : ''}">${n} ${num(find.counts[k] || 0)}</button>`).join(''));
  foot();
}
function foot() {
  const left = [], d = drive(), s = scanOf(at.scan)[1], j = S.job;
  let right = '';
  if (find) {
    const n = find.counts.all || 0;
    left.push(find.loading ? L('찾는 중', 'Searching') : n ? L(`드라이브 ${find.counts.drives}개에서 ${num(n)}개 찾음`, `${some(n, 'result')} on ${some(find.counts.drives, 'drive')}`) : L('찾은 것이 없어요', 'Nothing found'));
    if ((find.kind === 'all' ? n : find.counts[find.kind] || 0) > find.items.length) left.push(find.view === 'cols' ? '' : L(`앞의 ${num(find.items.length)}개만 보여요`, `Showing the first ${num(find.items.length)}`));
  } else if (d) {
    left.push(d.connected ? L('연결됨', 'Connected') : S.ready ? L('연결 안 됨', 'Not connected') : L('연결 확인 중', 'Checking connection'));
    if (s) {
      left.push(L(`파일 ${num(s.files)}개`, some(s.files, 'file')));
      if (s.unreadable) left.push(L(`읽지 못한 항목 ${num(s.unreadable)}개`, `${some(s.unreadable, 'item')} couldn’t be read`));
    }
  } else if (page === 'all') left.push(S.ready ? S.drives.filter(x => x.connected).length + L('개 연결됨', ' connected') : L('연결 확인 중', 'Checking connection'));
  else if (page === 'two') left.push(...duo.map((d, k) => scanOf(d.scan)[0]?.name + ' ' + L(`${num(duoRows[k]?.items.length || 0)}개 항목`, some(duoRows[k]?.items.length || 0, 'item'))));
  else if (page) {
    const v = got.v;
    if (rows && v?.count > v?.items?.length) left.push(L(`${num(v.count)}개 중 앞의 ${num(v.items.length)}개만 보여요`, `Showing the first ${num(v.items.length)} of ${num(v.count)}`));
    else if (rows && v?.count) left.push(L(`${num(v.count)}개`, some(v.count, 'item')));
    left.push(page === 'cmp' ? L('폴더째 같은 처지면 폴더 하나로 보여요. 해시가 없는 기록은 이름과 크기와 수정일로 비교', 'Whole folders are shown as one row. Scans without hashes are compared by name, size and date') + ([pair.a, pair.b].some(i => scanOf(i)[1]?.unreadable) ? L('. 읽지 못한 폴더는 빠져 있어요', '. Unreadable folders are left out') : '') : page === 'big' || page === 'tag' ? L('드라이브마다 가장 최근 기록 기준', 'Based on each drive’s latest scan') : L('크기와 해시가 같거나, 이름과 크기와 수정일이 같으면 같은 파일로 봄', 'Identical means same size and hash, or same name, size and date'), ...page !== 'dup' && page !== 'one' ? [] : [L('기록한 외장하드끼리만 비교', 'Scanned drives only')]);
  }
  if (j.running) {
    const w = j.uuid === uuid ? '' : (S.drives.find(x => x.uuid === j.uuid)?.name || '') + ' ';
    let run = j.phase === 'list' ? `<b>${esc(w)}${L(`목록 기록 중 ${num(j.done)}개`, `Scanning list, ${num(j.done)}`)}</b>` : `<b>${esc(w)}${j.phase === 'print' ? L('해시와 촬영 정보 담는 중', 'Saving hashes and shot info') : L('미리보기 담는 중', 'Saving previews')} ${num(j.done)} / ${num(j.total)}</b><div class="sb"><i style="width:${j.total ? j.done / j.total * 100 : 0}%"></i></div>`;
    if (j.queue?.length) run += `<em>${L('다음', 'Next:')} ${esc(S.drives.find(x => x.uuid === j.queue[0])?.name || '')}${j.queue.length > 1 ? L(` 외 ${j.queue.length - 1}개`, ` and ${j.queue.length - 1} more`) : ''}</em>`;
    run += `<button class="stop" data-act="stop">${L('멈추기', 'Stop')}</button>`;
    right = `<div class="run">${run}</div>`;
  } else if (!find && s && s === d?.scans[0] && (s.pvTotal == null || s.pvDone < s.pvTotal)) {
    right = `<span>${s.pvTotal == null ? L('아직 미리보기가 없는 기록', 'No previews in this scan yet') : L('미리보기 ', 'Previews ') + num(s.pvDone) + ' / ' + num(s.pvTotal)}</span>` + (d.connected ? `<button class="link" data-act="capture">${s.pvTotal == null ? L('미리보기 담기', 'Save previews') : L('이어서 담기', 'Continue')}</button>` : '');
  } else if (!find && s && s === d?.scans[0] && (s.fpTotal == null || s.fpDone < s.fpTotal)) {
    right = `<span>${s.fpTotal == null ? L('해시와 촬영 정보가 없는 기록', 'No hashes or shot info in this scan') : L('해시와 촬영 정보 ', 'Hashes and shot info ') + num(s.fpDone) + ' / ' + num(s.fpTotal)}</span>` + (d.connected ? `<button class="link" data-act="capture">${s.fpTotal == null ? L('담기', 'Save') : L('이어서 담기', 'Continue')}</button>` : '');
  }
  put($('stat'), left.filter(Boolean).map(x => `<span>${esc(x)}</span>`).join('') + '<div class="sp"></div>' + right);
}

// ── 고른 파일 ──
let shown = null, wait = 0, unsaved = null;
async function flush() {
  if (!unsaved) return;
  const u = unsaved;
  unsaved = null;
  try { await api(u.item ? 'memo' : 'note', u.args); } catch (e) { return fail(e); }
  if (!u.item) return;
  const on = !!u.args.text.trim();
  if (u.item.memo !== on) { u.item.memo = on; repaint(); }
}
/** 고른 파일과 겹치는 것들의 위치 */
async function drawTwins(x) {
  const k = stamp();
  if (x.twins?.key !== k) {
    try { x.twins = { key: k, ...await api('twins', { scan: x.scan, id: x.id }) }; } catch (e) { return fail(e); }
  }
  const box = pane.querySelector('.tws');
  if (sel !== x || !box || !level(x)) return;
  const t = x.twins;
  box.innerHTML = `<h6>${L(`겹치는 ${x.kind ? '파일' : '폴더'} ${num(t.count)}개`, some(t.count, x.kind ? 'duplicate file' : 'duplicate folder'))}</h6>` + t.items.map((p, i) => `<div class="lc">${cover(scanOf(p.scan)[0])}<b>${esc(p.drive)}</b><button class="link" data-place="${i}">${L('위치 열기', 'Show')}</button><small>${esc([p.where || TOP, p.name !== x.name && L('이름 ', 'named ') + p.name, !p.same && L('수정일 ', 'modified ') + (p.mtime ? day(p.mtime) : L('모름', 'unknown')), p.hash ? L('해시 같음', 'same hash') : L('해시 확인 안 됨', 'hash not checked')].filter(Boolean).join(', '))}</small></div>`).join('') + (t.count > t.items.length ? `<p class="more">${L(`그 밖 ${num(t.count - t.items.length)}곳`, `${num(t.count - t.items.length)} more`)}</p>` : '');
}
// ── 태그 ──
const tagRow = x => (x.tags || []).map(t => `<button data-tag="${esc(t)}" title="${L('이 태그가 붙은 것 모두 보기', 'Show everything with this tag')}"><i class="dotb" ${hue(t)}></i>${esc(t)}</button>`).join('') + `<button id="addtag" aria-haspopup="menu">＋ ${L('태그', 'Tag')}</button>`;
/** 같은 항목을 담고 있는 다른 목록도 함께 고친다. */
function retag(x, tags) {
  for (const k of [...kids.keys()]) if (!k.startsWith(x.scan + '/')) kids.delete(k);
  const all = [...kids.values()].flat().filter(y => y.id === x.id);
  for (const y of [...find?.items || [], ...[...find?.tree.values() || []].flat()]) if (y.scan === x.scan && y.id === x.id) all.push(y);
  [x, ...all].forEach(y => { y.tags = tags; });
}
function tagMenu(x, button, point) {
  const list = () => S.tags.map(t => `<button role="menuitemcheckbox" aria-checked="${x.tags.includes(t.name)}" class="${x.tags.includes(t.name) ? 'on' : ''}" data-t="${esc(t.name)}"><i class="dotb" ${hue(t.name)}></i>${esc(t.name)}</button>`).join('');
  const off = x.tags.map(t => `<button role="menuitem" data-off="${esc(t)}"><i class="dotb" ${hue(t)}></i>${L(`'${esc(t)}' 태그에서 제외`, `Remove tag “${esc(t)}”`)}</button>`).join('');
  menu(button, `${off && off + '<hr>'}<input placeholder="${L('새 태그 쓰고 Enter', 'New tag, then Enter')}" aria-label="${L('새 태그', 'New tag')}" maxlength="30" spellcheck="false" autocomplete="off"><div>${list()}</div>`, point);
  const m = $('menu'), i = m.querySelector('input');
  if (m.hidden) return;
  m.querySelectorAll('[data-off]').forEach(b => { b.onclick = () => put(b.dataset.off, false); });
  const put = async (tag, on) => {
    try {
      retag(x, await api('tag', { scan: x.scan, node: x.id, tag, on }));
      S = await api('state');
      if (i.isConnected) { m.querySelector('div').innerHTML = list(); m.querySelectorAll('[data-off]').forEach(b => { b.hidden = !x.tags.includes(b.dataset.off); }); }
      head();
      repaint();
      const r = pane.querySelector('.tgs');
      if (r && sel?.id === x.id && sel.scan === x.scan) { sel.tags = x.tags; r.innerHTML = tagRow(sel); }
      if (page === 'tag' && !find) draw().catch(fail);
    } catch (e) { fail(e); }
  };
  m.querySelector('div').onclick = e => { const t = e.target.closest('[data-t]')?.dataset.t; e.stopPropagation(); if (t) put(t, !x.tags.includes(t)); };
  i.onclick = e => e.stopPropagation();
  i.onkeydown = e => { if (e.key === 'Enter' && !e.isComposing && e.keyCode !== 229 && i.value.trim()) { put(i.value, true); i.value = ''; } };
}
/** 이름과 색 바꾸기, 지우기 */
function tagEdit(name, button, point) {
  const t = S.tags.find(t => t.name === name);
  menu(button, `<input value="${esc(name)}" aria-label="${L('태그 이름', 'Tag name')}" maxlength="30" spellcheck="false" autocomplete="off"><div class="hues">${HUE.map(([n, c], i) => `<button data-h="${i}" class="${i === t.color ? 'sel' : ''}" aria-label="${n}" title="${n}" style="background:${c}"></button>`).join('')}</div><hr><button role="menuitem" data-kill>${L('태그 지우기', 'Delete tag')}</button>`, point);
  const m = $('menu'), i = m.querySelector('input');
  if (m.hidden) return;
  const done = async now => {
    kids.clear();
    got = { key: '' };
    if (sel?.tags) sel.tags = [...new Set(sel.tags.map(x => x === name ? now : x).filter(Boolean))].sort();
    for (const h of [...back, ...fwd]) if (h.page === 'tag' && h.arg === name && now) h.arg = now;
    if (page === 'tag' && arg === name && now) arg = now;
    S = await api('state');
    if (find) await search(true); else await draw();
    if (sel && !sel.drv) drawPane(true);
  };
  const save = async (to, color) => {
    to = to.trim().replace(/\s+/g, ' ');
    if (!to || to === name && color === t.color) return;
    m.hidden = true;
    if (to !== name && S.tags.some(x => x.name === to) && !await ask(L(`'${to}' 태그와 합칠까요?`, `Merge with “${to}”?`), L('두 태그가 하나가 돼요. 합친 뒤에는 다시 나눌 수 없어요.', 'The two tags become one. This can’t be undone.'), L('합치기', 'Merge'))) return;
    try { await done(await api('tagEdit', { tag: name, name: to, color })); } catch (e) { fail(e); }
  };
  i.onclick = e => e.stopPropagation();
  i.onkeydown = e => { if (e.key === 'Enter' && !e.isComposing && e.keyCode !== 229) save(i.value, t.color); };
  m.querySelector('.hues').onclick = e => { const h = e.target.dataset.h; e.stopPropagation(); if (h) save(i.value || name, +h); };
  m.querySelector('[data-kill]').onclick = async () => {
    if (!await ask(L(`'${name}' 태그를 지울까요?`, `Delete the tag “${name}”?`), L(`${num(t.count)}개에서 이 태그가 떨어져요. 파일은 그대로예요. 되돌릴 수 없어요.`, `It will be removed from ${some(t.count, 'item')}. Your files stay as they are. This can’t be undone.`), L('지우기', 'Delete'))) return;
    try { await api('tagDelete', { tag: name }); await done(''); } catch (e) { fail(e); }
  };
}
/** 사진과 영상에 적힌 촬영 정보 */
function shooting(x, p) {
  const i = p.info || {}, w = p.w || i.w, h = p.h || i.h, n = (v, d) => +v.toFixed(d);
  const how = [i.mm && n(i.mm, 1) + ' mm', i.f && 'f/' + n(i.f, 1), i.t && (i.t < .4 ? '1/' + Math.round(1 / i.t) : n(i.t, 1)) + L('초', ' s'), i.iso && 'ISO ' + i.iso].filter(Boolean).join(', ');
  const at = i.at && i.at.replace(/^(\d+)-0?(\d+)-0?(\d+)/, (_, y, m, d) => day(new Date(y, m - 1, d) / 1000));
  return [w && h && [L('해상도', 'Resolution'), `${w} × ${h}`], p.seconds && [L('길이', 'Length'), span(p.seconds)[1]], i.codec && [L('코덱', 'Codec'), i.codec + (i.fps ? `, ${n(i.fps, 3)} fps` : '')],
    at && [x.kind === 1 || i.cam ? L('찍은 날', 'Taken') : L('만든 날', 'Created'), at], i.cam && [L('카메라', 'Camera'), i.cam], i.lens && [L('렌즈', 'Lens'), i.lens], how && [L('촬영값', 'Exposure'), how]];
}
const repaint = () => { if (shape === 'two') duoRows.forEach(r => r.paint()); cols.forEach(c => c.rows.paint()); rows?.paint(); };
function drawPane(again) {
  const far = !!find || !!page; // 여러 드라이브에서 모은 목록
  const k = sel ? sel.scan + '/' + sel.id + '/' + far : far ? '' : 'd' + at.scan;
  if (k === shown && !again) return;
  const same = k === shown;
  flush();
  shown = k;
  clearTimeout(wait);
  pane.classList.toggle('dv', sel ? !!sel.drv : !far);
  if (!sel || sel.drv) {
    const d = sel ? scanOf(sel.scan)[0] : drive(), html = !d || !sel && far ? `<p class="hint">${L('파일을 고르면 미리보기가 보여요', 'Select a file to see its preview')}</p>` : driveInfo(d, sel ? sel.scan : at.scan);
    const was = same && pane.querySelector('textarea');
    // 메모를 쓰는 중에는 다시 그리지 않는다. 한글 조합이 끊긴다.
    if (again && (pane.info === html || was && was === document.activeElement)) return;
    pane.innerHTML = pane.info = html;
    const memo = pane.querySelector('textarea');
    if (memo) {
      memo.value = notes.get(d.uuid) ?? d.note;
      memo.oninput = () => { notes.set(d.uuid, memo.value); unsaved = { args: { uuid: d.uuid, text: memo.value } }; clearTimeout(memo.t); memo.t = setTimeout(flush, 600); };
      memo.onblur = flush;
    }
    return;
  }
  const x = sel, [d, s] = scanOf(x.scan);
  if (!d) return;
  const old = again && pane.querySelector('textarea');
  const facts = (extra, where) => [...extra, far && [L('드라이브', 'Drive'), d.name], !x.kind && [L('안에', 'Contains'), L(`파일 ${num(x.files)}개`, some(x.files, 'file'))], x.mtime != null && [L('수정일', 'Modified'), day(x.mtime) + ' ' + clock(x.mtime)], [L('기록일', 'Scanned'), day(s.at)], where && [L('위치', 'Location'), where]]
    .filter(Boolean).map(([a, b]) => `<dt>${a}</dt><dd>${esc(b)}</dd>`).join('');
  pane.innerHTML = `<div class="shot ${x.kind === 3 ? 'doc' : ''}">${x.pv ? `<img src="${shot(x.scan, x.id)}" alt="">` : svg(KIND[x.kind][1])}</div>
    <h2>${esc(x.name)}</h2><div class="k">${kindName(x)}, ${size(x.size)}${x.blocked ? L(', 읽지 못한 폴더가 있어요', ', some folders couldn’t be read') : ''}</div>${x.places ? x.places.map((p, i) => `<div class="lc">${cover(scanOf(p.scan)[0] || d)}<b>${esc(p.drive)}</b><button class="link" data-place="${i}">${L('위치 열기', 'Show')}</button><small>${esc((p.where || TOP) + (p.name !== x.name ? L(', 이름 ', ', named ') + p.name : ''))}</small></div>`).join('') + (x.count > x.places.length ? `<p class="more">${L(`그 밖 ${num(x.count - x.places.length)}곳`, `${num(x.count - x.places.length)} more`)}</p>` : '') : `<dl>${facts([])}</dl><div class="tgs">${tagRow(x)}</div>
    <textarea placeholder="${L('메모 쓰기', 'Write a note')}" aria-label="${L('메모', 'Note')}" maxlength="2000" disabled></textarea>`}
    <div class="tws"></div><div class="acts">${x.places ? '' : far ? `<button class="btn" data-act="go">${L('들어 있는 폴더 열기', 'Open enclosing folder')}</button>` : ''}${(d.connected || x.pair && scanOf(x.pair.scan)[0]?.connected) && !x.places ? `<button class="btn" data-act="reveal">${L('Finder에서 위치 보기', 'Show in Finder')}</button>` : ''}</div>`;
  if (!x.places && level(x)) drawTwins(x);
  const note = pane.querySelector('textarea');
  if (old) { note.value = old.value; note.disabled = old.disabled; }
  // 화살표로 빠르게 넘길 때 지나친 파일까지 미리보기를 만들지 않는다.
  wait = setTimeout(async () => {
    const box = pane.querySelector('.shot');
    const slow = setTimeout(() => { if (shown === k && !x.pv && d.connected) box.innerHTML = `<p>${L('미리보기를 담는 중이에요', 'Saving the preview')}</p>`; }, 200);
    let p;
    try { p = await api('preview', { scan: x.scan, node: x.id }); } catch (e) { return fail(e); } finally { clearTimeout(slow); }
    if (shown !== k || !box.isConnected) return; // 그사이 다시 그렸으면 새로 그린 쪽이 채운다.
    const note = pane.querySelector('textarea') || {};
    if (note.disabled) { note.value = p.memo; note.disabled = false; }
    note.oninput = () => { unsaved = { args: { scan: x.scan, node: x.id, text: note.value }, item: x }; clearTimeout(note.t); note.t = setTimeout(flush, 600); };
    note.onblur = flush;
    if (p.status === 'ready') {
      if (!x.pv) { x.pv = true; repaint(); box.innerHTML = `<img src="${shot(x.scan, x.id)}" alt="">`; }
      if (p.seconds) box.insertAdjacentHTML('beforeend', `<span class="du">${span(p.seconds)[0]}</span>`);
      if (x.kind === 3) pane.querySelector('.k').append(L(', 첫 쪽만 보여요', ', first page only'));
    } else {
      const t = { none: L('미리보기 없음', 'No preview'), skipped: L('번호가 이어지는 이미지라 일부만 담았어요', 'Part of an image sequence, so only some previews are saved'), changed: L('기록한 뒤에 바뀌었거나 없어진 파일이에요. 다시 기록하면 보여요', 'This file changed or disappeared after the scan. Scan again to see it'), off: L('이 드라이브는 문서 미리보기를 꺼 두었어요', 'Document previews are off for this drive'), pending: L('아직 미리보기가 없어요. 외장하드를 연결하고 기록하면 보여요', 'No preview yet. Connect the drive and scan it') }[p.status];
      box.innerHTML = t ? `<p>${t}</p>` : svg(KIND[x.kind][1]);
    }
    if (!x.places) pane.querySelector('dl').innerHTML = facts(shooting(x, p), p.where || TOP);
  }, x.pv || x.kind === 0 ? 0 : 130);
}

// ── 이동 ──
const snap = () => ({ uuid, page, arg, at, sel, duo, side });
function remember(was = snap()) { back.push(was); if (back.length > 100) back.shift(); fwd.length = 0; }
function restore(h) { closeFind(); ({ uuid, page, arg, at, sel, duo, side } = h); draw().catch(fail); }
function travel(from, to) { if (from.length) { to.push(snap()); restore(from.pop()); } }

function choose(x, depth) {
  const was = snap();
  if (find && depth != null) {
    const path = [...route().slice(0, depth), ...x.kind ? [] : [{ id: x.id, name: x.name }]];
    sel = x;
    find.at = { scan: x.scan, path: path.slice(1) };
    return draw().catch(fail);
  }
  sel = x && (x.scan ? x : Object.assign(x, { scan: at.scan }));
  if (depth != null) {
    const path = at.path.slice(0, depth);
    if (!x.kind) path.push({ id: x.id, name: x.name });
    if (path.length !== at.path.length || path.at(-1)?.id !== at.path.at(-1)?.id) { remember(was); at = { scan: at.scan, path }; }
    return draw().catch(fail);
  }
  repaint();
  drawPane();
}
function enter(x) { remember(); at = { scan: at.scan, path: [...at.path, { id: x.id, name: x.name }] }; sel = null; draw().catch(fail); }
async function go(x) {
  try {
    const path = await api('path', { scan: x.scan, node: x.parent });
    const list = await load(x.scan, x.parent);
    remember();
    closeFind();
    uuid = scanOf(x.scan)[0].uuid;
    page = arg = '';
    sel = list.find(y => y.id === x.id);
    sel.scan = x.scan;
    // 칸 보기에서는 고른 폴더가 열려 있다.
    at = { scan: x.scan, path: view === 'cols' && !x.kind ? [...path, { id: x.id, name: x.name }] : path };
    await draw();
    center();
  } catch (e) { fail(e); }
}
function center() {
  const r = mode() === 'cols' ? cols[route().length - (sel && !sel.kind ? 1 : 0)]?.rows : rows, i = r && sel ? r.items.findIndex(x => x.id === sel.id) : -1;
  if (i >= 0) r.show(i);
}
function open(d, scan) {
  if (uuid || page) remember();
  closeFind();
  uuid = d.uuid;
  page = arg = '';
  localStorage.drive = uuid;
  at = { scan: scan ?? d.scans[0]?.id ?? null, path: [] };
  sel = null;
  draw().catch(fail);
}
function openPage(p, a = '', set) {
  if (uuid || page && (page !== p || arg !== a)) remember();
  closeFind();
  uuid = null;
  page = p;
  arg = a;
  if (p === 'all') localStorage.drive = '*';
  at = { scan: null, path: [] };
  sel = null;
  set?.();
  draw().catch(fail);
}
/** 같은 폴더를 보던 채로 다른 날짜의 기록으로 옮긴다. */
async function jump(scan) {
  const names = at.path.map(p => p.name), path = [];
  let parent = 0;
  for (const n of names) {
    const x = (await load(scan, parent)).find(x => !x.kind && x.name === n);
    if (!x) break;
    path.push({ id: x.id, name: n });
    parent = x.id;
  }
  const old = find && sel, want = sel && sel.scan === at.scan ? sel.name : null;
  const list = await load(scan, parent);
  sel = want && path.length === names.length ? list.find(x => x.name === want) || null : null;
  if (sel) sel.scan = scan;
  if (old) sel = old; // 찾은 것을 보고 있으면 고른 것을 그대로 둔다.
  at = { scan, path };
  await draw();
}
const reveal = () => sel && scanOf(sel.scan)[0]?.connected && api('reveal', { scan: sel.scan, node: sel.id }).catch(fail);

// ── 검색 ──
let typing = 0, asked = 0;
function closeFind() { if (find) { find = null; sel = null; shape = ''; } $('q').value = ''; asked++; clearTimeout(typing); fold(); }
/** 쓰지 않을 때는 아이콘만 남긴다. */
function fold() {
  const on = !!find || !!$('q').value || document.activeElement === $('q');
  $('searchbox').classList.toggle('open', on);
  $('finder').setAttribute('aria-expanded', on);
}
function unfold() { $('searchbox').classList.add('open'); $('finder').setAttribute('aria-expanded', true); $('q').focus(); $('q').select(); }
// 누르는 순간 입력 칸이 닫히면 다시 열리므로 초점을 빼앗지 않는다.
$('finder').onmousedown = e => e.preventDefault();
$('finder').onclick = () => {
  if (!$('searchbox').classList.contains('open')) return unfold();
  const was = !!find;
  $('q').blur();
  closeFind();
  if (was) draw().catch(fail);
};
async function search(again) {
  const q = $('q').value.trim(), me = ++asked;
  if (!q) { if (find) { closeFind(); draw().catch(fail); } return; }
  const kind = find?.kind || 'all';
  try {
    const s = find?.sort || {};
    const r = await api('search', { q, kind, by: s.by, down: s.dir < 0 });
    if (me !== asked) return;
    // 서버는 글자 코드 순서로 앞의 것을 골라 준다. 보이는 순서는 사람이 읽는 순서로 맞춘다.
    if (s.by) r.items.sort((x, y) => (s.by === 'name' ? (x.kind > 0) - (y.kind > 0) : 0) || compare[s.by](x, y) * s.dir);
    find = { q, kind, sort: s, view: find?.view || localStorage.findView || 'list', at: { scan: r.drives[0]?.scan ?? null, path: [] }, tree: new Map(), ...r };
    sel = again && sel ? r.items.find(isSel) || null : null;
    if (rows && shape.startsWith('find')) rows.box.scrollTop = 0;
    await draw();
  } catch (e) { fail(e); }
}
$('q').oninput = () => { clearTimeout(typing); typing = setTimeout(search, 180); };
$('chips').onclick = e => { const k = e.target.dataset.k; if (k) { find.kind = k; search(); } };

// ── 내보내기 ──
let out = null; // {summary, list, memos, drives, open, sizes}
function openOut() {
  out = { summary: true, list: true, memos: true, drives: S.drives.filter(d => d.scans[0]).map(d => d.uuid), open: false, sizes: {} };
  if (!out.drives.length) return say(L('먼저 외장하드를 기록해 주세요.', 'Scan a drive first.'));
  out.all = out.drives.length;
  drawOut();
  $('export').showModal();
  measure();
}
const outArgs = () => ({ summary: out.summary, list: out.list, memos: out.memos, drives: out.drives.length === out.all ? [] : out.drives });
async function measure() {
  const o = out, n = o.ask = (o.ask || 0) + 1;
  o.sizes = {};
  if (!o.drives.length) return drawOut();
  try {
    const v = await api('export', { ...outArgs(), summary: true, list: true });
    if (out === o && o.ask === n) { o.sizes = v; drawOut(); }
  } catch (e) { drawOut(esc(e)); }
}
function drawOut(text) {
  const o = out, about = k => o.sizes[k] ? L(', 약 ', ', about ') + size(o.sizes[k]) : '', had = document.activeElement?.dataset?.box;
  const box = (k, on, label) => `<button class="ck" role="checkbox" data-box="${esc(k)}" aria-checked="${on}" aria-label="${esc(label)}">${svg('M3.500 8.500l3 3 6-7')}</button>`;
  const kind = (k, t, e, d) => `<div class="op">${box(k, o[k], t)}<b>${t}</b><em>${e}${about(k)}</em><small>${d}</small></div>`;
  const list = S.drives.filter(d => d.scans[0]), n = o.drives.length;
  $('export').innerHTML = `<h4>${L('내보내기', 'Export')}${CLOSE}</h4>${kind('summary', L('AI에게 줄 요약', 'Summary for AI'), '.md', L('드라이브별 용량과 모델, 주요 폴더 구조, 큰 파일, 중복, 한 곳에만 있는 용량을 글과 표로 정리해요.', 'Text and tables covering each drive’s capacity and model, main folders, large files, duplicates and files in one place.'))}${kind('list', L('전체 파일 목록', 'Full file list'), '.csv', L('파일 하나가 한 줄이에요. 엑셀이나 Numbers에서 열고, 자세한 분석에 써요.', 'One row per file. Open it in Excel or Numbers for detailed analysis.'))}
    <div class="ln"><span>${L('드라이브', 'Drives')}</span><button class="btn" data-more aria-expanded="${o.open}">${n === o.all ? L(`모든 드라이브 ${n}개`, `All ${n} drives`) : L(`${o.all}개 중 ${n}개`, `${n} of ${o.all}`)}${svg(ICON.down)}</button></div>${o.open ? `<div class="ds">${list.map(d => `<label>${box('d:' + d.uuid, o.drives.includes(d.uuid), d.name)}<span>${esc(d.name)}</span></label>`).join('')}</div>` : ''}
    <div class="ln"><span>${L('메모와 태그 포함', 'Include notes and tags')}</span>${box('memos', o.memos, L('메모와 태그 포함', 'Include notes and tags'))}</div>
    <p class="tip">${L('이 맥에만 저장하고 어디에도 보내지 않아요. 파일 이름과 폴더 이름이 그대로 들어 있으니 AI에 올리기 전에 확인해 주세요.', 'Saved only on this Mac and sent nowhere. It contains your real file and folder names, so check it before uploading to an AI.')}</p><p class="bad" role="alert">${text || ''}</p>
    <div class="bt"><button class="btn" data-no>${L('취소', 'Cancel')}</button><button class="btn go" data-ok ${n && (o.summary || o.list) ? '' : 'disabled'}>${L('저장할 곳 고르기', 'Choose where to save')}</button></div>`;
  if (had) [...$('export').querySelectorAll('[data-box]')].find(b => b.dataset.box === had)?.focus({ focusVisible: false });
}
$('export').onclick = async e => {
  const b = e.target.closest('button'), o = out;
  if (!b || e.target.closest('label') && !e.target.closest('.ck')) return;
  const k = b.dataset.box;
  if (k) {
    if (k.startsWith('d:')) { const u = k.slice(2); o.drives = o.drives.includes(u) ? o.drives.filter(x => x !== u) : [...o.drives, u]; } else o[k] = !o[k];
    b.focus({ focusVisible: false });
    drawOut();
    if (k !== 'summary' && k !== 'list') measure();
  } else if ('more' in b.dataset) { o.open = !o.open; drawOut(); }
  else if ('no' in b.dataset) $('export').close();
  else if ('ok' in b.dataset) {
    b.disabled = true;
    try {
      const dir = T ? await T.core.invoke('pick_folder') : prompt(L('저장할 폴더', 'Folder to save in'));
      if (!dir) return drawOut();
      await api('export', { ...outArgs(), dir, show: true });
      $('export').close();
    } catch (x) { drawOut(esc(x)); }
  }
};

// ── 설정 ──
const TABS = [['look', L('화면', 'Display'), 'eye', '#3b82f6'], ['rec', L('기록', 'Scans'), 'rec', '#e8673f'], ['keys', L('단축키', 'Shortcuts'), 'keys', '#8b5cf6'], ['info', L('정보', 'About'), 'info', '#8e8e93']];
const KEYS = [[L('찾기', 'Find'), '⌘F'], [L('칸, 목록, 미리보기로 보기', 'View as columns, list, grid'), '⌘1  ⌘2  ⌘3'], [L('뒤로, 앞으로', 'Back, forward'), '⌘[  ⌘]'], [L('위 폴더로', 'Enclosing folder'), '⌘↑'], [L('고른 폴더 열기', 'Open selected folder'), 'Enter'], [L('내보내기', 'Export'), '⌘E'], [L('설정', 'Settings'), '⌘,'], [L('찾기나 창 닫기', 'Close search or window'), 'Esc']];
const STORE = 'https://github.com/gotgam100/DropKick'; // 앱에서는 menu.rs의 more_apps가 연다.
let prefs = null; // {tab, store, version, bad, news} news는 새 버전을 확인한 결과
async function openPrefs(tab) {
  if ($('prefs').open) { if (tab) { prefs.tab = tab; drawPrefs(); } return; }
  prefs = { tab: tab || 'look', store: null, version: '', bad: '' };
  const p = prefs;
  drawPrefs();
  $('prefs').showModal();
  try {
    p.store = await api('storage');
    if (T) p.version = await T.app.getVersion();
  } catch (e) { p.bad = String(e); }
  if (prefs === p) drawPrefs();
}
/** 밝기는 글자 대신 그림 세 개로 고른다. */
const themes = () => {
  const a = [['', L('맥 설정 따르기', 'Match system')], ['light', L('밝게', 'Light')], ['dark', L('어둡게', 'Dark')]], now = localStorage.theme || '';
  return `<div class="th" role="radiogroup" aria-label="${L('화면 밝기', 'Appearance')}"><i style="transform:translateX(${a.findIndex(x => x[0] === now) * 28}px)"></i>${a.map(([k, n]) => `<button role="radio" data-p="theme:${k}" aria-checked="${k === now}" aria-label="${n}" title="${n}"><span class="t${k || 'auto'}"></span></button>`).join('')}</div>`;
};
function drawPrefs() {
  const p = prefs, box = $('prefs'), had = document.activeElement?.dataset?.p, top = box.querySelector('.pb')?.scrollTop, same = box.tab === p.tab;
  const line = (name, sub, right) => `<div class="pr"><div><b>${name}</b>${sub ? `<small>${sub}</small>` : ''}</div>${right}</div>`;
  const pickOne = (key, now, a) => `<div class="seg" role="group">${a.map(([k, n]) => `<button data-p="${key}:${k}" class="${k === now ? 'on' : ''}" aria-pressed="${k === now}">${n}</button>`).join('')}</div>`;
  const body = {
    look: () => `<h5>${L('모양', 'Look')}</h5><div class="card">${line('언어 / Language', '', pickOne('lang', LANG, [['ko', '한국어'], ['en', 'English']]))}${line(L('화면 밝기', 'Appearance'), '', themes())}</div>
      <h5>${L('시작', 'Startup')}</h5><div class="card">${line(L('앱을 켰을 때', 'When the app opens'), '', pickOne('start', localStorage.start || '', [['', L('마지막에 보던 곳', 'Last viewed')], ['all', L('모든 드라이브', 'All drives')]]))}</div>
      <h5>${L('되돌리기', 'Reset')}</h5><div class="card">${line(L('화면 설정을 처음으로', 'Reset display settings'), L('보기 방식, 정렬, 칸 너비를 처음 상태로 되돌려요. 기록과 메모와 태그는 그대로예요.', 'Resets view, sorting and column widths. Scans, notes and tags are kept.'), `<button class="btn" data-p="reset">${L('되돌리기', 'Reset')}</button>`)}</div>`,
    rec: () => {
      const s = p.store, list = [...S.drives].filter(d => d.scans[0]).sort((a, b) => order(a.name, b.name));
      return `<h5>${L('문서 미리보기', 'Document previews')}</h5><div class="card">${list.map(d => line(esc(d.name), '', `<button class="sw" role="switch" data-p="docs:${esc(d.uuid)}" aria-checked="${!d.docsOff}" aria-label="${esc(d.name)} ${L('문서 미리보기', 'document previews')}"></button>`)).join('') || line(L('기록한 외장하드가 없어요', 'No scanned drives'), '', '')}</div>
      <h5>${L('이 맥에 담아 둔 것', 'Saved on this Mac')}</h5><div class="card">${line(L('파일 목록', 'File lists'), '', `<em>${s ? size(s.list) : ''}</em>`)}${line(L('미리보기와 해시', 'Previews and hashes'), '', `<em>${s ? size(s.previews) : ''}</em>`)}${line(L('메모, 태그, 대표 이미지', 'Notes, tags, drive pictures'), '', `<em>${s ? size(s.user) : ''}</em>`)}${line(L('저장 위치', 'Location'), s ? esc(s.dir) : '', `<button class="btn" data-p="folder">${L('Finder에서 보기', 'Show in Finder')}</button>`)}</div>`;
    },
    keys: () => `<div class="card">${KEYS.map(([n, k]) => line(n, '', k.split('  ').map(x => `<kbd>${x}</kbd>`).join(''))).join('')}</div>`,
    info: () => `<div class="ab"><img src="icon.png" alt=""><b>CaptureDrive</b><span>${p.version ? L('버전 ', 'Version ') + esc(p.version) : ''}</span><button class="btn" data-p="check" ${p.news === 0 ? 'disabled' : ''}>${p.news === 0 ? L('확인하는 중', 'Checking') : L('업데이트 확인', 'Check for updates')}</button><small role="status">${esc(p.news || '')}</small><button class="link" data-p="apps">${L('개발자의 다른 앱', 'More apps by the developer')}</button></div><div class="card">${line(L('새 버전 자동 확인', 'Check for updates automatically'), L('앱을 켤 때 깃허브에 새 버전이 있는지 확인해요.', 'Looks for a new version on GitHub when the app opens.'), `<button class="sw" role="switch" data-p="auto" aria-checked="${!localStorage.noUpdate}" aria-label="${L('새 버전 자동 확인', 'Check for updates automatically')}"></button>`)}${line(L('외장하드', 'Your drives'), L('읽기만 하고 아무것도 쓰지 않아요.', 'Only read, never written to.'), '')}${line(L('기록', 'Your scans'), L('이 맥에만 저장하고 어디에도 보내지 않아요.', 'Saved only on this Mac and sent nowhere.'), '')}</div>`,
  }[p.tab]();
  box.innerHTML = `<nav class="pn"><h4>${L('설정', 'Settings')}</h4>${TABS.map(([k, n, i, c]) => `<button data-p="tab:${k}" class="${k === p.tab ? 'on' : ''}" aria-current="${k === p.tab}"><i class="pi" style="background:${c}">${svg(ICON[i])}</i>${n}</button>`).join('')}</nav><div class="pm"><h4>${TABS.find(t => t[0] === p.tab)[1]}${CLOSE}</h4><div class="pb">${body}<p class="bad" role="alert">${esc(p.bad)}</p></div></div>`;
  box.tab = p.tab;
  if (same && top) box.querySelector('.pb').scrollTop = top;
  if (had) [...box.querySelectorAll('[data-p]')].find(b => b.dataset.p === had)?.focus({ focusVisible: false });
}
$('prefs').onclick = async e => {
  if (e.target === $('prefs')) return $('prefs').close(); // 창 바깥을 누름
  const b = e.target.closest('button'), p = prefs;
  if (!b) return;
  if ('no' in b.dataset) return $('prefs').close();
  const [key, ...rest] = b.dataset.p.split(':'), v = rest.join(':');
  b.focus({ focusVisible: false });
  p.bad = '';
  try {
    if (key === 'tab') p.tab = v;
    if (key === 'theme') { if (v) localStorage.theme = v; else localStorage.removeItem('theme'); theme(v); }
    if (key === 'lang') {
      if (v === LANG) return;
      await flush();
      localStorage.lang = v;
      sessionStorage.prefs = 'look';
      return location.reload();
    }
    if (key === 'auto') { if (localStorage.noUpdate) localStorage.removeItem('noUpdate'); else localStorage.noUpdate = '1'; }
    if (key === 'check') return checkUpdate();
    if (key === 'apps') T ? await T.core.invoke('more_apps') : window.open(STORE);
    if (key === 'start') localStorage.start = v;
    if (key === 'folder') await api('openStorage');
    if (key === 'reset') {
      if (!await ask(L('화면 설정을 처음으로 되돌릴까요?', 'Reset display settings?'), L('보기 방식, 정렬, 칸 너비, 화면 밝기가 처음 상태로 돌아가요. 기록과 메모와 태그는 그대로예요.', 'View, sorting, column widths and appearance go back to defaults. Scans, notes and tags are kept.'), L('되돌리기', 'Reset'))) return;
      await flush();
      const off = localStorage.noUpdate;
      localStorage.clear();
      localStorage.lang = LANG;
      if (off) localStorage.noUpdate = off;
      return location.reload();
    }
    if (key === 'docs') {
      const d = S.drives.find(x => x.uuid === v), off = !d.docsOff;
      if (off && !await ask(L(`${d.name}의 문서 미리보기를 끌까요?`, `Turn off document previews for ${d.name}?`), L('담아 둔 문서 미리보기를 지우고, 앞으로도 담지 않아요. 파일 목록은 그대로예요.', 'Saved document previews are deleted and no new ones are saved. The file list is kept.'), L('끄기', 'Turn off'))) return;
      await api('docs', { uuid: v, off });
      kids.clear();
      if (sel && !sel.drv && scanOf(sel.scan)[0]?.uuid === v && sel.kind === 3) sel.pv = false;
      S = await api('state');
      p.store = await api('storage');
      await draw();
      if (sel) drawPane(true);
    }
  } catch (x) { p.bad = String(x); }
  if (prefs === p) drawPrefs();
};
$('prefs').onclose = () => { prefs = null; $('prefs').innerHTML = ''; };

// ── 업데이트 ──
let fresh = null; // {version, current, notes, got, bad} got은 받은 정도(0~100, 모르면 -1), 받기 전에는 null
/** quiet는 앱을 켰을 때다. 새 버전이 있을 때만 알리고, 글을 쓰거나 다른 창을 보는 중이면 기다린다. */
async function checkUpdate(quiet) {
  if (!T || fresh) return;
  const p = prefs;
  if (p) { p.news = 0; drawPrefs(); }
  try {
    const v = await T.core.invoke('check_update');
    if (p) p.news = v ? '' : L('최신 버전을 쓰고 있어요.', 'You have the latest version.');
    if (v) offer(v, quiet);
  } catch (e) { if (p) p.news = String(e); }
  if (p && prefs === p) drawPrefs();
}
function offer(v, quiet) {
  if (quiet && (document.querySelector('dialog[open]') || !$('menu').hidden || document.activeElement?.matches('input,textarea'))) return setTimeout(offer, 5000, v, quiet);
  if (fresh) return;
  fresh = { ...v, got: null, bad: '' };
  drawUpdate();
  $('update').showModal();
}
/** 배포할 때 쓴 글(release-notes/)에서 지금 말의 제목과 항목을 뽑는다. */
function news(text) {
  const [ko, en] = (text || '').split(/^## English\s*$/m), lines = (EN && en || ko).split('\n').map(x => x.trim()).filter(Boolean);
  return { title: lines.find(x => !x.startsWith('- '))?.replace(/^CaptureDrive [\d.]+\s*—\s*/, '') || '', items: lines.filter(x => x.startsWith('- ')).map(x => x.slice(2)) };
}
function drawUpdate() {
  const f = fresh, n = news(f.notes), busy = S.job.running;
  put($('update'), `<h4>${L('CaptureDrive 업데이트', 'CaptureDrive Update')}</h4><div class="nv"><span>${L('새 버전이 나왔어요.', 'A new version is available.')} <b>${esc(f.version)}</b></span><em>${L('지금', 'Current')} ${esc(f.current)}</em></div>`
    + (n.title || n.items.length ? `<div class="card nw">${n.title ? `<b>${esc(n.title)}</b>` : ''}${n.items.length ? `<ul>${n.items.map(x => `<li>${esc(x)}</li>`).join('')}</ul>` : ''}</div>` : '')
    + (f.got == null ? `<small role="status">${f.bad ? esc(f.bad) : busy ? L('기록하는 중이에요. 기록이 끝나면 설치할 수 있어요.', 'A scan is running. You can install when it finishes.') : L('설치하면 앱이 다시 켜져요. 기록과 메모와 태그는 그대로예요.', 'The app restarts after installing. Scans, notes and tags are kept.')}</small><div class="bt"><button class="btn" data-no>${L('나중에', 'Later')}</button><button class="btn go" data-ok ${busy ? 'disabled' : ''}>${L('지금 설치', 'Install now')}</button></div>`
      : `<div class="sb"><i style="width:${Math.max(0, f.got)}%"></i></div><small role="status">${f.got === 100 ? L('설치하고 다시 켜는 중', 'Installing and restarting') : L('받는 중', 'Downloading') + (f.got >= 0 ? ` ${f.got}%` : '')}</small>`));
}
$('update').onclick = async e => {
  const b = e.target.closest('button'), f = fresh;
  if (!b) return;
  if ('no' in b.dataset) return $('update').close();
  f.got = -1;
  f.bad = '';
  drawUpdate();
  try { await flush(); await T.core.invoke('install_update'); } catch (x) { f.got = null; f.bad = String(x); drawUpdate(); }
};
$('update').oncancel = e => { if (fresh.got != null) e.preventDefault(); }; // 받는 중에는 Esc로 닫지 않는다.
$('update').onclose = () => { fresh = null; };
T?.event.listen('update', e => { if (fresh?.got != null) { fresh.got = e.payload; drawUpdate(); } });

// ── 맥 메뉴바 ──
let menuNow = '';
/** 지금 쓸 수 없는 메뉴를 흐리게 한다. */
function menuState() {
  if (!T) return;
  const v = !!find || !!at.scan, on = { cols: v, list: v, grid: v, back: !!back.length, fwd: !!fwd.length, recall: S.drives.some(d => d.connected), out: S.drives.some(d => d.scans[0]) }, k = JSON.stringify(on);
  if (k === menuNow) return;
  menuNow = k;
  T.core.invoke('menu_state', { on }).catch(fail);
}
function fromMenu(id) {
  if (id === 'settings' || id === 'about') { if (!document.querySelector('dialog[open]:not(#prefs)')) openPrefs(id === 'about' ? 'info' : ''); return; }
  if (id === 'check') { if (!document.querySelector('dialog[open]:not(#prefs)')) { openPrefs('info'); checkUpdate(); } return; }
  if (document.querySelector('dialog[open]')) return;
  $('menu').hidden = true;
  if (id === 'find') unfold();
  else if (id === 'recall') recordAll();
  else if (id === 'all') openPage('all');
  else if (id === 'back') travel(back, fwd);
  else if (id === 'fwd') travel(fwd, back);
  else if (['cols', 'list', 'grid'].includes(id)) { if (at.scan || find) setView(id); }
  else tool(id);
}
T?.event.listen('menu', e => fromMenu(e.payload));

// ── 메뉴와 확인 창 ──
document.addEventListener('contextmenu', e => {
  const tag = e.target.closest('[data-tagpage]'), spot = { left: e.clientX, bottom: e.clientY - 6 };
  if (tag) { e.preventDefault(); return tagEdit(tag.dataset.tagpage, tag, spot); }
  const depth = cols.findIndex(c => c.rows.box.contains(e.target)), list = depth >= 0 ? cols[depth].rows : rows?.box.contains(e.target) ? rows : null, x = list && pick(list, e);
  if (x) {
    e.preventDefault();
    if (x.drv || x.places) return;
    if (!isSel(x)) choose(x, depth >= 0 ? depth : undefined);
    return tagMenu(x, e.target, spot);
  }
  const sub = e.target.closest('#menu [data-scan]');
  if (sub) {
    e.preventDefault();
    return submenu(`<button role="menuitem" data-delscan="${esc(sub.dataset.scan)}">${L('이 기록 지우기', 'Delete this scan')}</button>`, spot);
  }
  const rc = e.target.closest('.rc[data-open]');
  if (rc) {
    e.preventDefault();
    return menu(rc, `<button role="menuitem" data-delscan="${esc(rc.dataset.open)}">${L('이 기록 지우기', 'Delete this scan')}</button>`, spot);
  }
  const c = e.target.closest('[data-card],.it'), id = c && (c.dataset.card || c.querySelector('[data-drive]').dataset.drive), d = S.drives.find(x => x.uuid === id);
  if (!d) return;
  e.preventDefault();
  const busy = S.job.running && S.job.uuid === id, wait = queued(id) > 0, ej = ejecting.has(id);
  const why = busy ? L('기록 중', 'Scanning') : wait ? L('대기 중', 'Queued') : ej ? L('추출 중', 'Ejecting') : '';
  const finderBtn = d.connected ? `<button role="menuitem" data-finder="${esc(id)}">${L('Finder에서 보기', 'Show in Finder')}</button><hr>` : '';
  const ejBtn = d.connected ? `<hr><button role="menuitem" data-eject="${esc(id)}" ${why ? 'disabled' : ''}>${svg(ICON.eject, 'mi')}<span>${L('추출', 'Eject')}</span>${why ? `<em>${why}</em>` : ''}</button>` : '';
  menu(c.querySelector('[data-drive]'), `${finderBtn}<button role="menuitem" data-cover="${esc(id)}">${L('대표 이미지 바꾸기', 'Change picture')}</button>${d.scans[0] ? `<button role="menuitem" data-note="${esc(id)}">${L('메모 쓰기', 'Write a note')}</button>` : ''}${ejBtn}`, spot);
});
function ask(title, text, yes) {
  const d = $('ask');
  d.querySelector('p').textContent = title;
  d.querySelector('small').textContent = text;
  d.querySelector('.danger').textContent = yes;
  d.returnValue = '';
  d.showModal();
  return new Promise(ok => { d.onclose = () => ok(d.returnValue === 'y'); });
}
let from = null; // 메뉴를 연 단추
function menu(button, html, point) {
  $('submenu').hidden = true;
  const m = $('menu'), r = point || button.getBoundingClientRect();
  if (!m.hidden && !point) return m.hidden = true;
  from = button;
  m.innerHTML = html;
  m.hidden = false;
  m.style.top = Math.min(r.bottom + 6, innerHeight - m.offsetHeight - 8) + 'px';
  m.style.left = Math.min(r.left, innerWidth - m.offsetWidth - 8) + 'px';
  (m.querySelector('input') || m.querySelector('button')).focus();
}
function submenu(html, point) {
  const m = $('submenu');
  m.innerHTML = html;
  m.hidden = false;
  m.style.top = Math.min(point.bottom + 6, innerHeight - m.offsetHeight - 8) + 'px';
  m.style.left = Math.min(point.left, innerWidth - m.offsetWidth - 8) + 'px';
  m.querySelector('button')?.focus();
}
$('body').addEventListener('click', e => {
  if (e.target.id !== 'order') return;
  e.stopPropagation();
  menu(e.target, orders(cards, 'cards'));
});
$('listed').onclick = e => { e.stopPropagation(); menu($('listed'), orders(listed, 'listed')); };
$('date').onclick = e => {
  e.stopPropagation();
  const d = drive();
  menu($('date'), d.scans.map(s => `<button role="menuitem" class="${s.id === at.scan ? 'on' : ''}" data-scan="${s.id}">${day(s.at)} ${clock(s.at)}</button>`).join('')
    + `<hr><button role="menuitem" data-m="del">${L('이 기록 지우기', 'Delete this scan')}</button>`);
};
$('menu').onclick = async e => {
  const b = e.target.closest('button'), d = drive();
  if (!b) return;
  try {
    if (b.dataset.min) { big = { ...big, min: +b.dataset.min }; localStorage.bigMin = big.min; sel = null; draw().catch(fail); }
    if ('from' in b.dataset) { big = { ...big, uuid: b.dataset.from }; sel = null; draw().catch(fail); }
    if (b.dataset.cover) editCover(S.drives.find(x => x.uuid === b.dataset.cover));
    if (b.dataset.finder) await api('openDrive', { uuid: b.dataset.finder });
    if (b.dataset.eject) return ejectDrive(b.dataset.eject);
    if (b.dataset.pair) { setPair(b.dataset.pair[0], +b.dataset.pair.slice(1)); sel = null; draw().catch(fail); }
    if (b.dataset.note) { open(S.drives.find(x => x.uuid === b.dataset.note)); pane.querySelector('textarea')?.focus(); setTimeout(() => pane.querySelector('textarea')?.focus(), 150); }
    if (b.dataset.listed) { listed = CARDS.find(c => c[0] === b.dataset.listed); localStorage.listed = listed[0]; head(); }
    if (b.dataset.cards) { cards = CARDS.find(c => c[0] === b.dataset.cards); localStorage.cards = cards[0]; draw(); }
    if (b.dataset.scan) { remember(); await jump(+b.dataset.scan); }
    if (b.dataset.m === 'del') await deleteScan(at.scan);
    if (b.dataset.delscan) await deleteScan(+b.dataset.delscan);
  } catch (x) { fail(x); }
};
$('submenu').onclick = async e => {
  e.stopPropagation();
  const b = e.target.closest('button');
  $('submenu').hidden = true;
  if (!b?.dataset.delscan) return;
  try {
    if (await deleteScan(+b.dataset.delscan)) $('menu').hidden = true;
  } catch (x) { fail(x); }
};
async function deleteScan(scanId) {
  const [d, s] = scanOf(scanId);
  if (!d || !s) return false;
  if (!await ask(L(`${d.name}의 ${day(s.at)} ${clock(s.at)}\n기록을 지울까요?`, `Delete the ${day(s.at)} ${clock(s.at)}\nscan of ${d.name}?`), L('이 맥에 담아 둔 목록과 미리보기만 지워요. 외장하드의 파일과 메모는 그대로예요. 지운 기록은 되돌릴 수 없어요.', 'Only the list and previews saved on this Mac are deleted. Files on the drive and your notes are kept. This can’t be undone.'), L('지우기', 'Delete'))) return false;
  await api('delete', { scan: s.id });
  kids.clear();
  contents.clear();
  back.length = fwd.length = 0;
  S = await api('state');
  if (at.scan === s.id) {
    uuid = null;
    const next = S.drives.find(x => x.uuid === d.uuid) || S.drives[0];
    if (next) open(next); else { at = { scan: null, path: [] }; sel = null; draw(); }
  } else {
    await draw();
    drawPane(true);
  }
  return true;
}
document.addEventListener('click', () => { $('menu').hidden = true; $('submenu').hidden = true; });

const ejecting = new Set();
async function ejectDrive(id) {
  if (ejecting.has(id)) return;
  const d = S.drives.find(x => x.uuid === id);
  if (!d || !d.connected || (S.job.running && S.job.uuid === id) || queued(id)) return;
  ejecting.add(id);
  say(L(`${d.name}을(를) 추출하는 중이에요…`, `Ejecting ${d.name}…`));
  try {
    await api('eject', { uuid: id });
    S = await api('state');
    draw();
    say(L(`${d.name}을(를) 안전하게 추출했어요. 이제 케이블을 뽑아도 돼요.`, `Safely ejected ${d.name}. You can unplug the cable now.`), 'ok');
  } catch (x) {
    fail(x);
  } finally {
    ejecting.delete(id);
  }
}

// ── 누르기와 키보드 ──
async function record(id) {
  say('');
  try { await api('scan', { uuid: id }); } catch (e) { return fail(e); }
  const d = S.drives.find(x => x.uuid === id);
  // 차례를 기다리게 할 때는 보던 화면을 그대로 둔다.
  if (d && !S.job.running && (uuid !== id || find)) open(d);
  poll();
}
/** 연결된 외장하드를 이름순으로 하나씩 기록한다. */
async function recordAll() {
  say('');
  try { for (const d of S.drives.filter(x => x.connected).sort((a, b) => order(a.name, b.name))) if (!(S.job.running && S.job.uuid === d.uuid)) await api('scan', { uuid: d.uuid }); } catch (e) { fail(e); }
  poll();
}
document.addEventListener('click', e => {
  const b = e.target.closest('button');
  if (!b) return;
  const { rec, drive: d, act, up, v, open: scan, tool: t } = b.dataset;
  if (t) return tool(t);
  if (b.dataset.tagpage) return openPage('tag', b.dataset.tagpage);
  if (b.dataset.unq) return api('unqueue', { uuid: b.dataset.unq }).then(poll, fail);
  if (act === 'recall') return recordAll();
  if (act === 'prefs') return openPrefs();
  if (rec) record(rec);
  else if (d) open(S.drives.find(x => x.uuid === d));
  else if (up) { remember(); at = { scan: at.scan, path: at.path.slice(0, +up) }; sel = null; draw().catch(fail); }
  else if (v) setView(v);
  else if (scan && sel?.drv) { open(scanOf(+scan)[0], +scan); }
  else if (scan) { if (+scan !== at.scan) { remember(); jump(+scan).catch(fail); } }
  else if (PAGES.some(p => p[0] === act)) openPage(act);
  else if (act === 'cover') editCover(sel ? scanOf(sel.scan)[0] : drive());
  else if (act === 'stop') api('stop', { uuid: S.job.uuid }).catch(fail);
  else if (act === 'capture') { say(''); api('capture', { uuid }).then(poll, fail); }
  else if (act === 'reveal') sel?.pair ? revealTwo(sel) : reveal();
  else if (act === 'go') page === 'two' && !find ? go(sel) : openTwo(sel);
});
async function setView(v) {
  if (find) {
    const x = sel?.drv ? null : sel;
    if (v === 'cols' && find.view !== 'cols' && x) {
      const f = find, path = await api('path', { scan: x.scan, node: x.parent });
      if (f !== find) return;
      f.at = { scan: x.scan, path: x.kind ? path : [...path, { id: x.id, name: x.name }] };
    }
    find.view = localStorage.findView = v;
    if (v !== 'cols') sel = x && find.items.find(isSel) || null;
    await draw().catch(fail);
    return center();
  }
  // 칸 보기에서는 고른 폴더가 열려 있고, 다른 보기에서는 고른 폴더가 닫혀 있다.
  if (view === 'cols' && sel && !sel.kind) at = { scan: at.scan, path: at.path.slice(0, -1) };
  else if (v === 'cols' && sel && !sel.kind) at = { scan: at.scan, path: [...at.path, { id: sel.id, name: sel.name }] };
  view = localStorage.view = v;
  await draw().catch(fail);
  center();
}
$('back').onclick = () => travel(back, fwd);
$('fwd').onclick = () => travel(fwd, back);
function move(dx, dy) {
  if (mode() === 'cols') {
    const path = route();
    let depth = sel && !sel.kind ? path.length - 1 : path.length;
    if (!sel) depth = 0;
    if (dx < 0) { if (!depth) return; depth--; const id = path[depth].id; return choose(cols[depth].rows.items.find(x => x.id === id), depth); }
    if (dx > 0) { if (!sel || sel.kind) return; const r = cols[depth + 1]?.rows; return r?.items.length && (choose(r.items[0], depth + 1), r.show(0)); }
    const r = cols[depth].rows, i = sel ? r.items.findIndex(x => x.id === sel.id) : -1, n = Math.max(0, Math.min(r.items.length - 1, i + dy));
    if (r.items[n] && n !== i) { choose(r.items[n], depth); r.show(n); }
    return;
  }
  if (!rows?.items.length) return;
  if (dx && mode() === 'list') return;
  const i = sel ? rows.items.findIndex(isSel) : -1;
  const n = i < 0 ? 0 : i + dx + dy * rows.n;
  if (n >= 0 && n < rows.items.length) { choose(rows.items[n]); rows.show(n); }
}
document.addEventListener('keydown', e => {
  const cmd = e.metaKey || e.ctrlKey, box = e.target.matches('input,textarea');
  if (document.querySelector('dialog[open]')) return;
  if (!$('submenu').hidden) {
    if (e.key === 'Escape') $('submenu').hidden = true;
    return;
  }
  if (!$('menu').hidden) {
    const b = [...$('menu').querySelectorAll('button')], i = b.indexOf(document.activeElement);
    if (e.key === 'Escape') { $('menu').hidden = true; from.isConnected && from.focus(); }
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); b[(i + (e.key === 'ArrowDown' ? 1 : -1) + b.length) % b.length].focus(); }
    return;
  }
  // 앱에서는 아래 단축키를 맥 메뉴바가 맡는다. 여기에서도 받으면 두 번 움직인다.
  if (T && cmd && 'f123[]e,'.includes(e.key)) return;
  if (cmd && e.key === ',') { e.preventDefault(); return openPrefs(); }
  if (cmd && e.key === 'f') { e.preventDefault(); unfold(); return; }
  if (cmd && '123'.includes(e.key)) { e.preventDefault(); if (at.scan || find) setView(['cols', 'list', 'grid'][e.key - 1]); return; }
  if (cmd && e.key === '[') { e.preventDefault(); return travel(back, fwd); }
  if (cmd && e.key === ']') { e.preventDefault(); return travel(fwd, back); }
  if (e.isComposing) return;
  if (e.key === 'Escape') { if (e.target.matches('textarea')) return e.target.blur(); $('q').blur(); if (find || $('q').value) { closeFind(); draw().catch(fail); } return fold(); }
  if (e.target.id === 'q' && e.key === 'ArrowDown') { e.preventDefault(); $('q').blur(); return move(0, 1); }
  if (box || !at.scan && !find && !page) return;
  const d = { ArrowUp: [0, -1], ArrowDown: [0, 1], ArrowLeft: [-1, 0], ArrowRight: [1, 0] }[e.key];
  if (cmd && e.key === 'ArrowUp' && !find && at.path.length) {
    e.preventDefault();
    remember();
    at = { scan: at.scan, path: at.path.slice(0, -1) };
    sel = null;
    return draw().catch(fail);
  }
  if (d && !cmd) { e.preventDefault(); move(...d); }
  if ((e.key === 'Enter' || cmd && e.key === 'ArrowDown') && sel && e.target.tagName !== 'BUTTON') { e.preventDefault(); if (sel.drv) return; if (page === 'two' && !find) { if (!sel.kind) twoTo(side, [...duo[side].path, { id: sel.id, name: sel.name }]); } else if (find || page) openTwo(sel); else if (!sel.kind && view !== 'cols') enter(sel); }
});

// ── 연결과 기록 상태 확인 ──
let timer = 0, polling = false, tick = 0, started = false;
async function poll() {
  clearTimeout(timer);
  if (polling) { timer = setTimeout(poll, 200); return; }
  polling = true;
  try {
    const old = S, was = drive();
    S = await api('state');
    const now = drive(), j = S.job;
    if (j.fails > (old.job.fails ?? j.fails)) say(j.error);
    if (fresh) drawUpdate();
    if (uuid && !now) { uuid = null; at = { scan: null, path: [] }; sel = null; draw().catch(fail); }
    else if (!uuid && !page && !find && started && S.drives.length) open(S.drives.find(d => d.connected) || S.drives[0]);
    // 새 목록이 끝나면, 가장 최근 기록을 보고 있었을 때만 새 기록으로 넘어간다.
    else if (now && now.scans[0] && now.scans[0].id !== was?.scans[0]?.id && at.scan === (was?.scans[0]?.id ?? null)) await jump(now.scans[0].id);
    else if (was && now && was.connected !== now.connected) { head(); if (!at.scan) draw(); if (document.activeElement?.tagName !== 'TEXTAREA') drawPane(true); }
    else if (JSON.stringify(old) !== JSON.stringify(S)) { head(); if (!at.scan && !find) draw(); else if (!sel && !find) drawPane(true); }
    if (old.job.running && (!j.running || old.job.uuid !== j.uuid) && sel && !sel.drv && document.activeElement?.tagName !== 'TEXTAREA') drawPane(true);
    // 미리보기를 담는 동안과 다 담은 직후에, 보던 폴더에 새로 생긴 그림을 보여 준다.
    const shots = old.job.running && old.job.phase === 'preview', ended = shots && !(j.running && j.phase === 'preview' && j.uuid === old.job.uuid);
    if (ended || j.running && j.phase === 'preview' && ++tick % 4 === 0) {
      const scan = S.drives.find(d => d.uuid === (ended ? old.job : j).uuid)?.scans[0]?.id, k = scan + '/' + here();
      for (const x of [...kids.keys()]) if (x.startsWith(scan + '/') && !(at.scan === scan && x === k)) kids.delete(x);
      if (at.scan === scan && kids.has(k)) {
        const fresh = new Map((await api('children', { scan, parent: here() })).map(x => [x.id, x.pv]));
        kids.get(k)?.forEach(y => { y.pv = fresh.get(y.id) ?? y.pv; });
        repaint();
      }
    }
  } catch (e) { fail(e); }
  polling = false;
  timer = setTimeout(poll, S.job.running ? 500 : 2000);
}
/** 바꾼 것을 다음 확인까지 기다리지 않고 바로 보여 준다. */
async function refresh() {
  S = await api('state');
  head();
  if (page === 'all' && !find) drawAll(); else if (shape !== 'empty') drawPane(true);
}
window.addEventListener('beforeunload', flush);

// index.html에는 글자를 두지 않고 여기에서 채운다.
for (const [q, k, v] of [['#drv', '', L('드라이브', 'Drives')], ['#listed', 'title', L('드라이브 순서 바꾸기', 'Sort drives')], ['#drives', 'aria-label', L('드라이브', 'Drives')], ['#tags', 'aria-label', L('태그', 'Tags')],
  ['#back', 'aria-label', L('뒤로', 'Back')], ['#fwd', 'aria-label', L('앞으로', 'Forward')], ['#views', 'aria-label', L('보기 방식', 'View')], ['#tools', 'aria-label', L('도구', 'Tools')],
  ['#finder', 'title', L('찾기 (⌘F)', 'Find (⌘F)')], ['#finder', 'aria-label', L('찾기', 'Find')], ['#q', 'placeholder', L('모든 드라이브에서 찾기', 'Search all drives')], ['#q', 'aria-label', L('모든 드라이브에서 찾기', 'Search all drives')],
  ['#msg .link', '', L('닫기', 'Close')], ['#ask .btn', '', L('취소', 'Cancel')], ['#pick', 'aria-label', L('대표 이미지', 'Drive picture')], ['#prefs', 'aria-label', L('설정', 'Settings')], ['#export', 'aria-label', L('내보내기', 'Export')], ['#update', 'aria-label', L('업데이트', 'Update')]]) {
  const e = document.querySelector(q);
  if (k) e.setAttribute(k, v); else e.textContent = v;
}
// 메뉴바와 안내 문구, 내보내는 문서도 같은 말로 맞춘다.
(T ? T.core.invoke('set_lang', { en: EN }) : api('lang', { en: EN })).catch(fail);
$('back').innerHTML = svg(ICON.back);
$('fwd').innerHTML = svg(ICON.fwd);
$('tools').innerHTML = TOOLS.map(([k, n]) => `<button data-tool="${k}" title="${n}" aria-label="${n}">${svg(ICON[k])}</button>`).join('');
$('finder').innerHTML = svg(ICON.find);
$('gear').firstChild.innerHTML = svg(ICON.gear) + L('설정', 'Settings');
$('views').innerHTML = [['cols', L('칸', 'Columns')], ['list', L('목록', 'List')], ['grid', L('미리보기', 'Grid')]].map(([v, n], i) => `<button data-v="${v}" title="${n} (⌘${i + 1})" aria-label="${n}">${svg(ICON[v])}</button>`).join('');
poll().then(() => {
  started = true;
  const d = S.drives.find(x => x.uuid === localStorage.drive) || S.drives.find(x => x.connected) || S.drives[0];
  if (S.imported) say(L(`예전 앱의 기록 ${S.imported}개를 옮겨 왔어요. 써 둔 메모도 그대로예요. 미리보기는 외장하드를 연결해서 다시 기록하면 생겨요.`, `Brought over ${some(S.imported, 'scan')} from the old app, with your notes. Connect and scan a drive again to get previews.`));
  if ((localStorage.start || localStorage.drive === '*') && S.drives.length) openPage('all'); else if (d) open(d); else draw();
  if (!localStorage.noUpdate) setTimeout(checkUpdate, 5000, true);
  if (sessionStorage.prefs) { openPrefs(sessionStorage.prefs); sessionStorage.removeItem('prefs'); }
});
// 파일을 누르면 검색 칸에서 빠져나와 화살표로 바로 움직일 수 있다.
$('body').addEventListener('mousedown', e => { if (!e.target.closest('textarea,input,button')) document.activeElement?.blur(); });
// 웹킷은 :focus-within 표시를 늦게 지울 때가 있어 직접 켜고 끈다.
$('q').onfocus = () => $('searchbox').classList.add('f');
$('q').onblur = () => { $('searchbox').classList.remove('f'); fold(); };
