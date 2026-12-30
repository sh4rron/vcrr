// VCRR launcher window. Talks to the Rust side through Tauri's invoke and events; every word on
// screen comes from i18n/*.js.
'use strict';

const T = window.__TAURI__;
const invoke = (cmd, args) => T.core.invoke(cmd, args);
const listen = (ev, fn) => T.event.listen(ev, e => fn(e.payload));
const $ = id => document.getElementById(id);
const $$ = sel => Array.from(document.querySelectorAll(sel));

const LANGS = [
  ['en', 'English'], ['id', 'Bahasa Indonesia'], ['es', 'Español'], ['pt-BR', 'Português (Brasil)'],
  ['de', 'Deutsch'], ['fr', 'Français'], ['ru', 'Русский'], ['zh-CN', '简体中文'], ['ja', '日本語'],
];

const S = {
  init: null, settings: null, options: null, game: null, checks: [], libs: null, heap: null,
  prepared: null, running: false, preparing: false, updating: false, step: 'welcome', page: 'home', update: null,
  prepFrom: 'setup', lastPrep: null,
};

// ---------- words ----------
let lang = 'en';
function pickLang(code) {
  // The player's pick; with none ("" or "auto") Windows' languages in order, the first the
  // launcher has, else English.
  if (code && code !== 'auto') return STRINGS[code] ? code : 'en';
  return systemLang(navigator.languages && navigator.languages.length ? navigator.languages : [navigator.language || 'en'], Object.keys(STRINGS));
}
/** The first of `wanted` (BCP 47 tags, best first) that `have` holds, exactly or by its base. */
function systemLang(wanted, have) {
  for (const w of wanted) {
    if (have.includes(w)) return w;
    const base = w.split('-')[0].toLowerCase();
    const hit = have.find(k => k.split('-')[0].toLowerCase() === base);
    if (hit) return hit;
  }
  return 'en';
}
function t(key, ...vals) {
  let s = (STRINGS[lang] && STRINGS[lang][key]) ?? STRINGS.en[key] ?? key;
  vals.forEach((v, i) => { s = s.split(`{${i}}`).join(v); });
  return s;
}
function applyWords() {
  document.documentElement.lang = lang;
  $$('[data-i]').forEach(el => { el.textContent = t(el.dataset.i); });
  $$('[data-ph]').forEach(el => { el.placeholder = t(el.dataset.ph); });
}

// ---------- theme ----------
const dark = matchMedia('(prefers-color-scheme: dark)');
function applyTheme() {
  const pick = (S.settings && S.settings.theme) || 'dark';
  const on = pick === 'dark' || (pick === 'system' && dark.matches);
  document.documentElement.classList.toggle('dark', on);
}
dark.addEventListener('change', applyTheme);

// ---------- small helpers ----------
let toastTimer;
function toast(text) {
  const el = $('toast');
  el.textContent = text;
  el.classList.add('on');
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => el.classList.remove('on'), 2600);
}
function el(tag, cls, html) {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (html !== undefined) e.innerHTML = html;
  return e;
}
function esc(s) {
  return String(s ?? '').replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
}
function icon(name, cls = 'ic') { return `<svg class="${cls}"><use href="#${name}"/></svg>`; }
function mins(s) { return s >= 60 ? t('min', Math.round(s / 60)) : t('sec', Math.max(1, Math.round(s))); }
async function saveSettings(patch) {
  S.settings = await invoke('save_settings', { settings: { ...S.settings, ...patch } });
  return S.settings;
}
function errText(e) {
  const key = 'error.' + e;
  return STRINGS.en[key] ? t(key) : String(e);
}

// ---------- sheet ----------
function sheet({ tone = 'warn', icon: ic = 'i-warn', title, sub, steps = [], extra = '', details = '', actions = [] }) {
  $('sheet-tile').className = 'sheet-tile ' + tone;
  $('sheet-tile').innerHTML = icon(ic);
  $('sheet-t').textContent = title;
  $('sheet-s').textContent = sub || '';
  $('sheet-steps').innerHTML = steps.map(s => `<li>${esc(s)}</li>`).join('');
  $('sheet-extra').innerHTML = extra;
  $('sheet-det').classList.toggle('hidden', !details);
  $('sheet-det').open = false;
  $('sheet-pre').textContent = details;
  const box = $('sheet-actions');
  box.innerHTML = '';
  (actions.length ? actions : [{ label: t('ok'), primary: true }]).forEach(a => {
    const b = el('button', 'btn' + (a.primary ? ' primary' : '') + (a.plain ? ' plain' : '') + (a.danger ? ' danger' : ''));
    b.textContent = a.label;
    b.onclick = async () => { if (!a.keep) closeSheet(); if (a.run) await a.run(b); };
    box.append(b);
  });
  $('scrim').classList.add('on');
  $('scrim').setAttribute('aria-hidden', 'false');
  setTimeout(() => box.lastChild && box.lastChild.focus(), 50);
}
function closeSheet() {
  $('scrim').classList.remove('on');
  $('scrim').setAttribute('aria-hidden', 'true');
}
$('scrim').addEventListener('click', e => { if (e.target.id === 'scrim') closeSheet(); });
document.addEventListener('keydown', e => { if (e.key === 'Escape') closeSheet(); });

// ---------- window controls ----------
$('tb-min').onclick = () => T.window.getCurrentWindow().minimize();
$('tb-max').onclick = () => T.window.getCurrentWindow().toggleMaximize();
$('tb-close').onclick = () => T.window.getCurrentWindow().close();

// ---------- setup flow ----------
const STEPS = ['welcome', 'folder', 'parts', 'preset', 'prepare'];
function mode(m) { $('app').dataset.mode = m; }
function go(step) {
  S.step = step;
  mode('setup');
  $$('.step').forEach(s => s.classList.toggle('on', s.id === 'st-' + step));
  const i = STEPS.indexOf(step);
  $('steps').classList.toggle('off', i <= 0);
  $$('#steps i').forEach((d, n) => { d.className = n + 1 === i ? 'on' : (n + 1 < i ? 'done' : ''); });
  if (step === 'folder') showFolder();
  if (step === 'parts') showParts();
  if (step === 'preset') showPresets();
  if (step === 'prepare') { S.prepFrom = 'setup'; $('prep-step').classList.remove('hidden'); showPrepare(); }
}
$$('[data-go]').forEach(b => b.addEventListener('click', () => go(b.dataset.go)));

// Step 1: the game folder.
function showFolder() {
  const g = S.game;
  const tile = $('folder-tile'), badge = $('folder-badge');
  $('folder-next').disabled = !(g && g.exe);
  if (!g) {
    tile.className = 'tile';
    $('folder-title').textContent = t('f.none');
    $('folder-path').textContent = t('f.none.d');
    badge.classList.add('hidden');
    $('folder-note').textContent = t('f.n');
    return;
  }
  const tone = { supported: 'ok', untested: 'accent', incomplete: 'warn', missing: 'bad' }[g.status];
  tile.className = 'tile ' + tone;
  tile.innerHTML = icon(g.status === 'missing' ? 'i-folder' : (tone === 'warn' ? 'i-warn' : 'i-check'));
  $('folder-title').textContent = t('f.' + g.status);
  $('folder-path').textContent = g.dir;
  badge.className = 'badge ' + tone;
  badge.textContent = g.build || t('f.' + g.status + '.p');
  $('folder-note').textContent = t(g.status === 'missing' ? 'f.n.missing' : g.status === 'incomplete' ? 'f.n.incomplete' : 'f.n');
}
async function checkFolder(dir) {
  $('folder-bar').classList.remove('hidden');
  $('folder-title').textContent = t('f.checking');
  $('folder-path').textContent = dir || '';
  try {
    S.game = await invoke('check_game', { dir });
    S.options = (await invoke('init')).options;
  } catch (e) { toast(errText(e)); }
  $('folder-bar').classList.add('hidden');
  showFolder();
}
$('folder-pick').onclick = async () => {
  const dir = await invoke('pick_folder');
  if (dir) checkFolder(dir);
};
$('folder-next').onclick = () => go('parts');

// Step 2: the libraries beside vcrr.exe and NVIDIA's shader heap.
function partRow({ id, tone, title, sub, action }) {
  const r = el('div', 'row part');
  r.id = 'part-' + id;
  r.innerHTML = `<div class="tile ${tone}">${icon(tone === 'ok' ? 'i-check' : tone === 'bad' ? 'i-warn' : id === 'heap' ? 'i-lock' : 'i-down')}</div>
    <div class="grow"><b>${esc(title)}</b><span class="sub">${esc(sub)}</span></div>`;
  if (action) {
    const b = el('button', 'btn small' + (action.primary ? ' primary' : ''));
    b.textContent = action.label;
    b.onclick = () => action.run(b);
    r.append(b);
  } else if (tone === 'ok') {
    r.append(Object.assign(el('span', 'badge ok'), { textContent: t('c.ready') }));
  }
  return r;
}
function libTone(name) {
  const s = S.libs && S.libs.sets.find(x => x.name === name);
  return s && s.missing.length === 0;
}
async function showParts() {
  const hw = S.init.hw;
  const list = $('parts-list');
  if (!S.heap && hw.nvidia) {
    S.heap = 'checking';
    invoke('heap_status').then(h => { S.heap = h; showParts(); }).catch(() => { S.heap = 'unknown'; showParts(); });
  }
  const anyMissing = S.libs.sets.some(s => s.missing.length && (s.name !== 'streamline' || hw.nvidia));
  const fetch = anyMissing && S.libs.can_fetch ? { label: t('c.get'), primary: true, run: fetchLibs } : null;
  const rows = [];
  if (!S.init.vcrr_found) rows.push({ id: 'vcrr', tone: 'bad', title: t('c.vcrr'), sub: t('c.vcrr.d') });
  const dlss = libTone('dlss');
  const needsDlss = hw.nvidia && !hw.gtx;
  rows.push({ id: 'dlss', tone: dlss ? 'ok' : (needsDlss ? 'bad' : 'warn'), title: t('c.dlss'), sub: dlss ? t('c.dlss.ok') : t('c.dlss.miss'), action: dlss ? null : fetch });
  if (needsDlss) {
    const sl = libTone('streamline');
    rows.push({ id: 'streamline', tone: sl ? 'ok' : 'warn', title: t('c.sl'), sub: sl ? t('c.sl.ok') : t('c.sl.miss'), action: sl ? null : (dlss ? fetch : null) });
  }
  const fsr = libTone('fsr');
  rows.push({ id: 'fsr', tone: fsr ? 'ok' : (hw.nvidia ? 'warn' : 'bad'), title: t('c.fsr'), sub: fsr ? t('c.fsr.ok') : t('c.fsr.miss'), action: fsr || (!dlss || (hw.nvidia && !libTone('streamline'))) ? null : fetch });
  if (hw.nvidia) {
    const h = S.heap;
    if (h === 'set') rows.push({ id: 'heap', tone: 'ok', title: t('c.heap'), sub: t('c.heap.ok') });
    else if (h === 'needed') rows.push({ id: 'heap', tone: 'warn', title: t('c.heap'), sub: t('c.heap.need'), action: { label: t('c.heap.b'), primary: true, run: explainHeap } });
    else if (h === 'checking') rows.push({ id: 'heap', tone: '', title: t('c.heap'), sub: t('c.heap.checking') });
  }
  list.innerHTML = '';
  rows.forEach(r => list.append(partRow(r)));
  if (!S.libs.can_fetch && anyMissing) list.append(Object.assign(el('div', 'row'), { innerHTML: `<span class="sub">${esc(t('c.nofetch'))}</span>` }));
}
async function fetchLibs(btn) {
  if (btn) btn.disabled = true;
  $('libs-bar').classList.remove('hidden');
  $('libs-line').classList.remove('hidden');
  $('libs-line').textContent = t('c.getting');
  try { await invoke('fetch_libs'); } catch (e) { toast(errText(e)); $('libs-bar').classList.add('hidden'); }
}
listen('libs', p => {
  if (p.state === 'line') { $('libs-line').textContent = p.line; return; }
  S.libs = p.libs;
  $('libs-bar').classList.add('hidden');
  $('libs-line').classList.add('hidden');
  const ok = S.libs.sets.every(s => !s.missing.length || (s.name === 'streamline' && !S.init.hw.nvidia));
  if (ok) toast(t('c.got'));
  else sheet({ tone: 'bad', title: t('c.getfail'), sub: t('c.getfail.s'), details: p.details });
  if (S.step === 'parts' && $('app').dataset.mode === 'setup') showParts();
  refreshChecks();
});

// The shader heap: what Windows' administrator prompt is for, before it shows.
function explainHeap() {
  sheet({
    tone: 'accent', icon: 'i-lock', title: t('heap.t'), sub: t('heap.s'),
    steps: [t('heap.1'), t('heap.who'), t('heap.2'), t('heap.3')],
    extra: `<div class="callout">${icon('i-help')}<span>${esc(t('heap.note'))}</span></div>`,
    actions: [{ label: t('later'), plain: true }, { label: t('heap.go'), primary: true, run: setHeap }],
  });
}
async function setHeap() {
  toast(t('heap.asking'));
  try {
    const r = await invoke('heap_fix');
    S.heap = r.heap;
    const o = r.outcome;
    if (o.state === 'declined') {
      sheet({ tone: 'warn', icon: 'i-lock', title: t('heap.no.t'), sub: t('heap.no.s'),
        actions: [{ label: t('later'), plain: true }, { label: t('heap.again'), primary: true, run: setHeap }] });
    } else if (r.heap === 'set') {
      toast(t('heap.done'));
    } else {
      sheet({ tone: 'bad', title: t('heap.fail.t'), sub: t('heap.fail.s'), steps: [t('heap.fail.1')],
        details: o.error || ('exit code ' + o.code) });
    }
  } catch (e) { toast(errText(e)); }
  if ($('app').dataset.mode === 'setup') showParts();
  refreshChecks();
}
$('parts-next').onclick = () => go('preset');

// Step 3: the settings for this PC: the graphics level, the output size, the upscaler's mode and
// frame generation, each picked apart, all filled in for this PC (★) to start from.
// The console each level is like, named beside it everywhere (Low goes under all of them).
const LEVELS = { gtx: 'Low-End', low: '', 'series-s': 'Series S', 'series-x': 'Series X', 'ps5-pro': 'PS5 Pro' };
const levelName = id => t('p.' + id) + (LEVELS[id] ? ` (${LEVELS[id]})` : '');
const MODES = ['performance', 'balanced', 'quality'];
const star = (label, best) => label + (best ? ' ★' : '');
// A size by its lines, as games name it; the wide ones with their shape.
const SIZES = { '1280x720': '720p', '1664x936': '936p', '1920x1080': '1080p', '1920x1200': '1200p', '2560x1440': '1440p', '2560x1600': '1600p',
  '3440x1440': '1440p 21:9', '3840x1200': '1200p 32:10', '5120x1440': '1440p 32:9', '3840x2160': '4K' };
const pixels = r => r.replace('x', ' × ');
const sizeName = r => SIZES[r] || pixels(r);
const upscalerName = () => {
  const hw = S.init.hw;
  const up = (S.init.title && S.init.title.upscaler || '').toLowerCase();
  if (up === 'fsr') return 'FSR';
  if (up === 'xess') return 'XeSS';
  if (!hw.nvidia || hw.gtx || (S.settings && S.settings.preset === 'gtx')) return 'FSR';
  return 'DLSS';
};
// The mode the game starts with, '' where it is not one of the three.
function modeNow() {
  const m = S.settings.pending_mode || (S.init.title && S.init.title.upscaler_mode) || '';
  return MODES.includes(m) ? m : '';
}
// DLSS with Ray Reconstruction or without: as picked, else as the preset comes on this card.
const rrFor = id => S.settings.ray_reconstruction ? S.settings.ray_reconstruction === 'on' : S.init.rr_presets.includes(id);
// What the game starts with, null where its settings do not say (another upscaler, or its own choice).
function rrNow() {
  if (!S.init.title) return rrFor(S.settings.preset);
  const rr = (S.init.title.ray_reconstruction || '').trim().toLowerCase();
  if (rr === 'on' || rr === 'force on') return true;
  if (rr === 'off') return false;
  return { 'dlss-rr': true, dlss: false }[S.init.title.upscaler] ?? null;
}
const rrSeg = (box, best, now, onPick) => seg(box, [[true, star(t('q.on'), best)], [false, star(t('q.rr.off'), !best)]], now, onPick);
function firstPick() {
  const best = S.init.recommended;
  const pick = { ...best };
  // The setup run again: what is picked already, not the first advice.
  if (S.settings.wizard_done && S.settings.preset) {
    pick.preset = S.settings.preset;
    if (S.init.sizes.includes((S.options || {}).resolution)) pick.resolution = S.options.resolution;
    pick.mode = modeNow() || best.mode;
    const rr = rrNow();
    if (rr !== null && (S.settings.ray_reconstruction || rr !== rrFor(pick.preset))) pick.rr = rr;
    const fg = S.init.title && S.init.title.frame_generation;
    if (fg) pick.framegen = fg !== 'off' && fg !== 'default';
  }
  return pick;
}
function showPresets() {
  const hw = S.init.hw, best = S.init.recommended;
  const pick = S.pick = S.pick || firstPick();
  const chips = $('hw-chips');
  chips.innerHTML = '';
  const chip = (ic, text) => chips.append(Object.assign(el('span', 'chip'), { innerHTML: icon(ic) + text }));
  if (hw.gpu) chip('i-cpu', `<b>${esc(hw.gpu)}</b>`);
  if (hw.vram_gb) chip('i-gauge', t('p.vram', `<b>${Math.round(hw.vram_gb)} GB</b>`));
  chip('i-sparkles', t('p.ram', `<b>${Math.round(hw.ram_gb)} GB</b>`));
  if (hw.laptop) chip('i-laptop', `<b>${esc(t('hw.laptop'))}</b>`);
  if (hw.display) chip('i-monitor', `<b>${hw.display.join(' × ')}</b>`);
  const box = $('preset-cards');
  box.innerHTML = '';
  const set = (key, value) => { pick[key] = value; showPresets(); };
  S.init.presets.forEach(p => {
    const b = el('button', 'preset' + (p.id === pick.preset ? ' on' : ''));
    b.innerHTML = `<span class="tick">${icon('i-check')}</span>
      <span class="name">${esc(star(levelName(p.id), p.id === best.preset))}</span>
      <span class="spec">${esc(t('p.' + p.id + '.d'))}</span>`;
    b.onclick = () => set('preset', p.id);
    box.append(b);
  });
  seg($('w-res'), S.init.sizes.map(r => [r, star(sizeName(r), r === best.resolution)]), pick.resolution, r => set('resolution', r));
  $('w-mode-l').textContent = upscalerName();
  seg($('w-mode'), MODES.map(m => [m, star(t('mode.' + m), m === best.mode)]), pick.mode, m => set('mode', m));
  // Until it is picked it follows the level. GTX cards have no DLSS Ray Reconstruction.
  $('w-rr-row').classList.toggle('hidden', !hw.nvidia || !!hw.gtx);
  const comes = S.init.rr_presets.includes(pick.preset);
  rrSeg($('w-rr'), comes, pick.rr ?? comes, on => set('rr', on));
  seg($('w-fg'), [[false, star(t('q.off'), !best.framegen)], [true, star('2x', best.framegen)]], pick.framegen, on => set('framegen', on));
  $('w-fg-d').textContent = t(hw.framegen ? 'p.fg.d' : 'q.fg.fsr.d');
}
// Picks the level alone, or with everything else given; what the game starts with is read again.
async function applyPreset(pick) {
  S.settings = await invoke('apply_preset', pick);
  const fresh = await invoke('init');
  S.options = fresh.options;
  S.init.title = fresh.title;
}
const rrWord = on => on == null ? '' : on ? 'on' : 'off';
const wholePick = p => ({ id: p.preset, resolution: p.resolution, mode: p.mode, framegen: p.framegen, rr: rrWord(p.rr) });
$('preset-next').onclick = async () => {
  try { await applyPreset(wholePick(S.pick || firstPick())); } catch (e) { toast(errText(e)); return; }
  go('prepare');
};

// Step 4 (and later): graphics preparation.
function ring(fraction, text) {
  const r = $('ring');
  r.classList.toggle('indet', fraction == null);
  r.classList.toggle('done', fraction === 1);
  $('ring-arc').style.strokeDashoffset = fraction == null ? '' : String(326.7 * (1 - fraction));
  $('ring-in').innerHTML = text;
}
function showPrepare() {
  const p = S.prepared;
  $('prep-stop').classList.add('hidden');
  $('prep-start').classList.remove('hidden');
  $('prep-later').classList.remove('hidden');
  $('prep-later').textContent = t(S.prepFrom === 'setup' ? 'g.later' : 'back');
  if (S.preparing) return;
  if (p && p.state === 'ready') {
    ring(1, icon('i-check', 'ic xl'));
    $('prep-title').textContent = t('g.ready');
    $('prep-sub').textContent = t('g.ready.s');
    $('prep-note').textContent = '';
    $('prep-start').textContent = t('cont');
    $('prep-later').classList.add('hidden');
  } else {
    ring(0, icon('i-sparkles', 'ic xl'));
    $('prep-title').textContent = t(p && p.state === 'interrupted' ? 'g.stopped' : 'g.t');
    $('prep-sub').textContent = t(p && p.state === 'interrupted' ? 'g.stopped.s' : 'g.s');
    $('prep-note').textContent = t('g.n');
    $('prep-start').textContent = t(p && p.state === 'interrupted' ? 'g.again' : 'g.start');
  }
}
async function startPrepare() {
  try { await invoke('prepare_start'); } catch (e) { return showError(e); }
  S.preparing = true;
  $('prep-start').classList.add('hidden');
  $('prep-later').classList.add('hidden');
  $('prep-stop').classList.remove('hidden');
  $('prep-title').textContent = t('g.starting');
  $('prep-sub').textContent = t('g.keep');
  $('prep-note').textContent = '';
  ring(null, '');
  renderHome();
}
$('prep-start').onclick = async () => {
  if (S.prepared && S.prepared.state === 'ready') return finishSetup();
  startPrepare();
};
$('prep-stop').onclick = () => invoke('prepare_stop');
$('prep-later').onclick = () => { if (S.prepFrom === 'setup') finishSetup(); else showMain('home'); };
listen('prepare', p => {
  if (p.state === 'progress') {
    const pr = p.progress;
    S.lastPrep = pr;
    if (!S.preparing) return;
    const f = pr.fraction;
    ring(f == null ? null : f, f == null ? '' : Math.round(f * 100) + '%');
    $('prep-title').textContent = t('g.' + pr.phase);
    const num = x => x.toLocaleString(lang);
    const count = pr.pipelines ? t('g.count', (pr.left == null ? '' : num(pr.pipelines - pr.left) + ' / ') + num(pr.pipelines)) + ' · ' : '';
    $('prep-sub').textContent = count + t('g.elapsed', mins(pr.elapsed_s));
    renderHome();
    return;
  }
  S.preparing = false;
  S.prepared = p.prepared;
  $('prep-stop').classList.add('hidden');
  if (p.state === 'done') {
    ring(1, icon('i-check', 'ic xl'));
    $('prep-title').textContent = t('g.done');
    $('prep-sub').textContent = t(p.first ? 'g.done.first' : 'g.done.s');
    $('prep-start').textContent = t(S.prepFrom === 'setup' ? 'cont' : 'play');
    $('prep-start').classList.remove('hidden');
    $('prep-start').onclick = () => { $('prep-start').onclick = null; rebindPrepStart(); if (S.prepFrom === 'setup') finishSetup(); else { showMain('home'); doPlay(); } };
  } else {
    showPrepare();
    if (p.error) showError(p.error, p.details); else toast(t('g.paused'));
  }
  renderHome();
});
function rebindPrepStart() {
  $('prep-start').onclick = async () => {
    if (S.prepared && S.prepared.state === 'ready') return finishSetup();
    startPrepare();
  };
}
async function finishSetup() {
  await saveSettings({ wizard_done: true });
  showMain('home');
}

// ---------- the launcher ----------
function showMain(page) {
  mode('main');
  nav(page || S.page);
  renderHome();
  refreshChecks();
}
function nav(page) {
  S.page = page;
  $$('.nav-item').forEach(n => n.classList.toggle('on', n.dataset.page === page));
  $$('.page').forEach(p => p.classList.toggle('on', p.id === 'pg-' + page));
  $('content').scrollTop = 0;
  if (page === 'settings') renderSettings();
  if (page === 'saves') { renderSaves(); renderImports(); }
  if (page === 'help') renderHelp();
  if (page === 'checks') renderChecks();
  if (page === 'news') renderNews();
  if (window.Community) Community.show(page === 'community');
}
$$('.nav-item').forEach(n => n.addEventListener('click', () => nav(n.dataset.page)));
$$('[data-page-go]').forEach(n => n.addEventListener('click', () => nav(n.dataset.pageGo)));

function presetName() {
  const p = S.init.presets.find(x => x.id === S.settings.preset);
  return p ? levelName(p.id) : t('p.none');
}
function renderHome() {
  if (!S.init) return;
  renderQuick();
  const p = S.prepared || { state: 'needed', reason: 'first' };
  const ready = p.state === 'ready';
  const btn = $('play'), status = $('play-status'), bar = $('home-bar');
  btn.classList.remove('running');
  btn.disabled = false;
  bar.classList.add('hidden');
  if (S.running) {
    $('hero-eyebrow').textContent = t('h.running');
    $('hero-title').textContent = t('h.t');
    $('hero-sub').textContent = t('h.running.s');
    btn.classList.add('running');
    btn.disabled = true;
    $('play-t').textContent = t('playing');
    status.innerHTML = '';
  } else if (S.preparing) {
    const pr = S.lastPrep;
    $('hero-eyebrow').textContent = t('h.preparing');
    $('hero-title').textContent = t('h.t');
    $('hero-sub').textContent = t('g.keep');
    $('play-t').textContent = t('h.open.prep');
    status.innerHTML = pr ? esc(t('g.' + pr.phase) + ' · ' + mins(pr.elapsed_s)) : '';
    bar.classList.remove('hidden');
    bar.firstElementChild.className = pr && pr.fraction != null ? '' : 'indet';
    bar.firstElementChild.style.width = pr && pr.fraction != null ? Math.round(pr.fraction * 100) + '%' : '';
  } else if (ready) {
    $('hero-eyebrow').textContent = t('h.ready');
    $('hero-title').textContent = t('h.t');
    $('hero-sub').textContent = t('h.s', presetName());
    $('play-t').textContent = t('play');
    status.innerHTML = `<span class="dot ok"></span>${esc(t('h.gfx.ok'))}`;
  } else {
    const reason = p.state === 'interrupted' ? 'cont' : p.reason;
    $('hero-eyebrow').textContent = t('h.first');
    $('hero-title').textContent = t('h.t');
    $('hero-sub').textContent = t('h.need.' + reason);
    $('play-t').textContent = t(p.state === 'interrupted' ? 'g.again' : 'h.prep');
    status.innerHTML = `<span class="dot warn"></span>${esc(t('h.gfx.need'))}`;
  }
  renderFacts();
}
function fgLabel() {
  const ti = S.init && S.init.title;
  const c = ti && ti.frame_generation;
  if (!c || c === 'off' || c === 'default') return t('q.off');
  const g = (ti && ti.frame_generator || '').toLowerCase();
  const names = { dlss: 'DLSS', fsr: 'FSR', xess: 'XeSS', mvfg: 'MVFG', ditto: 'DittoSR', slproxy: 'Streamline+' };
  return names[g] ? `${c} (${names[g]})` : c;
}
function renderFacts() {
  if (!S.init) return;
  // What the game starts with.
  const o = S.options || {};
  const hw = S.init.hw;
  const res = o.resolution === 'default' ? t('st.res.default') : sizeName(o.resolution || '');
  const fps = fpsNow();
  const facts = [
    [t('f.preset'), presetName()],
    [t('f.console'), (S.settings.safer || S.settings.console === 'series-s') ? 'Xbox Series S' : 'Xbox Series X'],
    [t('f.res'), res],
    [t('f.fps'), fps === 'unlimited' ? t('st.fps.unlimited') : t('fps', fps)],
    [t('f.up'), ({ DLSS: 'NVIDIA DLSS', FSR: 'AMD FSR', XeSS: 'Intel XeSS' }[upscalerName()] || 'AMD FSR') + (modeNow() ? ' ' + t('mode.' + modeNow()) : '') + (hw.nvidia && !hw.gtx && upscalerName() === 'DLSS' && rrNow() ? ' + ' + t('q.rr') : '')],
    [t('f.fg'), fgLabel()],
  ];
  if (hw.nvidia) {
    facts.push([t('f.r2'), S.init.title && S.init.title.frame_warp ? t('q.on') : t('q.off')]);
  }
  if (S.settings.safer) facts.push([t('f.safer'), t('on')]);
  const lr = S.init.last_run;
  if (lr) {
    const val = lr.vram_mb && lr.budget_mb
      ? t('f.lastrun.v', lr.fps.toFixed(1), (lr.vram_mb / 1024).toFixed(1), (lr.budget_mb / 1024).toFixed(1), lr.minutes)
      : t('f.lastrun.fps', lr.fps.toFixed(1), lr.minutes);
    facts.push([t('f.lastrun'), val]);
  }
  $('facts').innerHTML = facts.map(([k, v]) => `<dt>${esc(k)}</dt><dd>${esc(v)}</dd>`).join('');
}
$('play').onclick = () => {
  if (S.preparing) { S.prepFrom = 'main'; $('prep-step').classList.add('hidden'); mode('setup'); $$('.step').forEach(s => s.classList.toggle('on', s.id === 'st-prepare')); $('steps').classList.add('off'); return; }
  if (S.prepared && S.prepared.state === 'ready') return doPlay();
  openPrepare();
};
function openPrepare() {
  S.prepFrom = 'main';
  // Opened from Home, not the first-run steps: no "Step 4 of 4".
  $('prep-step').classList.add('hidden');
  mode('setup');
  S.step = 'prepare';
  $$('.step').forEach(s => s.classList.toggle('on', s.id === 'st-prepare'));
  $('steps').classList.add('off');
  rebindPrepStart();
  showPrepare();
}

async function doPlay(force = []) {
  try {
    await invoke('play', { force });
  } catch (e) {
    if (e === 'not_prepared') return openPrepare();
    if (e === 'no-dlss') {
      return sheet({ tone: 'bad', icon: 'i-down', title: t('pre.dlss.t'), sub: t('pre.dlss.s'), steps: [t('pre.dlss.1'), t('pre.dlss.2')],
        actions: [{ label: t('pre.anyway'), plain: true, run: () => doPlay([...force, 'libs']) },
          { label: t('c.get'), primary: true, run: () => { nav('checks'); fetchLibs(); } }] });
    }
    if (e === 'heap') {
      return sheet({ tone: 'warn', icon: 'i-lock', title: t('pre.heap.t'), sub: t('pre.heap.s'),
        actions: [{ label: t('pre.anyway'), plain: true, run: () => doPlay([...force, 'heap']) },
          { label: t('c.heap.b'), primary: true, run: explainHeap }] });
    }
    if (e === 'first-compile') {
      return sheet({ tone: 'warn', icon: 'i-bolt', title: t('pre.compile.t'), sub: t('pre.compile.s'),
        steps: [t('pre.compile.1'), t('pre.compile.2')],
        actions: [{ label: t('cancel'), plain: true },
          { label: t('pre.compile.go'), primary: true, run: () => doPlay([...force, 'first-compile']) }] });
    }
    return showError(e);
  }
}

// How a game ended. The window is closed while the game runs, so this comes from game_end when
// the window opens again.
async function gameEnded(p) {
  S.running = false;
  try {
    const fresh = await invoke('init');
    S.init.title = fresh.title;
    S.init.last_run = fresh.last_run;
  } catch (e) {}
  renderHome();
  refreshChecks();
  if (!p.error) return;
  const k = p.error;
  const actions = [{ label: t('e.report'), plain: true, run: () => nav('help') }];
  if (['vram', 'memory', 'gpu', 'crash'].includes(k) && !p.safer) {
    actions.push({ label: t('e.safer'), primary: true, run: async () => {
      try { S.settings = await invoke('play_safer'); renderHome(); } catch (e) { showError(e); }
    } });
  } else if (k === 'heap') {
    actions.push({ label: t('c.heap.b'), primary: true, run: explainHeap });
  } else if (k === 'dlss') {
    actions.push({ label: t('c.get'), primary: true, run: () => { nav('checks'); fetchLibs(); } });
  } else {
    actions.push({ label: t('e.again'), primary: true, run: () => doPlay() });
  }
  sheet({ tone: 'bad', title: t(`error.${k}.t`), sub: t(`error.${k}.s`),
    steps: [1, 2, 3].map(n => `error.${k}.${n}`).filter(x => STRINGS.en[x]).map(x => t(x)),
    details: p.details, actions });
}

function showError(e, details) {
  const k = String(e);
  if (STRINGS.en[`error.${k}.t`]) {
    return sheet({ tone: 'bad', title: t(`error.${k}.t`), sub: t(`error.${k}.s`),
      steps: [1, 2, 3].map(n => `error.${k}.${n}`).filter(x => STRINGS.en[x]).map(x => t(x)), details });
  }
  sheet({ tone: 'bad', title: t('error.generic'), sub: errText(k), details });
}

// ---------- checks ----------
let checksBusy = false;
async function refreshChecks() {
  if (checksBusy) return;
  checksBusy = true;
  try { S.checks = await invoke('checks'); } catch (e) { S.checks = []; }
  checksBusy = false;
  renderMiniChecks();
  if (S.page === 'checks') renderChecks();
}
function checkText(c) {
  return [t(`check.${c.id}.${c.level}`, ...c.values), t(`check.${c.id}.${c.level}.d`, ...c.values)];
}
function fixButton(c) {
  const map = {
    libs: [t('c.get'), () => fetchLibs()],
    heap: [t('c.heap.b'), explainHeap],
    game: [t('fix.game.b'), () => go('folder')],
    options: [t('fix.options.b'), () => invoke('open', { what: 'options' })],
    driver: [t('fix.driver.b'), () => invoke('open', { what: 'driver' })],
    pagefile: [t('fix.b'), () => fixSheet('pagefile', 'pagefile')],
    ram: [t('how'), () => fixSheet('ram')],
    ssd: [t('how'), () => fixSheet('ssd')],
    power: [t('how'), () => fixSheet('power')],
    plan: [t('fix.b'), () => invoke('open', { what: 'powerplan' })],
    saving: [t('fix.b'), () => fixSheet('saving', 'powermode')],
    dgpu: [t('fix.b'), () => fixSheet('dgpu', 'graphics')],
  };
  const f = map[c.fix];
  if (!f) return null;
  const b = el('button', 'btn small' + (c.level === 'bad' ? ' primary' : ''));
  b.textContent = f[0];
  b.onclick = f[1];
  return b;
}
function fixSheet(k, open) {
  const actions = [{ label: t('close'), plain: !!open }];
  if (open) actions.push({ label: t(`fix.${k}.b`), primary: true, run: () => invoke('open', { what: open }) });
  sheet({ tone: 'accent', icon: 'i-help', title: t(`fix.${k}.t`), sub: t(`fix.${k}.s`),
    steps: [1, 2, 3].map(n => `fix.${k}.${n}`).filter(x => STRINGS.en[x]).map(x => t(x)), actions });
}
function renderMiniChecks() {
  const box = $('mini-checks');
  if (!S.checks.length) { box.innerHTML = `<div class="sub">${esc(t('k.checking'))}</div>`; return; }
  const issues = S.checks.filter(c => c.level !== 'ok');
  const bad = issues.some(c => c.level === 'bad');
  const count = $('nav-issues');
  count.classList.toggle('hidden', !issues.length);
  count.classList.toggle('bad', bad);
  count.textContent = issues.length;
  box.innerHTML = '';
  if (!issues.length) {
    box.innerHTML = `<div class="mc"><span class="dot ok"></span><span>${esc(t('k.allgood'))}</span></div>`;
    S.checks.slice(0, 3).forEach(c => box.insertAdjacentHTML('beforeend', `<div class="mc"><span class="dot ok"></span><span class="sub">${esc(checkText(c)[0])}</span></div>`));
    return;
  }
  issues.slice(0, 4).forEach(c => {
    const r = el('div', 'mc', `<span class="dot ${c.level}"></span><span>${esc(checkText(c)[0])}</span>`);
    const b = fixButton(c);
    if (b) { b.className = 'link'; r.append(b); }
    box.append(r);
  });
}
function renderChecks() {
  const list = $('check-list');
  list.innerHTML = '';
  if (!S.checks.length) { list.innerHTML = `<div class="empty">${esc(t('k.checking'))}</div>`; return; }
  const order = { bad: 0, warn: 1, ok: 2 };
  [...S.checks].sort((a, b) => order[a.level] - order[b.level]).forEach(c => {
    const [title, sub] = checkText(c);
    const r = el('div', 'row check', `<div class="tile ${c.level}">${icon(c.level === 'ok' ? 'i-check' : 'i-warn')}</div>
      <div class="grow"><b>${esc(title)}</b><span class="sub">${esc(sub)}</span></div>`);
    const b = fixButton(c);
    if (b) r.append(b);
    list.append(r);
  });
}
$('checks-again').onclick = async () => { S.checks = []; renderChecks(); await refreshChecks(); toast(t('k.done')); };

// ---------- settings ----------
function seg(box, items, current, onPick) {
  box.innerHTML = '';
  items.forEach(([value, label, disabled]) => {
    const b = el('button', value === current ? 'on' : '');
    b.textContent = label;
    b.disabled = !!disabled;
    b.onclick = () => onPick(value);
    box.append(b);
  });
}
// Home's "before you play": the preset, and frame generation where the card has it.
async function renderQuick() {
  const box = $('quick');
  if (S.running || S.preparing || !S.settings.wizard_done) { box.classList.add('hidden'); return; }
  box.classList.remove('hidden');
  const change = async (what, said) => {
    try { await what(); } catch (e) { toast(errText(e)); return; }
    renderHome(); toast(said || t('saved'));
  };
  const best = S.init.recommended;
  const engOn = !!S.init.native_available;
  $('q-engine-row').classList.toggle('hidden', !engOn);
  if (engOn) {
    const recNative = !!S.init.hw.native_ready;
    seg($('q-engine'), [['native', star(t('eng.native'), recNative)], ['classic', star(t('eng.classic'), !recNative)]],
      S.init.using_native ? 'native' : 'classic',
      engine => change(async () => {
        const res = await invoke('set_engine', { engine });
        S.settings = res.settings;
        S.init.using_native = res.using_native;
        S.init.prepared = res.prepared;
        S.prepared = res.prepared;
      }));
  }
  const compileOn = !!S.init.using_native;
  const compileMode = S.settings.shader_compile || 'medium';
  $('q-compile-row').classList.toggle('hidden', !compileOn);
  if (compileOn) {
    seg($('q-compile'), [
      ['fast', t('q.compile.fast')],
      ['medium', star(t('q.compile.medium'), true)],
      ['full', t('q.compile.full')],
    ], compileMode, mode => change(() => saveSettings({ shader_compile: mode })));
  }
  seg($('q-preset'), S.init.presets.map(p => [p.id, star(levelName(p.id), p.id === best.preset)]), S.settings.preset, id => change(() => {
    // Turned over in the game's F10 menu since: that is the pick to keep.
    const rr = rrNow();
    return applyPreset(rr !== null && rr !== rrFor(S.settings.preset) ? { id, rr: rrWord(rr) } : { id });
  }));
  seg($('q-res'), S.init.sizes.map(r => [r, star(sizeName(r), r === best.resolution)]), (S.options || {}).resolution,
    r => change(async () => { S.options = await invoke('set_option', { key: 'resolution', value: r }); }));
  $('q-mode-l').textContent = upscalerName();
  seg($('q-mode'), MODES.map(m => [m, star(t('mode.' + m), m === best.mode)]), modeNow(), m => change(async () => {
    S.settings = await invoke('set_upscaler_mode', { mode: m });
    S.init.title = (await invoke('init')).title;
  }));
  // Another upscaler picked in Settings or with F10 has no Ray Reconstruction to ask about.
  const upscaler = S.init.title ? S.init.title.upscaler : 'dlss';
  const rrShown = S.init.hw.nvidia && !S.init.hw.gtx && ['dlss', 'dlss-rr', 'default'].includes(upscaler);
  $('q-rr-row').classList.toggle('hidden', !rrShown);
  rrSeg($('q-rr'), S.init.rr_presets.includes(S.settings.preset), rrNow(), on => change(async () => {
    S.settings = await invoke('set_ray_reconstruction', { on });
    S.init.title = (await invoke('init')).title;
  }));
  // One click: everything this PC's card, memory and display call for (the ★ ones).
  $('q-auto').onclick = () => {
    const hw = S.init.hw;
    const why = [hw.gpu, hw.vram_gb ? Math.round(hw.vram_gb) + ' GB' : '', hw.laptop ? t('hw.laptop') : '', hw.display ? hw.display.join(' × ') : ''].filter(Boolean).join(', ');
    change(() => applyPreset(wholePick(best)), t('q.auto.done', `${levelName(best.preset)}, ${sizeName(best.resolution)}, ${upscalerName()} ${t('mode.' + best.mode)}`, why));
  };
  let f = null;
  try { f = await invoke('get_fg'); } catch (e) { f = null; }
  const fgOn = f && f.counts.length > 1;
  $('q-fg-row').classList.toggle('hidden', !fgOn);
  $('q-be-row').classList.toggle('hidden', !fgOn || !f.backends.length || f.count === 'off');
  const note = rrShown ? [t('q.rr.d')] : [];
  if (compileOn) {
    note.push(t('q.compile.' + compileMode + '.d'));
  }
  if (fgOn) {
    const pick = async (count, backend) => {
      try {
        const res = await invoke('set_fg', { count, backend });
        S.init.title = Object.assign({}, S.init.title, {
          frame_generation: res ? res.count : count,
          ...(res && count !== 'off' ? { frame_generator: res.generator } : {}),
          ...(res && res.reflex2_disabled ? { frame_warp: false } : {}),
        });
        renderFacts();
        if (res && res.reflex2_disabled) toast(t('q.fg.r2off'));
      } catch (e) { toast(errText(e)); }
      renderQuick();
    };
    seg($('q-fg'), f.counts.map(c => [c, c === 'off' ? t('q.off') : c]), f.count, c => pick(c, f.backend));
    const maker = { fsr: 'AMD FSR', xess: 'Intel XeSS' };
    seg($('q-be'), f.backends.map(b => [b, maker[b] || t('q.be.' + b)]), f.backend, b => pick(f.count, b));
    if (f.count !== 'off') {
      note.push(t(f.backend === 'fsr' ? 'q.fg.fsr.d' : 'q.be.' + f.backend + '.d'));
    }
  } else if (S.init.hw.nvidia) {
    note.push(t('p.nofg'));
  }
  // Reflex 2 Frame Warp (NVIDIA): Download fetches nvngx_latewarp.dll (checked against its pinned checksum), then the
  // same button turns into Apply. If download fails, offer picking a local nvngx_latewarp.dll file.
  let r2 = null;
  try { r2 = await invoke('reflex2_status'); } catch (e) { r2 = null; }
  $('q-r2-row').classList.toggle('hidden', !(r2 && r2.nvidia));
  if (r2 && r2.nvidia) {
    const pickLocalR2 = async () => {
      try {
        const res = await invoke('reflex2_add');
        if (!res) return;
        S.init.title = Object.assign({}, S.init.title, {
          frame_warp: !!res.on,
          ...(res.fg_disabled ? { frame_generation: 'off' } : {}),
        });
        renderFacts();
        toast(t(res.fg_disabled ? 'q.r2.fgoff' : 'q.r2.added'));
        renderQuick();
      } catch (e) { toast(errText(e)); }
    };
    const applyR2 = async onVal => {
      try {
        const res = await invoke('reflex2_set', { on: onVal });
        S.init.title = Object.assign({}, S.init.title, {
          frame_warp: !!res.on,
          ...(res.fg_disabled ? { frame_generation: 'off' } : {}),
        });
        renderFacts();
        if (res.fg_disabled) toast(t('q.r2.fgoff'));
        else if (onVal) toast(t('q.r2.added'));
      } catch (e) { toast(errText(e)); }
      renderQuick();
    };
    const btn = $('q-r2-add'), on = r2.on && r2.installed;
    btn.disabled = !!S.r2busy;
    btn.textContent = t(S.r2busy ? 'q.r2.downloading' : !r2.installed ? 'q.r2.download' : on ? 'q.r2.applied' : 'q.r2.apply');
    if (on && !S.r2busy) btn.disabled = true;
    btn.onclick = async () => {
      if (!r2.installed) {
        S.r2busy = true; renderQuick();
        try {
          await invoke('reflex2_download');
          toast(t('q.r2.ready'));
        } catch (e) {
          sheet({
            tone: 'warn', icon: 'i-down', title: t('q.r2.fail.t'), sub: t('q.r2.fail.s'),
            details: errText(e),
            actions: [
              { label: t('cancel'), plain: true },
              { label: t('q.r2.add'), run: pickLocalR2 },
              { label: t('e.again'), primary: true, run: () => btn.click() },
            ],
          });
        }
        S.r2busy = false; renderQuick();
        return;
      }
      await applyR2(true);
    };
    seg($('q-r2'), [['off', t('q.off')], ['on', t('q.on')]], on ? 'on' : 'off', async v => {
      if (v === 'on' && !r2.installed) { btn.click(); return; }
      await applyR2(v === 'on');
    });
    if (on) note.push(t(f && f.count !== 'off' ? 'q.r2.fg' : 'q.r2.d'));
    else if (!r2.installed) note.push(t('q.r2.how'));
  }
  // DLSS 5 neural rendering (NVIDIA, RTX 50): the player adds NVIDIA's own nvngx_dlssnr.dll, then turns it on.
  let d5 = null;
  try { d5 = await invoke('dlss5_status'); } catch (e) { d5 = null; }
  $('q-d5-row').classList.toggle('hidden', !(d5 && d5.nvidia));
  if (d5 && d5.nvidia) {
    const add = async () => {
      try { if (await invoke('dlss5_add')) toast(t('q.d5.added')); } catch (e) { toast(errText(e)); }
      renderQuick();
    };
    $('q-d5-add').classList.toggle('hidden', !d5.runs || d5.installed);
    $('q-d5-add').onclick = add;
    seg($('q-d5'), [['off', t('q.off')], ['on', t('q.on')]], d5.on ? 'on' : 'off', async v => {
      if (v === 'on' && !d5.runs) { toast(t('q.d5.card')); renderQuick(); return; }
      if (v === 'on' && !d5.installed) { add(); return; }
      try { await invoke('dlss5_set', { on: v === 'on' }); } catch (e) { toast(errText(e)); }
      renderQuick();
    });
    if (d5.on) note.push(t('q.d5.d'));
    else if (!d5.runs) note.push(t('q.d5.card'));
    else if (!d5.installed) note.push(t(d5.rtx40 ? 'q.d5.how40' : 'q.d5.how'));
  }
  if (S.settings.preset) note.push(t('p.' + S.settings.preset + '.d'));
  $('q-note').textContent = note.filter(Boolean).join('\n');
}
function renderSettings() {
  const o = S.options, s = S.settings;
  const engOn = !!S.init.native_available;
  $('st-engine-row').classList.toggle('hidden', !engOn);
  if (engOn) {
    const recNative = !!S.init.hw.native_ready;
    seg($('seg-engine'), [['native', star(t('eng.native'), recNative)], ['classic', star(t('eng.classic'), !recNative)]],
      S.init.using_native ? 'native' : 'classic',
      async engine => {
        const res = await invoke('set_engine', { engine });
        S.settings = res.settings;
        S.init.using_native = res.using_native;
        S.init.prepared = res.prepared;
        S.prepared = res.prepared;
        renderSettings(); renderHome(); toast(t('saved'));
      });
  }
  seg($('seg-preset'), S.init.presets.map(p => [p.id, levelName(p.id)]), s.preset, async id => {
    try { await applyPreset({ id }); } catch (e) { toast(errText(e)); }
    renderSettings(); renderHome(); toast(t('saved'));
  });
  seg($('seg-console'), [['series-s', 'Series S'], ['series-x', 'Series X']], s.console, async c => {
    S.settings = await invoke('set_console', { console: c }); renderSettings(); renderHome(); toast(t('saved'));
  });
  const res = $('sel-res');
  res.innerHTML = [['default', t('st.res.default')], ...S.init.resolutions.map(r => [r, star(`${sizeName(r)} (${pixels(r)})`, r === S.init.recommended.resolution)])]
    .map(([v, l]) => `<option value="${v}"${v === o.resolution ? ' selected' : ''}>${esc(l)}</option>`).join('');
  res.onchange = () => setOpt('resolution', res.value);
  seg($('seg-display'), [['borderless', t('st.display.borderless')], ['windowed', t('st.display.windowed')]],
    s.display_mode === 'windowed' ? 'windowed' : 'borderless',
    async v => { await saveSettings({ display_mode: v }); renderSettings(); toast(t('saved')); });
  seg($('seg-fps'), [['30', '30'], ['40', '40'], ['60', '60'], ['unlimited', t('st.fps.unlimited')]], fpsNow(), v => setOpt('frame_rate', v));
  const sw = (id, on, fn) => { const b = $(id); b.setAttribute('aria-checked', on ? 'true' : 'false'); b.onclick = () => fn(!on); };
  sw('sw-hdr', !!s.hdr, async on => { await saveSettings({ hdr: on }); renderSettings(); toast(t('saved')); });
  sw('sw-safer', s.safer, async on => { S.settings = await invoke('set_safer', { on }); renderSettings(); renderHome(); });
  sw('sw-intro', s.intro, async on => { await saveSettings({ intro: on }); renderSettings(); });
  sw('sw-tray', s.hide_on_close === true, async on => { await saveSettings({ hide_on_close: on }); renderSettings(); });
  sw('sw-rr-guides', s.rr_guides !== false, async on => { await saveSettings({ rr_guides: on }); renderSettings(); toast(t('saved')); });
  sw('sw-haze', s.heat_haze !== false, async on => { await saveSettings({ heat_haze: on }); renderSettings(); toast(t('saved')); });
  sw('sw-ds-spk', s.ds_speaker === true, async on => { await saveSettings({ ds_speaker: on }); renderSettings(); toast(t('saved')); });
  seg($('seg-xess-fg'), [['off', t('st.choice.off')], ['2x', '2x'], ['3x', '3x'], ['4x', '4x']],
    s.xess_fg || 'off',
    async v => { await saveSettings({ xess_fg: v === 'off' ? '' : v }); renderSettings(); toast(t('saved')); });
  const cores = $('sel-cores');
  const coreCur = s.core_placement || 'fast';
  cores.innerHTML = [
    ['fast', t('a.cores.fast')], ['tiers', t('a.cores.tiers')], ['title', t('a.cores.title')],
    ['spread', t('a.cores.spread')], ['free', t('a.cores.free')],
  ].map(([v, l]) => `<option value="${v}"${v === coreCur ? ' selected' : ''}>${esc(l)}</option>`).join('');
  cores.onchange = async () => { await saveSettings({ core_placement: cores.value === 'fast' ? '' : cores.value }); renderSettings(); toast(t('saved')); };
  seg($('seg-theme'), [['system', t('th.system')], ['light', t('th.light')], ['dark', t('th.dark')]], s.theme || 'dark', async v => {
    await saveSettings({ theme: v }); applyTheme(); renderSettings();
  });
  fillLangs($('sel-lang'));
  const bud = $('in-budget');
  bud.value = o.stream_budget === 'default' ? '' : o.stream_budget;
  bud.onchange = () => setOpt('stream_budget', bud.value.trim() || 'default');
  const owned = $('in-owned');
  owned.value = s.owned_ids || '';
  owned.onchange = async () => { await saveSettings({ owned_ids: owned.value.trim() }); renderSettings(); toast(t('saved')); };
  $('game-path').textContent = o.game_dir || t('f.none');
  $('adv-game').disabled = !o.game_dir;
  $('cache-path').textContent = (s.cache_dir && s.cache_dir.trim()) || S.init.cache_dir || '';
  $('adv-cache-reset').disabled = !(s.cache_dir && s.cache_dir.trim());
  $('pkg-path').textContent = S.init.package;
  invoke('play_command').then(c => { $('cmd').textContent = c; });
  renderGamePrefs();
}
async function setGamePref(key, value) {
  try {
    S.gamePrefs = await invoke('set_game_pref', { key, value });
    if ((key === 'upscaler_mode' || key === 'upscaler') && S.gamePrefs) {
      S.init.title = Object.assign({}, S.init.title, { [key]: S.gamePrefs[key] });
      S.settings = (await invoke('init')).settings;
      renderHome();
    }
    toast(t('saved'));
  } catch (e) { toast(t(e === 'no-game' ? 'error.no-game' : 'error.bad-option')); }
  renderGamePrefs(S.gamePrefs);
}
async function renderGamePrefs(loaded) {
  const gp = loaded !== undefined ? loaded : await invoke('get_game_prefs');
  S.gamePrefs = gp;
  const p = gp || {
    upscaler: 'default', upscaler_mode: 'default', rr_preset: 'auto', upscaler_sharpening: 'off',
    reflex: 'on', texture_detail: 'full', vram_limit: 'off', hdr_tonemap: 'renodrt',
    vignette: 'on', film_grain: 'on', lens_flares: 'on', weather_fix: 'on', first_person: 'off',
    depth_of_field: 'on', rt_ultra: 'off', controls: 'auto', prompts: 'auto', ds_triggers: 'auto', perf_overlay: '0',
  };
  const fillSel = (id, items, cur, key) => {
    const el = $(id);
    if (!el) return;
    el.innerHTML = items.map(([v, l]) => `<option value="${esc(v)}"${v === cur ? ' selected' : ''}>${esc(l)}</option>`).join('');
    el.disabled = !gp;
    el.onchange = () => setGamePref(key, el.value);
  };
  const swP = (id, on, key) => {
    const b = $(id);
    if (!b) return;
    b.disabled = !gp;
    b.setAttribute('aria-checked', on ? 'true' : 'false');
    b.onclick = () => gp && setGamePref(key, on ? 'off' : 'on');
  };
  fillSel('sel-hdr-tm', [
    ['renodrt', 'RenoDRT'], ['renodx', 'RenoDX'], ['game', t('st.choice.game')],
    ['aces', 'ACES'], ['dice', 'DICE'], ['reinhard', 'Reinhard'], ['off', t('st.choice.off')],
  ], p.hdr_tonemap, 'hdr_tonemap');
  fillSel('sel-up', [
    ['default', t('st.choice.auto')], ['dlss', 'NVIDIA DLSS'], ['dlss-rr', 'DLSS Ray Reconstruction'],
    ['fsr', 'AMD FSR'], ['xess', 'Intel XeSS'], ['off', t('st.choice.title')],
  ], p.upscaler, 'upscaler');
  fillSel('sel-upm', [
    ['default', t('st.choice.auto')], ['native', 'Native / DLAA'], ['ultra quality', 'Ultra Quality'],
    ['quality', 'Quality'], ['balanced', 'Balanced'], ['performance', 'Performance'], ['ultra performance', 'Ultra Performance'],
  ], p.upscaler_mode, 'upscaler_mode');
  seg($('seg-rrp'), [['auto', t('st.choice.auto')], ['d', 'D'], ['e', 'E'], ['f', 'F']], p.rr_preset, v => gp && setGamePref('rr_preset', v));
  fillSel('sel-sharp', [
    ['off', t('st.choice.off')], ['0.2', '20%'], ['0.4', '40%'], ['0.6', '60%'], ['0.8', '80%'], ['1', '100%'],
  ], p.upscaler_sharpening, 'upscaler_sharpening');
  seg($('seg-reflex'), [['on', t('st.choice.on')], ['boost', 'Boost'], ['off', t('st.choice.off')]], p.reflex, v => gp && setGamePref('reflex', v));
  fillSel('sel-tex', [
    ['full', t('st.tex.full')], ['1 level down', t('st.tex.1')], ['2 levels down', t('st.tex.2')],
  ], p.texture_detail, 'texture_detail');
  fillSel('sel-vram', [
    ['off', t('st.choice.off')], ['90%', '90%'], ['85%', '85%'], ['80%', '80%'], ['75%', '75%'], ['70%', '70%'],
  ], p.vram_limit, 'vram_limit');
  seg($('seg-rtu'), [['off', t('st.choice.off')], ['auto', t('st.choice.auto')], ['crisp', 'Crisp'], ['max', 'Max']], p.rt_ultra, v => gp && setGamePref('rt_ultra', v));
  swP('sw-dof', p.depth_of_field !== 'off', 'depth_of_field');
  swP('sw-vig', p.vignette !== 'off', 'vignette');
  swP('sw-grain', p.film_grain !== 'off', 'film_grain');
  swP('sw-flares', p.lens_flares !== 'off', 'lens_flares');
  swP('sw-weather', p.weather_fix !== 'off', 'weather_fix');
  swP('sw-fpv', p.first_person === 'on', 'first_person');
  seg($('seg-ctrl'), [['auto', t('st.choice.auto')], ['mnk', t('st.ctrl.mnk')], ['pad', t('st.ctrl.pad')]], p.controls, v => gp && setGamePref('controls', v));
  fillSel('sel-prompts', [
    ['auto', t('st.choice.auto')], ['xbox', 'Xbox'], ['playstation', 'PlayStation'], ['keys', t('st.prompts.keys')],
  ], p.prompts, 'prompts');
  seg($('seg-ds'), [['auto', t('st.choice.auto')], ['1', t('st.choice.on')], ['0', t('st.choice.off')]], p.ds_triggers, v => gp && setGamePref('ds_triggers', v));
  seg($('seg-hud'), [['0', t('st.choice.off')], ['mini', 'Mini'], ['1', 'Medium']], p.perf_overlay, v => gp && setGamePref('perf_overlay', v));
}
// The frame rate is the title's settings.ini line, F10's too: the title's own 30 until one is picked.
function fpsNow() {
  const v = S.init.title && S.init.title.frame_rate;
  return v && v !== 'default' ? v : '60';
}
async function setOpt(key, value) {
  try {
    S.options = await invoke('set_option', { key, value });
    if (key === 'frame_rate') S.init.title = Object.assign({}, S.init.title, { frame_rate: value });
    toast(t('saved'));
  } catch (e) { toast(t(e === 'no-game' ? 'error.no-game' : 'error.bad-option')); }
  renderSettings(); renderHome();
}
function fillLangs(sel) {
  const chosen = S.settings.language || 'auto';
  sel.innerHTML = `<option value="auto"${chosen === 'auto' ? ' selected' : ''}>${esc(t('st.lang.auto'))}</option>` + LANGS.filter(([c]) => STRINGS[c])
    .map(([c, n]) => `<option value="${c}"${chosen === c ? ' selected' : ''}>${esc(n)}</option>`).join('');
  sel.onchange = async () => {
    await saveSettings({ language: sel.value });
    lang = pickLang(sel.value);
    applyWords();
    $$('select').forEach(x => x !== sel && x.id === 'welcome-lang' && fillLangs(x));
    if ($('app').dataset.mode === 'main') { nav(S.page); renderHome(); renderMiniChecks(); }
    else go(S.step);
  };
}
$('adv-prepare').onclick = () => openPrepare();
$('adv-clear').onclick = () => sheet({ tone: 'warn', title: t('a.clear.sure'), sub: t('a.clear.sure.s'),
  actions: [{ label: t('cancel'), plain: true }, { label: t('a.clear.b'), danger: true, run: async () => {
    try { await invoke('clear_cache'); S.prepared = await invoke('graphics_ready'); renderHome(); toast(t('a.clear.done')); } catch (e) { showError(e); }
  } }] });
$('adv-force').onclick = () => sheet({ tone: 'warn', title: t('a.force.sure'), sub: t('a.force.sure.s'),
  actions: [{ label: t('cancel'), plain: true }, { label: t('a.force.b'), danger: true, run: () => doPlay(['prepare', 'libs', 'heap']) }] });
$('adv-setup').onclick = () => go('folder');
$('adv-game').onclick = () => invoke('open', { what: 'game' });
$('adv-cache-open').onclick = () => invoke('open', { what: 'cache' });
$('adv-cache-pick').onclick = async () => {
  const dir = await invoke('pick_folder');
  if (!dir) return;
  await saveSettings({ cache_dir: dir });
  S.prepared = await invoke('graphics_ready');
  renderSettings(); renderHome(); toast(t('saved'));
};
$('adv-cache-reset').onclick = async () => {
  await saveSettings({ cache_dir: '' });
  S.prepared = await invoke('graphics_ready');
  renderSettings(); renderHome(); toast(t('saved'));
};
$('adv-folder').onclick = () => invoke('open', { what: 'package' });
$('saves-open').onclick = () => invoke('open', { what: 'saves' });

// ---------- saves ----------
async function renderSaves() {
  const list = $('saves-list');
  const all = await invoke('backups');
  list.innerHTML = '';
  if (!all.length) { list.innerHTML = `<div class="empty">${esc(t('sv.none'))}</div>`; return; }
  all.forEach(b => {
    const when = new Date(b.unix_time * 1000).toLocaleString(lang, { dateStyle: 'medium', timeStyle: 'short' });
    const kb = sizeText(b.bytes);
    const r = el('div', 'row save', `<div class="tile">${icon('i-archive')}</div><div class="grow"><b>${esc(when)}</b><span class="sub">${esc(t('sv.r.' + b.reason))} · ${kb}</span></div>`);
    const btn = el('button', 'btn small');
    btn.textContent = t('sv.restore');
    btn.onclick = () => sheet({ tone: 'accent', icon: 'i-archive', title: t('sv.restore.t'), sub: t('sv.restore.s', when),
      actions: [{ label: t('cancel'), plain: true }, { label: t('sv.restore'), primary: true, run: async () => {
        try { await invoke('restore_backup', { id: b.id }); toast(t('sv.restored')); renderSaves(); } catch (e) { showError(e); }
      } }] });
    r.append(btn);
    list.append(r);
  });
}
// Saves of other builds (an older VCRR or another build): beside this one, or in a folder picked.
function sizeText(bytes) {
  return bytes > 1 << 20 ? (bytes / (1 << 20)).toFixed(1) + ' MB' : Math.max(1, Math.round(bytes / 1024)) + ' KB';
}
function importMeta(f) {
  const when = new Date(f.newest * 1000).toLocaleString(lang, { dateStyle: 'medium', timeStyle: 'short' });
  return t('sv.imp.meta', f.files, sizeText(f.bytes), when);
}
function askImport(f) {
  sheet({ tone: 'accent', icon: 'i-down', title: t('sv.imp.t', f.build), sub: t('sv.imp.s'),
    extra: `<div class="callout">${icon('i-folder')}<span>${esc(importMeta(f))}</span></div>`,
    actions: [{ label: t('cancel'), plain: true }, { label: t('sv.imp.b'), primary: true, run: async () => {
      try { await invoke('import_saves', { dir: f.dir }); toast(t('sv.imp.done')); renderSaves(); } catch (e) { showError(e); }
    } }] });
}
async function renderImports() {
  const found = await invoke('import_beside');
  const list = $('import-list');
  list.innerHTML = '';
  $('import-beside').classList.toggle('hidden', !found.length);
  found.forEach(f => {
    const r = el('div', 'row', `<div class="tile accent">${icon('i-folder')}</div><div class="grow"><b>${esc(f.build)}</b><span class="sub">${esc(importMeta(f))}</span></div>`);
    const btn = el('button', 'btn small');
    btn.textContent = t('sv.imp.b');
    btn.onclick = () => askImport(f);
    r.append(btn);
    list.append(r);
  });
}
$('import-pick').onclick = async () => {
  const dir = await invoke('pick_folder');
  if (!dir) return;
  const found = await invoke('import_scan', { dir });
  if (!found.length) { toast(t('sv.imp.none')); return; }
  askImport(found[0]);
};
$('backup-now').onclick = async () => {
  try { const b = await invoke('backup_now'); toast(t(b ? 'sv.done' : 'sv.nosaves')); renderSaves(); } catch (e) { showError(e); }
};

// ---------- help, updates, report ----------
function renderNews() {
  const u = S.update;
  const upd = !!(u && u.release && u.can_install);
  $('news-update').classList.toggle('hidden', !upd);
  if (upd) $('news-update-t').textContent = t('u.new', u.release.tag);
  const cur = S.update && S.update.current;
  $('news-list').innerHTML = NEWS.map(r => {
    const part = (k, items) => items && items.length
      ? `<div class="news-part"><h3>${esc(t(k))}</h3><ul>${items.map(i => `<li>${esc(t(i))}</li>`).join('')}</ul></div>` : '';
    return `<div class="card news"><div class="news-head"><b>VCRR ${esc(r.v)}</b>${r.v === cur ? `<span class="pill">${esc(t('wn.this'))}</span>` : ''}</div>`
      + part('wn.added', r.added) + part('wn.fixed', r.fixed) + '</div>';
  }).join('');
  if (NEWS[0]) { localStorage.setItem('vcrr.news', NEWS[0].v); $('nav-news').classList.add('hidden'); }
}
$('news-update-go').onclick = installUpdate;
function renderHelp() {
  const u = S.update;
  $('ver-d').textContent = !u ? t('u.checking') : u.error ? t('u.offline') : u.release ? t('u.new', u.release.tag) : t('u.none', u.current);
  $('upd-check').textContent = u && u.release ? t('u.get') : t('hp.check');
  const rb = u && u.rollbacks && u.rollbacks.length;
  $('rollback-row').classList.toggle('hidden', !rb);
  if (rb) $('sel-rb').innerHTML = u.rollbacks.map(v => `<option>${esc(v)}</option>`).join('');
}
async function checkUpdate(quiet) {
  try {
    S.update = await invoke('check_update');
  } catch (e) {
    S.update = { error: String(e) };
  }
  const u = S.update;
  const banner = $('update-banner');
  banner.classList.toggle('hidden', !(u && u.release));
  $('side-upd-dot').classList.toggle('hidden', !(u && u.release));
  // "You're N versions behind" with its Update button; gone when up to date.
  const behind = !!(u && u.release);
  $('side-behind').classList.toggle('hidden', !behind);
  if (behind) {
    const n = Math.max(1, u.behind || 1);
    $('side-behind-t').textContent = n === 1 ? t('sb.behind.1') : t('sb.behind.n', n);
    $('side-behind-d').textContent = t('sb.behind.d', u.release.tag);
    $('side-behind-go').textContent = u.can_install ? t('u.get') : t('sb.behind.see');
  }
  if (u && u.release) {
    $('upd-title').textContent = t('u.new', u.release.tag);
    $('upd-notes').textContent = u.release.notes.split('\n')[0] || u.release.name;
    $('upd-install').classList.toggle('hidden', !u.can_install);
  }
  if (!quiet) toast(u.error ? t('u.offline') : u.release ? t('u.new', u.release.tag) : t('u.none', u.current));
  if (S.page === 'help') renderHelp();
  if (S.page === 'news') renderNews();
}
function setUpdatingUi(active, prog) {
  S.updating = active;
  const btns = ['upd-install', 'side-behind-go', 'news-update-go', 'upd-check'];
  const label = !active ? null
    : !prog ? 'Starting...'
    : prog.phase === 'verify' ? 'Verifying...'
    : prog.phase === 'unpack' ? 'Unpacking...'
    : prog.phase === 'install' ? 'Installing...'
    : prog.total > 0 ? `${prog.pct}%` : 'Downloading...';
  for (const id of btns) {
    const el = $(id);
    if (!el) continue;
    el.disabled = active;
    if (active) el.textContent = label;
  }
  const box = $('upd-prog');
  if (box) {
    box.classList.toggle('hidden', !active);
    if (active && prog) {
      const fill = $('upd-fill');
      const txt = $('upd-prog-t');
      const mbDone = (prog.done / 1048576).toFixed(1);
      const mbTot = prog.total > 0 ? (prog.total / 1048576).toFixed(1) : null;
      const pct = prog.phase === 'download' ? (prog.total > 0 ? prog.pct : 15) : 100;
      if (fill) fill.style.width = `${pct}%`;
      if (txt) {
        txt.textContent = prog.phase === 'verify' ? 'Verifying SHA-256...'
          : prog.phase === 'unpack' ? 'Unpacking update...'
          : prog.phase === 'install' ? 'Installing and restarting...'
          : mbTot ? `Downloading ${mbDone} / ${mbTot} MB (${prog.pct}%)`
          : `Downloading ${mbDone} MB...`;
      }
    }
  }
  if (!active && S.update && S.update.release) {
    $('upd-install').textContent = t('u.get');
    $('side-behind-go').textContent = S.update.can_install ? t('u.get') : t('sb.behind.see');
    $('news-update-go').textContent = t('u.get');
    $('upd-check').textContent = t('u.get');
  }
}
listen('update-progress', p => {
  if (S.updating) setUpdatingUi(true, p);
});
async function installUpdate() {
  const u = S.update;
  if (!u || !u.release || S.updating) return;
  sheet({ tone: 'accent', icon: 'i-down', title: t('u.sure', u.release.tag), sub: t('u.sure.s'),
    steps: [t('u.sure.1'), t('u.sure.2'), t('u.sure.3')],
    actions: [{ label: t('cancel'), plain: true }, { label: t('u.get'), primary: true, run: async () => {
      if (S.updating) return;
      setUpdatingUi(true, { phase: 'download', done: 0, total: u.release.zip_size || 0, pct: 0 });
      toast(t('u.installing'));
      try {
        await invoke('install_update', { release: u.release });
      } catch (e) {
        setUpdatingUi(false, null);
        if (String(e) !== 'updating') sheet({ tone: 'bad', title: t('u.fail'), sub: String(e) });
      }
    } }] });
}
$('upd-install').onclick = installUpdate;
$('upd-what').onclick = () => S.update && S.update.release && sheet({ tone: 'accent', icon: 'i-sparkles', title: t('u.new', S.update.release.tag),
  sub: S.update.release.name, extra: `<pre class="code">${esc(S.update.release.notes)}</pre>` });
$('upd-check').onclick = () => (S.update && S.update.release && S.update.can_install ? installUpdate() : checkUpdate(false));
$('rb-go').onclick = () => {
  const tag = $('sel-rb').value;
  sheet({ tone: 'warn', title: t('hp.rb.sure', tag), sub: t('hp.rb.sure.s'), actions: [{ label: t('cancel'), plain: true },
    { label: t('hp.rb.b'), primary: true, run: () => invoke('rollback', { tag }).catch(e => showError(e)) }] });
};
$('bug-go').onclick = async () => {
  try {
    const zip = await invoke('bug_report', { note: $('bug-note').value });
    if (zip) { toast(t('hp.bug.done')); $('bug-note').value = ''; }
  } catch (e) { showError(e); }
};
$('open-issues').onclick = () => invoke('open', { what: 'issues' });
$('open-logs').onclick = () => invoke('open', { what: 'logs' });
$('open-repo').onclick = () => invoke('open', { what: 'repo' });
$('open-support').onclick = () => invoke('open', { what: 'support' });
$('side-behind-go').onclick = () => {
  const u = S.update;
  if (!u || !u.release) return;
  if (u.can_install) installUpdate(); else invoke('open_link', { url: u.release.page }).catch(() => {});
};
$('side-updates').onclick = () => { nav('home'); checkUpdate(false); };

// The display is read again whenever the launcher comes to the front: a laptop that was docked, a
// monitor that was swapped. The ★ follows it; what the player picked stays.
async function readScreen() {
  if (!S.init) return;
  let now;
  try { now = await invoke('screen'); } catch (e) { return; }
  if (String(now.display) === String(S.init.hw.display)) return;
  // The first setup, nothing picked by hand yet: filled in for the new display.
  const untouched = S.pick && !S.settings.wizard_done && S.pick.resolution === S.init.recommended.resolution;
  S.init.hw.display = now.display;
  S.init.recommended = now.recommended;
  S.init.sizes = now.sizes;
  if (untouched || (S.pick && !now.sizes.includes(S.pick.resolution))) S.pick.resolution = now.recommended.resolution;
  if ($('app').dataset.mode === 'main') { renderHome(); renderSettings(); } else if (S.step === 'preset') showPresets();
}
window.addEventListener('focus', readScreen);

// ---------- start ----------
async function start() {
  S.init = await invoke('init');
  S.settings = S.init.settings;
  S.options = S.init.options;
  S.libs = S.init.libs;
  S.prepared = S.init.prepared;
  lang = pickLang(S.settings.language);
  applyTheme();
  applyWords();
  fillLangs($('welcome-lang'));
  $('side-version').textContent = S.init.release;
  $('no-vcrr').classList.toggle('hidden', S.init.vcrr_found);
  if (S.options.game_dir) {
    invoke('check_game', { dir: null }).then(g => { S.game = g; if (S.step === 'folder') showFolder(); });
  }
  if (S.settings.wizard_done && S.options.game_dir) showMain('home');
  else go('welcome');
  if (S.init.updated) toast(t('h.updated'));
  if (NEWS[0] && localStorage.getItem('vcrr.news') !== NEWS[0].v) {
    $('nav-news').classList.remove('hidden');
    if (S.init.updated && S.settings.wizard_done) nav('news');
  }
  const ended = await invoke('game_end');
  if (ended && S.settings.wizard_done) gameEnded(ended);
  listen('community-open', p => {
    if (!S.settings || !S.settings.wizard_done) return;
    if ($('app').dataset.mode !== 'main') showMain('community');
    else nav('community');
    if (window.Community && Community.openRoom && p && p.room) Community.openRoom(p.room);
  });
  setTimeout(() => checkUpdate(true), 1200);
}
start();
