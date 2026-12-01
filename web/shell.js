/* Shell (v1). No rules here: it sends messages to the core (Rust → WebAssembly), draws the view model it gets back
   and runs the effects (animate, wait, save a preference). The only state kept here is the 3D camera orbit (presentation). */
'use strict';
const Core = (() => {
  let ex = null;
  const enc = new TextEncoder(), dec = new TextDecoder();
  const call = (fn, s) => {
    const b = enc.encode(s), p = ex.alloc(b.length);
    new Uint8Array(ex.memory.buffer, p, b.length).set(b);
    const q = fn(p, b.length), n = ex.out_len();
    const out = dec.decode(new Uint8Array(ex.memory.buffer, q, n).slice());
    ex.free(q, n);
    return JSON.parse(out);
  };
  return {
    async start() {
      ex = (await WebAssembly.instantiate(window.WASM_BYTES, {})).instance.exports;
      return call(ex.init, window.DATA_TEXT);
    },
    dispatch(msg) { return call(ex.dispatch, JSON.stringify(msg)); },
    image(px, w, h) { const p = ex.alloc(px.length); new Uint8Array(ex.memory.buffer, p, px.length).set(px); ex.image(p, w, h); },   // the photo's pixels (the core keeps them)
  };
})();

const $ = (id) => document.getElementById(id);
const SVGNS = 'http://www.w3.org/2000/svg';
const el = (tag, attrs, parent) => { const e = document.createElementNS(SVGNS, tag); for (const k in attrs) e.setAttribute(k, attrs[k]); if (parent) parent.appendChild(e); return e; };
let VM = null, TX = {};
const tx = (k) => TX[k] != null ? TX[k] : k;

function send(msg) {
  const r = Core.dispatch(msg);
  if (r.error) { console.error('core:', r.error, msg); return; }
  render(r.vm);
  runEffects(r.effects || []);
}

/* ---------- pictures (drawing only: the colours come decided from the core) ---------- */
const ARROW = [[-0.2, 3.05], [0.2, 3.05], [0.2, 2.55], [0.5, 2.55], [0, 1.95], [-0.5, 2.55], [-0.2, 2.55]].map(([x, z]) => [x / 2, 1.95 + (z - 1.95) / 2]);
const SIMCAM = (() => {                                            // the same camera as the 3D simulator, for the 3D pictures
  const C = [5.9, 4.96, 7.55], th = Math.tan(32 * Math.PI / 360);
  const nrm = (v) => { const l = Math.hypot(v[0], v[1], v[2]); return v.map(x => x / l); };
  const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
  const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
  const f = nrm(C.map(x => -x)), r = nrm(cross(f, [0, 1, 0])), u = cross(r, f);
  const proj = (v) => { const d = [v[0] - C[0], v[1] - C[1], v[2] - C[2]], z = dot(d, f); return [dot(d, r) / z / th, -dot(d, u) / z / th]; };
  const faceQuad = (p, n, off, half) => {
    const ax = [0, 1, 2].filter(i => n[i] === 0).map(i => { const a = [0, 0, 0]; a[i] = 1; return a; });
    return [[-1, -1], [1, -1], [1, 1], [-1, 1]].map(([s, t]) => proj([0, 1, 2].map(i => p[i] + off * n[i] + half * (s * ax[0][i] + t * ax[1][i]))));
  };
  let lo = [1e9, 1e9], hi = [-1e9, -1e9];
  for (let x = -1; x <= 1; x++) for (let y = -1; y <= 1; y++) for (let z = -1; z <= 1; z++)
    [[1, 0, 0], [0, 1, 0], [0, 0, 1]].forEach(n => faceQuad([x, y, z], n, 0.485, 0.485).forEach(q => { lo = [Math.min(lo[0], q[0]), Math.min(lo[1], q[1])]; hi = [Math.max(hi[0], q[0]), Math.max(hi[1], q[1])]; }));
  ARROW.forEach(([x, z]) => { const q = proj([x, -1.5, z]); lo = [Math.min(lo[0], q[0]), Math.min(lo[1], q[1])]; hi = [Math.max(hi[0], q[0]), Math.max(hi[1], q[1])]; });
  const side = Math.max(hi[0] - lo[0], hi[1] - lo[1]) * 1.1, cx = (lo[0] + hi[0]) / 2, cy = (lo[1] + hi[1]) / 2;
  return { faceQuad, proj, box: [cx - side / 2, cy - side / 2, side, side].join(' ') };
})();
function figureSVG(fig, look) {
  if (fig.kind === 'persp') {
    const svg = el('svg', { viewBox: SIMCAM.box }), pts = (q) => q.map(v => v.join(',')).join(' ');
    el('polygon', { points: ARROW.map(([x, z]) => SIMCAM.proj([x, -1.5, z]).join(',')).join(' '), fill: 'none', stroke: '#2b2f3a', 'stroke-width': 0.016, 'stroke-linejoin': 'round' }, svg);
    fig.stickers.forEach(({ p, n }) => el('polygon', { points: pts(SIMCAM.faceQuad(p, n, 0.4875, 0.5)), fill: fig.body, stroke: fig.body, 'stroke-width': 0.004, 'stroke-linejoin': 'round' }, svg));
    fig.stickers.forEach(({ p, n, fill }) => el('polygon', { points: pts(SIMCAM.faceQuad(p, n, 0.4875, 0.42)), fill }, svg));
    return svg;
  }
  const G = 0.208, off = 0.3, svg = el('svg', { viewBox: '-2.35 -2.35 7.7 7.7' });
  fig.cells.forEach(({ x, y, fill }) => el('rect', { x, y, width: 1, height: 1, fill }, svg));
  fig.cells.forEach(({ x, y, hatch }) => {            // two diagonals over a sticker that does not matter; the grid covers their ends
    if (hatch) el('path', { d: `M${x} ${y + 0.7}L${x + 0.7} ${y}M${x + 0.3} ${y + 1}L${x + 1} ${y + 0.3}`, stroke: hatch, 'stroke-width': 0.13, fill: 'none' }, svg);
  });
  fig.cells.forEach(({ x, y }) => el('rect', { x, y, width: 1, height: 1, fill: 'none', stroke: '#000', 'stroke-width': 0.15, 'stroke-linejoin': 'miter' }, svg));
  if (look) fig.cells.forEach(({ x, y, mark }) => {   // a margin in the sticker's own colour, a thin black ring, a lighter middle
    const R = 0.035, M = 0.07, i = 0.075 + M + R / 2;
    if (mark) el('rect', { x: x + i, y: y + i, width: 1 - 2 * i, height: 1 - 2 * i, fill: mark, stroke: '#000', 'stroke-width': R }, svg);
  });
  el('polygon', { points: [[1.33, 5.3], [1.67, 5.3], [1.67, 5.05], [1.88, 5.05], [1.5, 4.8], [1.12, 5.05], [1.33, 5.05]].map(v => v.join(',')).join(' '), fill: 'none', stroke: '#2b2f3a', 'stroke-width': 0.07, 'stroke-linejoin': 'round', transform: 'rotate(' + 90 * (fig.arrow || 0) + ' 1.5 1.5)' }, svg);
  const bar = (x1, y1, x2, y2, c) => el('line', { x1, y1, x2, y2, stroke: c, 'stroke-width': 0.33 }, svg);
  bar(0, -1 - G - off, 3, -1 - G - off, fig.bars.B); bar(0, 4 + G + off, 3, 4 + G + off, fig.bars.F);
  bar(-1 - G - off, 0, -1 - G - off, 3, fig.bars.L); bar(4 + G + off, 0, 4 + G + off, 3, fig.bars.R);
  return svg;
}
/* algorithm lines (layout decided by the core): cells keep the id the core uses to point at the move being played */
function algDOM(lay, cells) {
  const root = document.createElement('div'); root.className = 'alg';
  const ag = document.createElement('div'); ag.className = 'ag'; root.appendChild(ag);
  const cell = (cls) => { const c = document.createElement('span'); c.className = cls; ag.appendChild(c); return c; };
  const tok = (parent, c) => { const e = document.createElement('span'); e.className = c.off ? 'tk off' : 'tk'; e.textContent = c.tok; parent.appendChild(e); if (cells) { cells.set(c.id, e); e.dataset.cell = c.id; } };
  const cols = ['calc(var(--u) * 1.1)'];
  if (lay.has_grp) cols.push('calc(var(--u) * 0.4)');
  for (let i = 0; i < lay.n_move; i++) cols.push('var(--u)');
  if (lay.has_grp) cols.push('calc(var(--u) * 0.4)');
  if (lay.has_mul) cols.push('calc(var(--u) * 0.9)');
  if (lay.has_post) cols.push('calc(var(--u) * 1.1)');
  if (lay.name_len) { const w = Math.ceil(lay.name_len * 5.6 + 6); ag.style.setProperty('--nmw', w + 'px'); cols.push('minmax(' + w + 'px, 1fr)'); }
  ag.style.gridTemplateColumns = cols.join(' ');
  lay.rows.forEach(r => {
    const pc = cell('pre'); r.pre.forEach(c => tok(pc, c));
    if (lay.has_grp) cell('op').textContent = r.open;
    for (let i = 0; i < lay.n_move; i++) {
      const c = cell('mv'); if (i < r.moves.length) tok(c, r.moves[i]);
      if (r.inner) { if (i === r.inner[0]) c.classList.add('pl'); if (i === r.inner[0] + r.inner[1] - 1) c.classList.add('pr'); }   // a named sequence inside a repeated group
    }
    if (lay.has_grp) cell('cl').textContent = r.close;
    if (lay.has_mul) cell('mul').textContent = r.mul ? r.mul + 'x' : '';
    if (lay.has_post) { const qc = cell('post'); r.post.forEach(c => tok(qc, c)); }
    if (lay.name_len) cell('nm').textContent = r.name;
  });
  return root;
}

/* ---------- tabs and lists ---------- */
const savedTop = {};
let listRev = -1, tabsKey = '';
const CVB_SVG = '<svg viewBox="0 0 24 24" width="24" height="24" aria-hidden="true" class="cvi"><path fill="currentColor" d="M12,3A9,9 0 0,0 3,12A9,9 0 0,0 12,21A1.5,1.5 0 0,0 13.5,19.5C13.5,19.11 13.35,18.76 13.11,18.5C12.88,18.23 12.73,17.88 12.73,17.5A1.5,1.5 0 0,1 14.23,16H16A5,5 0 0,0 21,11C21,6.58 16.97,3 12,3M6.5,12A1.5,1.5 0 0,1 5,10.5A1.5,1.5 0 0,1 6.5,9A1.5,1.5 0 0,1 8,10.5A1.5,1.5 0 0,1 6.5,12M9.5,8A1.5,1.5 0 0,1 8,6.5A1.5,1.5 0 0,1 9.5,5A1.5,1.5 0 0,1 11,6.5A1.5,1.5 0 0,1 9.5,8M14.5,8A1.5,1.5 0 0,1 13,6.5A1.5,1.5 0 0,1 14.5,5A1.5,1.5 0 0,1 16,6.5A1.5,1.5 0 0,1 14.5,8M17.5,12A1.5,1.5 0 0,1 16,10.5A1.5,1.5 0 0,1 17.5,9A1.5,1.5 0 0,1 19,10.5A1.5,1.5 0 0,1 17.5,12Z"/></svg>';
function renderTabs(vm) {
  const tl = document.querySelector('.tabs .tl'), main = document.querySelector('main.panes');
  const key = vm.tabs.map(t => t.name).join('\n');
  if (key !== tabsKey) {                                           // other stages: rebuild tabs and panes
    tabsKey = key; tl.replaceChildren(); main.querySelectorAll(':scope > section.pane').forEach(p => p.remove());
    const before = main.firstElementChild;
    vm.tabs.forEach(t => {
      const b = document.createElement('button'); b.className = 'tab'; b.type = 'button'; b.id = 'tab-' + t.name; b.dataset.k = t.name; b.textContent = t.name;
      b.setAttribute('role', 'tab'); b.setAttribute('aria-controls', 'pane-' + t.name);
      b.addEventListener('click', () => { const pn = $('pane-' + VM.tab); if (pn && !pn.hidden) savedTop[VM.tab] = pn.scrollTop; send({ t: 'TabTap', stage: t.name }); });
      tl.appendChild(b);
      const p = document.createElement('section'); p.className = 'pane'; p.id = 'pane-' + t.name; p.hidden = true; p.setAttribute('role', 'tabpanel');
      const l = document.createElement('div'); l.className = 'list'; p.appendChild(l); main.insertBefore(p, before);
    });
  }
  vm.tabs.forEach(t => {
    $('tab-' + t.name).setAttribute('aria-selected', String(t.selected));
    const p = $('pane-' + t.name), was = p.hidden; p.hidden = !t.selected;
    if (was && t.selected) { p.scrollTop = savedTop[t.name] || 0; fitCaseButtons(); }
  });
  $('camBtn').style.display = vm.camBtn ? '' : 'none'; $('camBtn').disabled = !!vm.camOff;
  $('setBtn').setAttribute('aria-pressed', String(!!vm.setBtn));
}
const plates = new Map();                                          // 'stage/i' -> plate element
function zoneAt(plate, e) {                                        // which face of the flat picture a point falls on (picture units)
  const svg = plate.querySelector('svg:not(.rot):not(.cvi)'); if (!svg) return null;
  const r = svg.getBoundingClientRect(), vx = -2.35 + 7.7 * (e.clientX - r.left) / r.width, vy = -2.35 + 7.7 * (e.clientY - r.top) / r.height;
  if (vx >= -0.1 && vx <= 3.1 && vy >= -0.1 && vy <= 3.1) return 'up';
  if (vy < -0.1 && vx >= -0.3 && vx <= 3.3) return 'back';
  if (vy > 3.1 && vx >= -0.3 && vx <= 3.3) return 'front';
  if (vx < -0.1 && vy >= -0.3 && vy <= 3.3) return 'left';
  if (vx > 3.1 && vy >= -0.3 && vy <= 3.3) return 'right';
  return null;
}
function setFigure(plate, fig) {
  const old = plate.querySelector('svg:not(.rot):not(.cvi)'), s = figureSVG(fig, plate.dataset.look);
  if (old) old.replaceWith(s); else plate.prepend(s);
}
function fitCaseButtons() {                                        // case buttons wider than the plate: the row takes the card's width, lines centred
  document.querySelectorAll('.ct').forEach(ct => {
    const w = ct.parentElement.querySelector('.plate'); if (!w || !w.offsetWidth) return;
    ct.classList.remove('wide');
    const bs = [...ct.children], need = bs.reduce((a, b) => a + b.offsetWidth, 0) + 6 * (bs.length - 1);
    ct.classList.toggle('wide', need > w.offsetWidth + 0.5);
  });
}
window.addEventListener('resize', fitCaseButtons);
const UNFOLD_MORE = 'M12,18.17L8.83,15L7.42,16.41L12,21L16.59,16.41L15.17,15M12,5.83L15.17,9L16.58,7.59L12,3L7.41,7.59L8.83,9L12,5.83Z';
const UNFOLD_LESS = 'M16.59,5.41L15.17,4L12,7.17L8.83,4L7.41,5.41L12,10M7.41,18.59L8.83,20L12,16.83L15.17,20L16.58,18.59L12,14L7.41,18.59Z';
function renderLists(lists) {
  plates.clear();
  const tops = lists.panes.map(pane => { const e = $('pane-' + pane.stage); return e ? e.scrollTop : 0; });
  lists.panes.forEach(pane => {
    const host = $('pane-' + pane.stage).querySelector('.list'); host.replaceChildren();
    pane.items.forEach(it => {
      if (it.band != null) {
        const b = document.createElement('div'); b.className = 'band';
        const tg = document.createElement('button'); tg.type = 'button'; tg.className = 'bbtn tg'; tg.setAttribute('aria-label', it.openLabel); tg.setAttribute('aria-expanded', String(!!it.open));
        tg.innerHTML = '<svg viewBox="0 0 24 24" width="18" height="18" aria-hidden="true"><path d="M7 10l5 5 5-5" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"/></svg>';
        tg.addEventListener('click', () => send({ t: 'GroupOpen', stage: it.stage, group: it.group, open: !it.open }));
        const nm = document.createElement('span'); nm.className = 'bname'; nm.textContent = it.band;
        b.append(tg);
        if (it.all != null) {                                      // first group: unfold more / unfold less for the whole stage
          const ab = document.createElement('button'); ab.type = 'button'; ab.className = 'bbtn al'; ab.setAttribute('aria-label', it.allLabel);
          ab.innerHTML = '<svg viewBox="0 0 24 24" width="18" height="18" aria-hidden="true"><path fill="currentColor" d="' + (it.all ? UNFOLD_LESS : UNFOLD_MORE) + '"/></svg>';
          ab.addEventListener('click', () => send({ t: 'GroupsAll', stage: it.stage }));
          b.appendChild(ab);
        }
        b.append(nm);
        if (it.all != null) { const bal = document.createElement('span'); bal.className = 'bbtn ph'; b.appendChild(bal); }   // keeps the name centred
        if (it.main != null) {
          const mb = document.createElement('button'); mb.type = 'button'; mb.className = 'bbtn mn'; mb.setAttribute('aria-label', it.mainLabel); mb.setAttribute('aria-pressed', String(!!it.main));
          mb.innerHTML = '<svg viewBox="0 0 24 24" width="18" height="18" aria-hidden="true"><path d="M12 3.5l2.6 5.4 5.9.8-4.3 4.1 1.1 5.9L12 16.9 6.7 19.7l1.1-5.9L3.5 9.7l5.9-.8z" stroke="currentColor" stroke-width="2" stroke-linejoin="round" fill="' + (it.main ? 'currentColor' : 'none') + '"/></svg>';
          mb.addEventListener('click', () => send({ t: 'StageMain', stage: it.stage }));
          b.appendChild(mb);
        } else { const sp = document.createElement('span'); sp.className = 'bbtn ph'; b.appendChild(sp); }
        if (!it.open) b.classList.add('shut');
        host.appendChild(b); return;
      }
      const st = pane.stage, i = it.i;
      const card = document.createElement('div'); card.className = 'card'; card.setAttribute('aria-label', it.aria);
      const ct = document.createElement('div'); ct.className = 'ct';
      it.btns.forEach(x => {
        const b = document.createElement('button'); b.className = 'btn'; b.type = 'button'; b.textContent = x.name; b.setAttribute('aria-pressed', String(x.pressed)); if (x.cross) b.classList.add('xalt');
        ['pointerdown', 'pointerup'].forEach(ev => b.addEventListener(ev, (e) => e.stopPropagation()));
        b.addEventListener('click', (e) => { e.stopPropagation(); send({ t: 'CardAlg', stage: st, i, k: x.k }); });
        ct.appendChild(b);
      });
      const plate = document.createElement('div'); plate.className = 'plate'; const pk = st + '/' + i; plates.set(pk, (plates.get(pk) || []).concat(plate));
      if (it.look) plate.dataset.look = '1';
      setFigure(plate, it.fig);
      const cvb = document.createElement('button'); cvb.className = 'cvb'; cvb.type = 'button'; cvb.setAttribute('aria-label', tx('variar_cores')); cvb.innerHTML = CVB_SVG;
      ['pointerdown', 'pointerup', 'click'].forEach(ev => cvb.addEventListener(ev, (e) => e.stopPropagation()));
      cvb.addEventListener('click', () => send({ t: 'CardColours', stage: st, i }));
      plate.appendChild(cvb);
      if (pane.turnable) {
        plate.classList.add('turn');
        const ar = el('svg', { viewBox: '0 0 24 24', class: 'rot' }, plate);
        el('path', { d: 'M4 4 A16 16 0 0 1 20 20', fill: 'none', stroke: 'currentColor', 'stroke-width': 2, 'stroke-linecap': 'round' }, ar);
        el('polygon', { points: '1,4 6,1.2 6,6.8', fill: 'currentColor' }, ar);
        el('polygon', { points: '20,23 17.2,18 22.8,18', fill: 'currentColor' }, ar);
      }
      let d0 = null;                                               // a gesture on the picture goes to the core: where it started and how far it went
      plate.addEventListener('pointerdown', (e) => { d0 = { x: e.clientX, y: e.clientY, z: zoneAt(plate, e) }; try { plate.setPointerCapture(e.pointerId); } catch (_) {} });
      plate.addEventListener('pointerup', (e) => { if (!d0) return; const g = d0; d0 = null; send({ t: 'CardGesture', stage: st, i, zone: g.z, dx: e.clientX - g.x, dy: e.clientY - g.y }); });
      plate.addEventListener('pointercancel', () => { d0 = null; });
      plate.addEventListener('click', (e) => e.stopPropagation());
      card.append(ct, plate, algDOM(it.alg));
      card.addEventListener('click', () => send({ t: 'CardClick', stage: st, i, key: false }));
      host.appendChild(card);
    });
  });
  lists.panes.forEach((pane, k) => { const e = $('pane-' + pane.stage); if (e && tops[k]) e.scrollTop = tops[k]; });   // a button of a card redraws the lists: the scroll stays
  fitCaseButtons();
}

/* ---------- settings ---------- */
function renderSettings(s) {
  const sh = $('setSheet');
  if (!s) { sh.hidden = true; return; }
  $('secMain').textContent = s.main.title; $('setMainLbl').textContent = s.main.label;
  $('setMain').checked = !!s.main.on;
  $('setNoRotLbl').textContent = s.norot.label; $('setNoRot').checked = !!s.norot.on;
  $('setTwoLbl').textContent = s.two.label; $('setTwo').checked = !!s.two.on;
  $('setOldLbl').textContent = s.old.label; $('setOld').checked = !!s.old.on;
  $('setStorage').textContent = s.storage || ''; $('setStorage').hidden = !s.storage;
  const host = $('algBoxes'); host.replaceChildren();
  s.boxes.forEach((b, i) => {
    if (b.partial && !(i > 0 && s.boxes[i - 1].partial)) { const h = document.createElement('h3'); h.textContent = s.partialTitle; host.appendChild(h); }   // the partial methods come after the complete ones, under their own heading
    const bt = document.createElement('button'); bt.type = 'button'; bt.className = 'optBox'; bt.setAttribute('aria-pressed', String(b.pressed));
    const hd = document.createElement('div'); hd.className = 'optHead'; hd.textContent = b.name; bt.appendChild(hd);
    b.lines.forEach(l => { const p = document.createElement('p'), st = document.createElement('strong'); st.textContent = l.txt ? l.k + ':' : l.k; p.append(st); if (l.txt) p.append(' ' + l.txt); bt.appendChild(p); });
    bt.addEventListener('click', () => send({ t: 'SettingsPick', i }));
    host.appendChild(bt);
  });
  sh.hidden = false;
}
$('setBtn').addEventListener('click', () => send({ t: 'SettingsOpen' }));
$('simBack').addEventListener('click', () => send({ t: 'SimBack' }));
$('camBack').addEventListener('click', () => send({ t: 'CloseCapture' }));
$('resBack').addEventListener('click', () => send({ t: 'CloseCapture' }));
$('setCancel').addEventListener('click', () => send({ t: 'SettingsCancel' }));
$('setOk').addEventListener('click', () => send({ t: 'SettingsOk' }));
$('setMain').addEventListener('change', (e) => send({ t: 'SettingsMain', on: e.target.checked }));
$('setNoRot').addEventListener('change', (e) => send({ t: 'SettingsNoRot', on: e.target.checked }));
$('setTwo').addEventListener('change', (e) => send({ t: 'SettingsTwoMoves', on: e.target.checked }));
$('setOld').addEventListener('change', (e) => send({ t: 'SettingsOld', on: e.target.checked }));

/* ---------- 3D (drawing and animation only) ---------- */
let three = null, cells = new Map(), segsKey = '', sceneRev = -1, paletteRev = -1;
function initThree() {
  const host = $('cv');
  const renderer = new THREE.WebGLRenderer({ antialias: true, alpha: true });
  renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 2));
  host.appendChild(renderer.domElement);
  const scene = new THREE.Scene(), camera = new THREE.PerspectiveCamera(32, 1, 0.1, 100);
  camera.position.set(5.9, 4.96, 7.55); camera.lookAt(0, 0, 0);
  const view = new THREE.Group(); scene.add(view);
  const cube = new THREE.Group(); view.add(cube);
  let arrowMesh;
  { const w = 0.045, pos = [];
    ARROW.forEach(([x, z], i) => {
      const [x2, z2] = ARROW[(i + 1) % ARROW.length], dx = x2 - x, dz = z2 - z, l = Math.hypot(dx, dz), ux = dx / l, uz = dz / l, nx = -uz * w / 2, nz = ux * w / 2, e = w / 2;
      const A = [x - ux * e + nx, z - uz * e + nz], B = [x2 + ux * e + nx, z2 + uz * e + nz], C = [x2 + ux * e - nx, z2 + uz * e - nz], D = [x - ux * e - nx, z - uz * e - nz];
      [A, B, C, A, C, D].forEach(v => pos.push(v[0], -1.51, v[1]));
    });
    const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.Float32BufferAttribute(pos, 3));
    arrowMesh = new THREE.Mesh(g, new THREE.MeshBasicMaterial({ color: 0xffffff, side: THREE.DoubleSide })); view.add(arrowMesh);
  }
  three = { arrow: arrowMesh, renderer, scene, camera, view, cube, bodyGeo: new THREE.BoxGeometry(0.97, 0.97, 0.97), bodyMat: new THREE.MeshBasicMaterial({ color: 0x0b0b0d }),
    stGeo: new THREE.PlaneGeometry(0.84, 0.84), mats: {}, anim: null, raf: 0, cubies: [], palette: {} };
  const R = three.rot = { px: 0, py: 0, vx: 0, vy: 0, last: 0 };
  let drag = null;
  host.addEventListener('pointerdown', (e) => {
    if (e.target.closest && e.target.closest('.vreset, #cvPick, .oddsBox')) return;
    three.resetAnim = null; drag = { x: e.clientX, y: e.clientY }; R.vx = R.vy = 0; R.last = performance.now();
    try { host.setPointerCapture(e.pointerId); } catch (err) {}
  });
  const onMove = (e) => {
    let dx = e.clientX - drag.x, dy = e.clientY - drag.y; drag = { x: e.clientX, y: e.clientY };
    if (window.__rot) { const t = window.__rot * Math.PI / 180; const a2 = dx * Math.cos(t) + dy * Math.sin(t), b2 = -dx * Math.sin(t) + dy * Math.cos(t); dx = a2; dy = b2; }
    R.px += dx * 0.012; R.py += dy * 0.012;
    const now = performance.now(), dt = Math.max(8, now - R.last) / 1000; R.last = now;
    R.vx = R.vx * 0.6 + (dx * 0.012 / dt) * 0.4; R.vy = R.vy * 0.6 + (dy * 0.012 / dt) * 0.4;
  };
  host.addEventListener('pointermove', (e) => { if (!drag) return; const list = e.getCoalescedEvents ? e.getCoalescedEvents() : null; if (list && list.length) list.forEach(onMove); else onMove(e); });
  const end = () => { drag = null; if (performance.now() - R.last > 90) R.vx = R.vy = 0; R.vx = Math.max(-8, Math.min(8, R.vx)); R.vy = Math.max(-8, Math.min(8, R.vy)); };
  host.addEventListener('pointerup', end); host.addEventListener('pointercancel', end);
  R.dragging = () => !!drag;
  $('simCol').addEventListener('click', () => send({ t: 'SimColours' }));
  $('freeFlip').addEventListener('click', () => send({ t: 'FreeFlip' }));
  $('viewReset').addEventListener('click', () => { R.px = R.py = R.vx = R.vy = 0; three.turn = null; three.resetAnim = { t0: performance.now(), dur: 450, from: three.view.quaternion.clone() }; });
  [['turnL', -1], ['turnR', 1]].forEach(([id, dir]) => $(id).addEventListener('click', () => {
    if (three.resetAnim) return;
    const t = three.turn; if (t) three.view.quaternion.premultiply(new THREE.Quaternion().setFromAxisAngle(new THREE.Vector3(0, 1, 0), (1 - t.done) * t.ang));
    three.turn = { t0: performance.now(), dur: 280, ang: dir * Math.PI / 2, done: 0 };
  }));
  let e0 = null;                                                   // a tap (not a drag) on the left / right strip: the core decides what it does
  host.addEventListener('pointerdown', (e) => { e0 = { x: e.clientX, y: e.clientY, t: performance.now() }; });
  host.addEventListener('pointerup', (e) => {
    if (!e0) return; const moved = Math.hypot(e.clientX - e0.x, e.clientY - e0.y), dt = performance.now() - e0.t; e0 = null;
    if (moved > 8 || dt > 500 || (e.target.closest && e.target.closest('.vreset, #cvPick, .oddsBox'))) return;
    const r = host.getBoundingClientRect(), b = host.querySelector('.vreset.vturn.r'), w = b ? (r.right - b.getBoundingClientRect().left) : 48;
    if (e.clientX >= r.right - w) send({ t: 'Edge', right: true }); else if (e.clientX <= r.left + w) send({ t: 'Edge', right: false });
  });
  window.addEventListener('resize', fitSheet);
}
const parseTok = (t) => {                                          // which layer a move turns and how (drawing the animation needs it)
  const m = /^([RLUDFB]w|[RLUDFBrludfbMESxyz])(2'|2|')?$/.exec(t); if (!m) return null;
  const L = m[1].length === 2 ? m[1][0].toLowerCase() : m[1];
  const F = { R: [1, 0, 0], L: [-1, 0, 0], U: [0, 1, 0], D: [0, -1, 0], F: [0, 0, 1], B: [0, 0, -1] }, dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
  let sp;
  if (F[L]) sp = { axis: F[L], deg: -90, cond: p => dot(p, F[L]) === 1 };
  else if ('rludfb'.includes(L)) { const n = F[L.toUpperCase()]; sp = { axis: n, deg: -90, cond: p => dot(p, n) >= 0 }; }
  else sp = { M: { axis: [1, 0, 0], deg: 90, cond: p => p[0] === 0 }, E: { axis: [0, 1, 0], deg: 90, cond: p => p[1] === 0 }, S: { axis: [0, 0, 1], deg: -90, cond: p => p[2] === 0 },
    x: { axis: [1, 0, 0], deg: -90, cond: () => true }, y: { axis: [0, 1, 0], deg: -90, cond: () => true }, z: { axis: [0, 0, 1], deg: -90, cond: () => true } }[L];
  return { sp, turns: m[2] === '2' ? 2 : m[2] === "2'" ? -2 : m[2] === "'" ? -1 : 1 };
};
function setPalette(colours) {
  const T = three; T.palette = colours;
  for (const k in colours) { if (!T.mats[k]) T.mats[k] = new THREE.MeshBasicMaterial({ color: new THREE.Color(colours[k]) }); else T.mats[k].color.set(colours[k]); }
  if (colours.corpo) T.bodyMat.color.set(colours.corpo);
  (T.pending || []).forEach(f => { f.from.set(colours[f.c]); f.to.set(colours[f.t]); if (!T.fade) f.mat.color.copy(T.revealed ? f.to : f.from); });
}
const Y_AXIS = () => new THREE.Vector3(0, 1, 0);
function placeArrow() {                                            // the arrow: the frame of the turns not played, then its own turn about the vertical
  const T = three; if (!T) return;
  T.arrow.quaternion.copy(T.arrowFrame || new THREE.Quaternion()).multiply(new THREE.Quaternion().setFromAxisAngle(Y_AXIS(), T.arrowY || 0));
}
function setArrowFrame(m, snap) {                                  // m: 9 numbers (rows of the matrix), or null when no cube turn was left out
  const T = three; if (!T) return;
  const key = m ? m.join(',') : '';
  if (T.arrowFrameKey === key && !snap) return;
  T.arrowFrameKey = key;
  const to = m ? new THREE.Quaternion().setFromRotationMatrix(new THREE.Matrix4().set(m[0], m[1], m[2], 0, m[3], m[4], m[5], 0, m[6], m[7], m[8], 0, 0, 0, 0, 1)) : new THREE.Quaternion();
  const from = (T.arrowFrame || new THREE.Quaternion()).clone();
  if (snap || from.angleTo(to) < 1e-3) { T.arrowFrame = to; T.arrowTurn = null; placeArrow(); return; }
  T.arrowTurn = { t0: performance.now(), dur: 450, from, to };      // the arrow turns to the new reference face: the eye follows it
}
function buildScene(sc) {
  const T = three;
  if (T.anim) { const a = T.anim; T.anim = null; a.done = true; }
  while (T.cube.children.length) T.cube.remove(T.cube.children[0]);
  T.cubies = []; T.fade = null; T.revealed = false; const fades = [], map = new Map();
  for (let x = -1; x <= 1; x++) for (let y = -1; y <= 1; y++) for (let z = -1; z <= 1; z++) {
    const g = new THREE.Group(); g.position.set(x, y, z); g.userData.p = [x, y, z]; g.add(new THREE.Mesh(T.bodyGeo, T.bodyMat));
    T.cube.add(g); T.cubies.push(g); map.set(x + ',' + y + ',' + z, g);
  }
  sc.stickers.forEach(s => {
    const mat = s.t ? T.mats[s.c].clone() : T.mats[s.c], m = new THREE.Mesh(T.stGeo, mat);
    if (s.t) fades.push({ mat, from: new THREE.Color(T.palette[s.c]), to: new THREE.Color(T.palette[s.t]), c: s.c, t: s.t });
    m.position.set(s.n[0] * 0.4875, s.n[1] * 0.4875, s.n[2] * 0.4875);
    m.quaternion.setFromUnitVectors(new THREE.Vector3(0, 0, 1), new THREE.Vector3(s.n[0], s.n[1], s.n[2]));
    map.get(s.p.join(',')).add(m);
  });
  T.pending = fades;
  T.arrow.visible = sc.arrowVisible !== false; T.arrowY = (sc.arrow || 0) * Math.PI / 2; placeArrow();
}
function animateMove(id, tok, q, withArrow, ms) {
  const T = three, pt = parseTok(tok); if (!pt) { send({ t: 'AnimDone', id }); return; }
  const pivot = new THREE.Group(); T.cube.add(pivot);
  T.cubies.filter(g => pt.sp.cond(g.userData.p.map(Math.round))).forEach(g => pivot.attach(g));
  T.anim = { id, t0: performance.now(), dur: ms, pivot, axis: new THREE.Vector3(...pt.sp.axis), total: THREE.MathUtils.degToRad(pt.sp.deg * pt.turns * (q || 1)), ar: withArrow ? { r0: T.arrowY || 0 } : null };
}
function frame(now) {
  const T = three; if (!T) return;
  T.raf = requestAnimationFrame(frame);
  if (T.resetAnim) { const a = T.resetAnim, t = Math.min(1, (now - a.t0) / a.dur), e = 1 - Math.pow(1 - t, 3); T.view.quaternion.copy(a.from).slerp(new THREE.Quaternion(), e); if (t >= 1) T.resetAnim = null; }
  if (T.turn) { const u = T.turn, t = Math.min(1, (now - u.t0) / u.dur), e = t * t * (3 - 2 * t); T.view.quaternion.premultiply(new THREE.Quaternion().setFromAxisAngle(new THREE.Vector3(0, 1, 0), (e - u.done) * u.ang)).normalize(); u.done = e; if (t >= 1) T.turn = null; }
  const R = T.rot;
  if (R && !T.resetAnim) {
    const dt = Math.min(0.05, Math.max(0.001, (now - (T.lastT || now)) / 1000)); T.lastT = now;
    let ax = 0, ay = 0; const k = 1 - Math.exp(-dt / 0.045);
    ax += R.px * k; ay += R.py * k; R.px -= R.px * k; R.py -= R.py * k;
    if (!R.dragging()) { ax += R.vx * dt; ay += R.vy * dt; const d = Math.exp(-dt * 3.2); R.vx *= d; R.vy *= d; if (Math.abs(R.vx) < 0.02 && Math.abs(R.vy) < 0.02) R.vx = R.vy = 0; }
    if (ax || ay) { T.view.quaternion.premultiply(new THREE.Quaternion().setFromAxisAngle(new THREE.Vector3(0, 1, 0), ax)).premultiply(new THREE.Quaternion().setFromAxisAngle(new THREE.Vector3(1, 0, 0), ay)); T.view.quaternion.normalize(); }
  }
  if (T.fade) { const f = T.fade, t = Math.min(1, (now - f.t0) / f.dur), e = t * t * (3 - 2 * t); f.items.forEach(i => i.mat.color.copy(i.from).lerp(i.to, e)); if (t >= 1) T.fade = null; }
  if (T.arrowTurn) { const u = T.arrowTurn, t = Math.min(1, (now - u.t0) / u.dur), e = t * t * (3 - 2 * t); T.arrowFrame = u.from.clone().slerp(u.to, e); placeArrow(); if (t >= 1) { T.arrowTurn = null; if (T.waiting) { const w = T.waiting; T.waiting = null; animateMove(w.id, w.tok, w.q, w.arrow, w.ms); } } }
  if (T.anim) {
    const a = T.anim, t = Math.min(1, (now - a.t0) / a.dur), e = t < .5 ? 2 * t * t : 1 - Math.pow(-2 * t + 2, 2) / 2;
    a.pivot.quaternion.setFromAxisAngle(a.axis, a.total * e);
    if (a.ar) { T.arrowY = a.ar.r0 + a.total * e; placeArrow(); }
    if (t >= 1) { T.anim = null; send({ t: 'AnimDone', id: a.id }); }
  }
  T.renderer.render(T.scene, T.camera);
  if (circles) updateMarkers();
}
function fitSheet() {
  const sheet = $('sheet'); if (sheet.hidden) return;
  const body = sheet.querySelector('.sbody'), cv = $('cv'), cs = getComputedStyle(body);
  const avail = body.clientHeight - parseFloat(cs.paddingTop) - parseFloat(cs.paddingBottom), gap = parseFloat(cs.rowGap) || 0;
  let others = 0; const kids = [...body.children].filter(k => !k.hidden);
  kids.forEach(k => { if (k !== cv) others += k.offsetHeight; }); others += gap * (kids.length - 1);
  const wmax = Math.min(body.clientWidth - parseFloat(cs.paddingLeft) - parseFloat(cs.paddingRight), 440);
  const size = Math.max(120, Math.min(wmax, avail - others));
  cv.style.width = size + 'px';
  if (three) { const w = cv.clientWidth || 300; three.renderer.setSize(w, w, false); three.camera.aspect = 1; three.camera.updateProjectionMatrix(); }
}

/* ---------- the simulator sheet ---------- */
function renderSim(s) {
  const sheet = $('sheet');
  if (!s) { if (!sheet.hidden) { sheet.hidden = true; if (three && three.raf) { cancelAnimationFrame(three.raf); three.raf = 0; } } segsKey = ''; return; }
  const opening = sheet.hidden;
  sheet.hidden = false;
  $('sheetTitle').textContent = s.title;
  if (!three) { try { initThree(); } catch (e) { $('cv').textContent = tx('sem_3d'); } }
  if (three) {
    if (s.palette.rev !== paletteRev) { paletteRev = s.palette.rev; setPalette(s.palette.colours); }
    if (s.scene.rev !== sceneRev) { sceneRev = s.scene.rev; buildScene(s.scene); }
    setArrowFrame(s.frame, three.simTitle !== s.title); three.simTitle = s.title;
    if (!three.raf) three.raf = requestAnimationFrame(frame);
  }
  const c = s.controls;
  $('playBtn').setAttribute('aria-pressed', String(c.play)); $('playBtn').setAttribute('aria-label', c.playLabel);
  $('rewBtn').setAttribute('aria-pressed', String(c.rew)); $('rewBtn').setAttribute('aria-label', c.rewLabel);
  $('lineBtn').setAttribute('aria-pressed', String(c.line));
  document.querySelectorAll('.sp').forEach(b => b.setAttribute('aria-pressed', String(+b.dataset.s === c.speed)));
  document.querySelectorAll('.ctrl button:not(.fbtn)').forEach(b => { b.disabled = !c.enabled; });
  document.querySelectorAll('.sp').forEach(b => { b.disabled = false; });   // the speed is always there to change
  $('simCol').hidden = !c.colours;
  renderFree(s);
  const slider = $('slider'); slider.min = 0; slider.max = c.max; slider.value = c.k;
  $('stepLbl').textContent = c.label;
  document.querySelector('.sl').hidden = !s.showAlg; $('mAlg').hidden = !s.showAlg;
  const key = JSON.stringify(s.segs);
  if (key !== segsKey) {
    segsKey = key; cells = new Map();
    const holder = $('mAlg'), nodes = [];
    holder.classList.toggle('solList', s.segs.length > 1 || !!(s.segs[0] && s.segs[0].title));
    s.segs.forEach(g => {
      if (g.title) { const t = document.createElement('div'); t.className = 'solTitle' + (g.gold ? '' : ' plain'); t.textContent = g.title; nodes.push(t); }
      nodes.push(...algDOM(g.alg, cells).childNodes);
    });
    holder.replaceChildren(...nodes);
  }
  cells.forEach(e => e.classList.remove('on'));
  const on = s.hl != null && cells.get(s.hl);
  if (on) { on.classList.add('on'); const lh = $('mAlg'); if (lh.classList.contains('solList')) { const r = on.getBoundingClientRect(), hr = lh.getBoundingClientRect(); if (r.top < hr.top + 26 || r.bottom > hr.bottom - 4) lh.scrollTop += r.top - hr.top - hr.height / 2; } }
  if (opening) fitSheet();
}
$('playBtn').addEventListener('click', () => send({ t: 'Play' }));
$('lineBtn').addEventListener('click', () => send({ t: 'Line' }));
$('rewBtn').addEventListener('click', () => send({ t: 'Rewind' }));
$('resetBtn').addEventListener('click', () => send({ t: 'Repeat' }));
$('restartBtn').addEventListener('click', () => send({ t: 'Restart' }));
document.querySelectorAll('.sp').forEach(b => b.addEventListener('click', () => send({ t: 'Speed', x: +b.dataset.s })));
$('mAlg').addEventListener('click', (e) => {                       // a tap on a move: its glyph, or the column cell around a single one
  let t = e.target.closest('.tk');
  if (!t) { const box = e.target.closest('.ag > span'); const inner = box ? box.querySelectorAll('.tk') : []; if (inner.length === 1) t = inner[0]; }
  if (t && t.dataset.cell != null) send({ t: 'SimGoto', cell: +t.dataset.cell });
});
$('slider').addEventListener('input', () => send({ t: 'Seek', k: +$('slider').value }));

/* ---------- free simulator: buttons, colour circles over the 3D cube, colour choice ---------- */
let circles = null, circlesOn = false;                                                // the circles the core asks for (null: none)
const FREE_BTNS = [['freeSolve', 'solve', 'FreeSolve'], ['freeScramble', 'scramble', 'FreeScramble'], ['freeAlgs', 'algs', 'FreeAlgs']];
FREE_BTNS.forEach(([id, , t]) => $(id).addEventListener('click', () => send(t === 'FreeScramble' ? { t, seed: Math.random() } : { t })));
const lumOf = (hex) => { const h = hex.replace('#', ''), v = [0, 2, 4].map(i => parseInt(h.substr(i, 2), 16) / 255); return 0.299 * v[0] + 0.587 * v[1] + 0.114 * v[2]; };
function renderFree(s) {
  const fb = s.freebar;
  FREE_BTNS.forEach(([id, k]) => { $(id).hidden = !!fb && !fb[k]; $(id).disabled = !fb || !!fb.busy; });   // in a case's simulator they show, disabled
  if (fb) {
    
    circlesOn = !!fb.circlesOn; $('freeAlgs').setAttribute('aria-pressed', String(!!fb.algsOn));
  }
  // the starting-state toggle (only the centres <-> the solved cube) sits where the colour-variation button is in a case
  const ff = $('freeFlip'); ff.hidden = !(fb && fb.flip); if (fb && fb.flip) { ff.disabled = !!fb.busy; ff.setAttribute('aria-label', fb.flipLabel); ff.title = fb.flipLabel; }
  circles = s.circles || null; if (!fb) circlesOn = false;
  const ov = $('cvOv'); ov.style.display = (circles && circlesOn) ? 'block' : 'none';
  if (circles) ensureMarkers();
  // the colour row sits under the free simulator's buttons; with nothing selected it keeps its (empty) place
  const pk = $('cvPick'); pk.replaceChildren();
  // (not while a solution is listed: then that space goes to the algorithm)
  pk.hidden = !s.freebar || !!s.showAlg; pk.classList.toggle('idle', !s.pick);
  if (!s.pick) { $('cvOdds').hidden = true; return; }
  colourRow(pk, s.pick.options, s.pick.clear, s.pick.oddsLabel, (c) => send({ t: 'FreeColourPicked', c }), (c) => send({ t: 'OddsOpen', c }));
  renderOdds($('cvOdds'), s.pick.odds);
}
// the colour buttons, most likely first, each with its percentage in an outlined circle under it; the × (no colour) ends the row
function colourRow(host, options, clear, oddsLabel, onColour, onOdds) {
  const col = (cls) => { const d = document.createElement('div'); d.className = 'pkCol'; host.appendChild(d); return d; };
  options.forEach(o => {
    const d = col(), b = document.createElement('button'); b.className = 'btn colbtn'; b.type = 'button'; b.textContent = o.c; b.setAttribute('aria-label', o.label || o.c);
    b.style.background = o.fill; b.style.color = lumOf(o.fill) > 0.55 ? '#000' : '#fff'; if (o.pressed) b.setAttribute('aria-pressed', 'true');
    if (o.ok === false) { b.style.background = 'transparent'; b.style.color = '#fff'; b.style.borderColor = '#fff'; b.style.borderWidth = '1px'; b.setAttribute('aria-disabled', 'true'); }   // not selectable: drawn like its percentage circle
    else b.addEventListener('click', () => onColour(o.c));
    d.appendChild(b);
    const q = document.createElement('button'); q.className = 'btn pctbtn'; q.type = 'button'; q.textContent = o.pct + '%'; q.setAttribute('aria-label', oddsLabel + ' ' + (o.label || o.c));
    q.setAttribute('aria-pressed', String(!!o.open)); q.addEventListener('click', () => onOdds(o.c)); d.appendChild(q);
  });
  const d = col(), b = document.createElement('button'); b.className = 'btn colbtn'; b.type = 'button'; b.textContent = '×'; b.setAttribute('aria-label', clear.label);
  b.style.background = clear.fill; b.style.color = lumOf(clear.fill) > 0.55 ? '#000' : '#fff'; b.addEventListener('click', () => onColour(null)); d.appendChild(b);
  const sp = document.createElement('span'); sp.className = 'pctbtn ghost'; d.appendChild(sp);
}
// the criteria of the open percentage: name · formula = applied · mark · weight, all on one line; vertical scroll only
function renderOdds(host, od) {
  host.replaceChildren(); host.hidden = !od;
  if (!od) return;
  od.rows.forEach((r, i) => {
    const row = document.createElement('div'); row.className = 'oddsRow' + (i >= od.rows.length - 2 ? ' fin' : '');
    [['n', r.name], ['f', r.formula + ' = ' + r.applied], ['v', String(r.note)], ['w', r.w]].forEach(([k, t]) => { const x = document.createElement('span'); x.className = k; x.textContent = t; row.appendChild(x); });
    host.appendChild(row);
  });
}
let markerEls = null; const markerPos = new Map();
function ensureMarkers() {
  if (markerEls) return;
  markerEls = new Map(); const ov = $('cvOv'); ov.replaceChildren();
  circles.forEach(c => {
    const g = el('g', {}, ov), ci = el('circle', { stroke: '#000' }, g), ring = el('circle', { fill: 'none', stroke: '#fff', 'stroke-dasharray': '0.012 0.009' }, g);
    const t = el('text', { 'text-anchor': 'middle', 'font-weight': 700, 'font-family': 'system-ui, -apple-system, Segoe UI, Roboto, sans-serif' }, g);
    markerEls.set(c.key, { g, c: ci, ring, t });
  });
}
const _tv = { a: new THREE.Vector3(), b: new THREE.Vector3(), n: new THREE.Vector3(), q: new THREE.Quaternion() };
function updateMarkers() {                                         // where each circle is on screen (projection of the 3D cube: drawing only)
  const T = three; if (!T || !circles || T.anim || !markerEls) return;
  T.cube.updateWorldMatrix(true, false); T.cube.getWorldQuaternion(_tv.q);
  const cam = T.camera.position; markerPos.clear();
  circles.forEach(cc => {
    const E = markerEls.get(cc.key); if (!E) return;
    _tv.a.set(cc.p[0] + cc.n[0] * 0.4875, cc.p[1] + cc.n[1] * 0.4875, cc.p[2] + cc.n[2] * 0.4875); T.cube.localToWorld(_tv.a);
    _tv.n.set(cc.n[0], cc.n[1], cc.n[2]).applyQuaternion(_tv.q);
    const vis = _tv.n.x * (cam.x - _tv.a.x) + _tv.n.y * (cam.y - _tv.a.y) + _tv.n.z * (cam.z - _tv.a.z) > 0.25;
    E.g.style.display = vis ? '' : 'none'; if (!vis) return;
    const axs = [0, 1, 2].filter(i => cc.n[i] === 0), base = [cc.p[0] + cc.n[0] * 0.4875, cc.p[1] + cc.n[1] * 0.4875, cc.p[2] + cc.n[2] * 0.4875];
    _tv.a.project(T.camera); let rr = 1e9;
    axs.forEach(ax => { const o = base.slice(); o[ax] += 0.3; _tv.b.set(o[0], o[1], o[2]); T.cube.localToWorld(_tv.b); _tv.b.project(T.camera); rr = Math.min(rr, Math.hypot((_tv.b.x - _tv.a.x) / 2, (_tv.b.y - _tv.a.y) / 2)); });
    const x = (_tv.a.x + 1) / 2, y = (1 - _tv.a.y) / 2, r = rr * 1.1, bw = Math.max(0.002, r * 0.09);
    markerPos.set(cc.key, { x, y, r });
    E.c.setAttribute('cx', x); E.c.setAttribute('cy', y); E.c.setAttribute('r', r); E.c.setAttribute('fill', cc.fill); E.c.setAttribute('stroke-width', bw);
    E.t.setAttribute('x', x); E.t.setAttribute('y', y); E.t.setAttribute('dy', '0.355em'); E.t.setAttribute('font-size', r * (cc.txt.length > 1 ? 0.9 : 1.25));
    E.t.setAttribute('fill', cc.c && lumOf(cc.fill) > 0.55 ? '#000' : '#fff'); E.t.textContent = cc.txt;
    E.ring.setAttribute('cx', x); E.ring.setAttribute('cy', y); E.ring.setAttribute('r', r + bw * 1.6); E.ring.setAttribute('stroke-width', bw);
    E.ring.style.display = cc.picked ? '' : 'none';
  });
}
(() => {                                                           // a tap on a circle: the core decides what it does
  let d0 = null; const host = $('cv');
  host.addEventListener('pointerdown', (e) => { d0 = { x: e.clientX, y: e.clientY, t: performance.now() }; });
  host.addEventListener('pointerup', (e) => {
    if (!d0 || !circles || (three && three.anim)) { d0 = null; return; }
    const moved = Math.hypot(e.clientX - d0.x, e.clientY - d0.y), dt = performance.now() - d0.t; d0 = null;
    if (moved > 8 || dt > 500 || (e.target.closest && e.target.closest('.vreset, #cvPick, .oddsBox'))) return;
    const r = host.getBoundingClientRect(), x = (e.clientX - r.left) / r.width, y = (e.clientY - r.top) / r.height;
    let bk = null, bd = 1e9; markerPos.forEach((q, k) => { const d = Math.hypot(q.x - x, q.y - y); if (d < Math.max(q.r * 1.5, 0.02) && d < bd) { bd = d; bk = k; } });
    if (bk) send({ t: 'FreeSticker', key: bk });
  });
})();

document.addEventListener('pointerdown', (e) => {                   // a click outside the cube's box (and its colour row) puts the circles away
  if (circlesOn && !(e.target.closest && e.target.closest('#cv, #cvPick, .oddsBox'))) send({ t: 'FreeOutside' });
}, true);

/* ---------- toast ---------- */
function renderToast(t) { const el2 = $('toast'); if (!t) { el2.hidden = true; return; } el2.replaceChildren(); const s = document.createElement('span'); s.textContent = t; el2.appendChild(s); el2.hidden = false; }

/* ---------- camera and photo (device adapters: video and files; finding the cube and reading it is the core's) ---------- */
let camStream = null;
function fitBox(sheetId, viewId) {
  const sh = $(sheetId); if (sh.hidden) return;
  const body = sh.querySelector('.sbody'), v = $(viewId), cs = getComputedStyle(body);
  const avail = body.clientHeight - parseFloat(cs.paddingTop) - parseFloat(cs.paddingBottom), gap = parseFloat(cs.rowGap) || 0;
  let others = 0; const kids = [...body.children].filter(k => !k.hidden);
  kids.forEach(k => { if (k !== v) others += k.offsetHeight; }); others += gap * (kids.length - 1);
  const wmax = Math.min(body.clientWidth - parseFloat(cs.paddingLeft) - parseFloat(cs.paddingRight), 440);
  v.style.width = Math.max(120, Math.min(wmax, avail - others)) + 'px';
}
function stopCam() { if (camStream) { camStream.getTracks().forEach(t => t.stop()); camStream = null; } $('camVideo').srcObject = null; }
async function startCam() {
  try {
    if (!navigator.mediaDevices || !navigator.mediaDevices.getUserMedia) throw new Error('no camera api');
    camStream = await navigator.mediaDevices.getUserMedia({ video: { facingMode: { ideal: 'environment' }, width: { ideal: 1280 }, height: { ideal: 1280 } }, audio: false });
    const v = $('camVideo'); v.srcObject = camStream; await v.play().catch(() => {});
    if (VM && VM.camera) send({ t: 'CamLive', ok: true }); else stopCam();
  } catch (e) { stopCam(); }
}
let photoSerial = 0;
function usePhoto(rect) {                                           // the 640x640 canvas holds the photo: its pixels go to the core
  const c = $('camPhoto'), px = c.getContext('2d', { willReadFrequently: true }).getImageData(0, 0, 640, 640).data;
  photoSerial++;
  Core.image(px, 640, 640);
  send({ t: 'PhotoImage', rect });
}
$('shutter').addEventListener('click', () => {
  const v = $('camVideo'); if (!camStream || !v.videoWidth) return;
  const s = Math.min(v.videoWidth, v.videoHeight), x = $('camPhoto').getContext('2d', { willReadFrequently: true });
  x.drawImage(v, (v.videoWidth - s) / 2, (v.videoHeight - s) / 2, s, s, 0, 0, 640, 640);
  usePhoto({ ox: 0, oy: 0, w: 1, h: 1 });
});
function loadPhotoFile(f) {
  if (!f) return;
  const img = new Image();
  img.onload = () => {
    const x = $('camPhoto').getContext('2d', { willReadFrequently: true });
    x.fillStyle = '#000'; x.fillRect(0, 0, 640, 640);
    const k = Math.min(640 / img.naturalWidth, 640 / img.naturalHeight), w = img.naturalWidth * k, h = img.naturalHeight * k;
    x.drawImage(img, (640 - w) / 2, (640 - h) / 2, w, h);
    URL.revokeObjectURL(img.src);
    usePhoto({ w: w / 640, h: h / 640, ox: (640 - w) / 1280, oy: (640 - h) / 1280 });
  };
  img.src = URL.createObjectURL(f);
}
['pickFile', 'libFile'].forEach(id => $(id).addEventListener('change', (e) => { const f = e.target.files && e.target.files[0]; e.target.value = ''; loadPhotoFile(f); }));
$('camBtn').addEventListener('click', () => send({ t: 'CamOpen' }));
function renderCamera(c) {
  const sh = $('camSheet');
  $('camBtn').setAttribute('aria-pressed', String(!!(VM && VM.camPressed)));
  if (!c) { if (!sh.hidden) { sh.hidden = true; stopCam(); } return; }
  sh.hidden = false;
  $('camTitle').textContent = c.title;
  $('camVideo').hidden = c.mode !== 'live'; $('camPhoto').hidden = c.mode !== 'align';
  $('shutter').hidden = c.mode !== 'live';
  $('pickLbl').hidden = c.mode === 'live'; $('pickLbl').classList.toggle('main', c.mode === 'pick');
  $('pickTxt').textContent = c.pickLabel;
  $('camNote').textContent = c.note;
  const g = $('camG'); g.replaceChildren();
  c.frames.forEach(f => el('polygon', { points: f.q.map(v => v.join(',')).join(' '), fill: 'none', stroke: 'rgba(255,255,255,.85)', 'stroke-width': 0.005, 'stroke-linejoin': 'round' }, g));
  fitBox('camSheet', 'camView');
}
let resKey = '';
function renderReading(r) {
  const sh = $('resSheet');
  if (!r) { sh.hidden = true; resKey = ''; return; }
  const opening = sh.hidden; sh.hidden = false;
  $('resTitle').textContent = r.title;
  const key = photoSerial + '|' + JSON.stringify(r.crop);
  if (key !== resKey) {                                              // the photo (or its square crop) under the circles
    resKey = key;
    const x = $('resPhoto').getContext('2d'); x.fillStyle = '#000'; x.fillRect(0, 0, 640, 640);
    if (r.crop) x.drawImage($('camPhoto'), r.crop[0] * 640, r.crop[1] * 640, r.crop[2] * 640, r.crop[2] * 640, 0, 0, 640, 640);
    else x.drawImage($('camPhoto'), 0, 0);
  }
  const ov0 = $('resOv'); ov0.replaceChildren();
  const ph = r.phase, tr = 'opacity .6s ease', bw = r.bw, rad = r.rad;
  let fr = null;
  if (r.frames) {
    fr = el('g', { style: 'opacity:' + (ph === 'frames' ? 1 : 0) + ';transition:' + tr }, ov0);
    r.frames.forEach(q => el('polygon', { points: q.map(v => v.join(',')).join(' '), fill: 'none', stroke: 'rgba(255,255,255,.9)', 'stroke-width': 0.007, 'stroke-linejoin': 'round' }, fr));
  }
  const ov = el('g', { style: 'opacity:' + (ph === 'frames' ? 0 : 1) + ';transition:' + tr }, ov0);
  if (ph === 'fade' && fr) { ov.style.opacity = 0; fr.style.opacity = 1; requestAnimationFrame(() => requestAnimationFrame(() => { ov.style.opacity = 1; fr.style.opacity = 0; })); }
  r.markers.forEach(m => {
    const [cx, cy] = m.p;
    el('circle', { cx, cy, r: rad, fill: m.fill, stroke: '#000', 'stroke-width': bw }, ov);
    if (m.picked) el('circle', { cx, cy, r: rad + 0.006, fill: 'none', stroke: '#fff', 'stroke-width': 0.004, 'stroke-dasharray': '0.008 0.006' }, ov);
    const t = el('text', { x: cx, y: cy, dy: '0.355em', 'text-anchor': 'middle', 'font-size': rad * (m.txt.length > 1 ? 0.9 : 1.25), 'font-weight': 700, 'font-family': 'system-ui, -apple-system, Segoe UI, Roboto, sans-serif', fill: (m.known && lumOf(m.fill) > 0.55) ? '#000' : '#fff' }, ov);
    t.textContent = m.txt;
  });

  const algs = $('resAlgs'), msg = $('resMsg');
  algs.replaceChildren(); algs.classList.toggle('list', !!r.rows);
  msg.hidden = !r.msg; msg.textContent = r.msg || '';
  if (r.colours) {
    const row = document.createElement('div'); row.className = 'pkRow'; algs.appendChild(row);
    colourRow(row, r.colours, { fill: r.clearFill, label: r.clearLabel }, r.oddsLabel, (c) => send({ t: 'ReadingColour', c: c === null ? '' : c }), (c) => send({ t: 'OddsOpen', c }));
    if (r.odds) { const ob = document.createElement('div'); ob.className = 'oddsBox'; algs.appendChild(ob); renderOdds(ob, r.odds); }
  }
  if (r.freeBtn) {
    const b = document.createElement('button'); b.className = 'btn primaryBtn freeSim'; b.type = 'button'; b.textContent = r.freeBtn;
    b.addEventListener('click', () => send({ t: 'ReadingToSimulator' }));
    algs.appendChild(b);
  }
  const title = (txt) => { if (!txt) return; const t = document.createElement('div'); t.className = 'solTitle grpTitle'; t.textContent = txt; algs.appendChild(t); };
  if (r.rows) title(r.groupTitle);
  (r.rows || []).forEach(m => {
    const row = document.createElement('div'); row.className = 'resRow';
    const bs = document.createElement('div'); bs.className = 'resBtns';
    m.btns.forEach(x => {
      const b = document.createElement('button'); b.className = 'btn'; b.type = 'button'; b.textContent = x.name; b.setAttribute('aria-pressed', String(x.pressed)); if (x.cross) b.classList.add('xalt');
      b.addEventListener('click', () => send({ t: 'ReadingChoose', i: m.i, k: x.k }));
      bs.appendChild(b);
    });
    const fig = document.createElement('div'); fig.className = 'resFig'; fig.setAttribute('aria-label', m.aria);
    fig.appendChild(figureSVG(m.fig));
    const open = () => send({ t: 'ReadingOpen', i: m.i, step: m.step });
    fig.addEventListener('click', open);
    row.append(bs, fig);
    const turn = (txt) => { if (!txt) return; const t = document.createElement('div'); t.className = 'resTurn'; t.textContent = txt; algs.appendChild(t); };
    title(m.title); turn(m.before); algs.appendChild(row); turn(m.after);       // the look, and the turns around its algorithm
  });
  fitBox('resSheet', 'resView');
}
$('resOv').addEventListener('click', (e) => {                     // where the tap fell on the picture; the core picks the marker
  const r = e.currentTarget.getBoundingClientRect();
  send({ t: 'ReadingTap', x: (e.clientX - r.left) / r.width, y: (e.clientY - r.top) / r.height });
});
window.addEventListener('resize', () => { fitBox('camSheet', 'camView'); fitBox('resSheet', 'resView'); });
function scrollCard(stage, i) {
  const pane = $('pane-' + stage), p = (plates.get(stage + '/' + i) || [])[0]; if (!pane || !p) return;
  const card = p.closest('.card'); pane.scrollTop = Math.max(0, card.offsetTop - 8);
  card.classList.add('flash'); setTimeout(() => card.classList.remove('flash'), 2200);
}

/* ---------- render + effects ---------- */
function render(vm) {
  if (vm.texts) {
    TX = vm.texts;
    document.querySelectorAll('[data-tx]').forEach(e => { e.textContent = tx(e.dataset.tx); });
    document.querySelectorAll('[data-tx-aria]').forEach(e => e.setAttribute('aria-label', tx(e.dataset.txAria)));
  }
  VM = vm;
  renderTabs(vm);
  if (vm.lists && vm.lists.rev !== listRev) { listRev = vm.lists.rev; renderLists(vm.lists); }
  (vm.cards || []).forEach(c => { (plates.get(c.stage + '/' + c.i) || []).forEach(p => setFigure(p, c.fig)); });
  renderSettings(vm.settings);
  renderSim(vm.sim);
  renderCamera(vm.camera);
  renderReading(vm.reading);
  renderToast(vm.toast);
}
function runEffects(list) {
  list.forEach(e => {
    switch (e.e) {
      case 'Animate': if (three) { if (three.arrowTurn) three.waiting = { id: e.id, tok: e.tok, q: e.q, arrow: e.arrow, ms: e.ms }; else animateMove(e.id, e.tok, e.q, e.arrow, e.ms); } else setTimeout(() => send({ t: 'AnimDone', id: e.id }), 0); break;
      case 'AbortAnim': if (three) { three.waiting = null; if (three.anim) three.anim = null; } break;
      case 'Timer': setTimeout(() => send({ t: 'TimerDone', id: e.id }), e.ms); break;
      case 'Reveal': if (three && three.pending && three.pending.length) { three.revealed = true; three.fade = { t0: performance.now(), dur: e.ms, items: three.pending }; } break;
      case 'ResetView': if (three) { three.view.quaternion.identity(); if (three.rot) three.rot.px = three.rot.py = three.rot.vx = three.rot.vy = 0; } break;
      case 'CameraStart': startCam(); break;
      case 'CameraStop': stopCam(); break;
      case 'ScrollCard': requestAnimationFrame(() => scrollCard(e.stage, e.i)); break;
      case 'Save': savePref(e.key, e.value); break;
    }
  });
}

/* ---------- preferences: kept in the browser (localStorage) ---------- */
const PREF_KEYS = ['cubo-conjunto', 'cubo-tab', 'cubo-speed', 'cubo-principais', 'cubo-semgiros', 'cubo-m208', 'cubo-2mov'];
const prefs = {};                        // the values as last saved
let localOk = false;
function localGet(k) { try { return localStorage.getItem(k); } catch (e) { return null; } }
function savePref(k, v) {
  prefs[k] = v;
  try { localStorage.setItem(k, v); } catch (e) {}
}
function restoreMsg(get) {
  const sp = parseFloat(get('cubo-speed')), mn = get('cubo-principais');
  return { t: 'Restore', method: get('cubo-conjunto'), tab: get('cubo-tab'), speed: isNaN(sp) ? null : sp, main: mn == null ? null : mn === '1' };
}
/* ---------- keep the page upright when the phone is turned ---------- */
function lockUpright() {
  const app = $('app');
  try { if (screen.orientation && screen.orientation.lock) screen.orientation.lock('portrait').catch(() => {}); } catch (e) {}
  const landscape = window.innerWidth > window.innerHeight && window.innerHeight < 700 && ('ontouchstart' in window || navigator.maxTouchPoints > 0);
  const angle = (screen.orientation && typeof screen.orientation.angle === 'number') ? screen.orientation.angle : (window.orientation || 0);
  if (landscape && angle) { const rot = -angle; app.classList.add('rot'); app.style.transform = rot === -90 || rot === 270 ? 'translateY(100vh) rotate(-90deg)' : (rot === -270 || rot === 90 ? 'translateX(100vw) rotate(90deg)' : 'rotate(180deg) translate(-100vw,-100vh)'); window.__rot = rot; }
  else { app.classList.remove('rot'); app.style.transform = ''; window.__rot = 0; }
  fitSheet();
}
window.addEventListener('resize', lockUpright);
window.addEventListener('orientationchange', lockUpright);

(async () => {
  const r = await Core.start();
  if (r.error) { document.body.textContent = 'core: ' + r.error; return; }
  render(r.vm); runEffects(r.effects || []);
  try { localStorage.setItem('cubo-teste', '1'); localOk = localStorage.getItem('cubo-teste') === '1'; } catch (e) { localOk = false; }
  PREF_KEYS.forEach(k => { const v = localGet(k); if (v !== null) prefs[k] = v; });
  send(restoreMsg(k => prefs[k] ?? null));
  if (prefs['cubo-semgiros'] === '1') send({ t: 'RestoreNoRot', on: true });
  if (prefs['cubo-2mov'] === '1') send({ t: 'RestoreTwoMoves', on: true });
  if (prefs['cubo-m208'] === '1') send({ t: 'RestoreOld', on: true });
  send({ t: 'StorageKind', kind: localOk ? 'local' : 'nenhum' });
  lockUpright();
  window.__send = send; window.__vm = () => VM;
})();
