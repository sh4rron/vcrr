// What's New: each release's changes, newest first, as i18n keys (`wn.*`) so every player reads
// them in their own language. The launcher opens this page once after an update.
const NEWS = [
  {
    v: 'v0.7.6',
    added: ['wn.076.gtxvram', 'wn.076.gtxpreset', 'wn.076.overlay'],
    fixed: ['wn.076.lodreset', 'wn.076.ds4'],
  },
  {
    v: 'v0.7.5',
    added: [],
    fixed: ['wn.075.lastrun', 'wn.075.banner'],
  },
  {
    v: 'v0.7.4',
    added: [],
    fixed: ['wn.074.mods'],
  },
  {
    v: 'v0.7.3',
    added: [],
    fixed: ['wn.073.precompile', 'wn.073.banner'],
  },
  {
    v: 'v0.7.2',
    added: ['wn.072.gtx'],
    fixed: [],
  },
  {
    v: 'v0.7.1',
    added: [],
    fixed: ['wn.071.compile'],
  },
  {
    v: 'v0.7.0',
    added: ['wn.070.native', 'wn.070.packed', 'wn.070.pgo', 'wn.070.hud', 'wn.070.upd'],
    fixed: ['wn.070.classic'],
  },
  {
    v: 'v0.6.1',
    added: ['wn.061.dlss'],
    fixed: ['wn.061.heap'],
  },
  {
    v: 'v0.6.0',
    added: ['wn.060.fps', 'wn.060.start', 'wn.060.rr', 'wn.060.saver'],
    fixed: ['wn.060.f10', 'wn.060.water'],
  },
  {
    v: 'v0.5.1',
    added: [],
    fixed: ['wn.051.rr'],
  },
  {
    v: 'v0.5.0',
    added: ['wn.050.preset', 'wn.050.rrguides', 'wn.050.xessfg', 'wn.050.toggles'],
    fixed: ['wn.050.vram', 'wn.050.amd'],
  },
  {
    v: 'v0.4.3',
    added: ['wn.043.dlssrr', 'wn.043.xess', 'wn.043.allsettings'],
    fixed: ['wn.043.fg', 'wn.043.amd', 'wn.043.heap', 'wn.043.ps5pro'],
  },
  {
    v: 'v0.4.2',
    added: ['wn.042.tray', 'wn.042.dof'],
    fixed: ['wn.042.amd'],
  },
  {
    v: 'v0.4.1',
    added: [],
    fixed: ['wn.041.amdfsr'],
  },
  {
    v: 'v0.4.0',
    added: ['wn.031.shaders', 'wn.031.reflex2', 'wn.031.ps5pro', 'wn.031.before', 'wn.031.community', 'wn.031.lang', 'wn.031.news'],
    fixed: ['wn.031.fg40', 'wn.031.console', 'wn.031.amd', 'wn.031.vram8', 'wn.031.dlss', 'wn.031.noprep'],
  },
];
if (typeof module !== 'undefined') module.exports = { NEWS };
