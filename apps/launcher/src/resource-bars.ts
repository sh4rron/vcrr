import { state } from './state'

export interface ResourceDelta {
  cpuPct: number
  ramMb: number
  vramMb: number
}

export interface SystemResourceEstimate {
  cpuPct: number
  cpuThreads: number
  ramGb: number
  ramTotalGb: number
  vramGb: number
  vramTotalGb: number
  cpuOver: boolean
  ramOver: boolean
  vramOver: boolean
  warnings: string[]
}

function tierOf(val: string | undefined, fallback = 2): number {
  const v = (val ?? '').trim().toLowerCase()
  if (v === 'off' || v === 'none' || v === '0') return 0
  if (v === 'low' || v === '1') return 1
  if (v === 'medium' || v === 'med' || v === '2') return 2
  if (v === 'high' || v === '3') return 3
  if (v === 'ultra' || v === 'very_high' || v === '4') return 4
  return fallback
}

function val(key: string, fallback = ''): string {
  return state.pendingSettingWrites[key] ?? state.values[key] ?? fallback
}

export function settingResourceDelta(key: string): ResourceDelta {
  switch (key) {
    case 'resolution': {
      const r = state.config.launch.resolution
      if (r === '3840x2160') return { cpuPct: 8, ramMb: 350, vramMb: 1200 }
      if (r === '2560x1440') return { cpuPct: 5, ramMb: 210, vramMb: 680 }
      if (r === '1920x1080' || r === 'default') return { cpuPct: 2, ramMb: 110, vramMb: 320 }
      return { cpuPct: 1, ramMb: 60, vramMb: 180 }
    }
    case 'upscaler_mode': {
      const m = val('upscaler_mode', 'quality')
      if (m === 'native' || m === 'dlaa') return { cpuPct: 6, ramMb: 180, vramMb: 720 }
      if (m === 'quality') return { cpuPct: 3, ramMb: 90, vramMb: 320 }
      if (m === 'balanced') return { cpuPct: 2, ramMb: 60, vramMb: 210 }
      if (m === 'performance') return { cpuPct: 1, ramMb: 30, vramMb: 110 }
      return { cpuPct: 0, ramMb: 0, vramMb: 40 }
    }
    case 'upscaler': {
      const u = val('upscaler', 'dlss-rr')
      return u === 'dlss-rr' ? { cpuPct: 5, ramMb: 160, vramMb: 420 } : { cpuPct: 1, ramMb: 60, vramMb: 160 }
    }
    case 'rtGiUltra':
    case 'rt_gi_ultra':
      return val('rt_gi_ultra', 'off') === 'on' ? { cpuPct: 7, ramMb: 140, vramMb: 460 } : { cpuPct: 0, ramMb: 0, vramMb: 0 }
    case 'treeTessellation':
    case 'tree_tessellation':
      return val('tree_tessellation', 'off') === 'on' ? { cpuPct: 7, ramMb: 80, vramMb: 240 } : { cpuPct: 0, ramMb: 0, vramMb: 0 }
    case 'reflection_quality': {
      const t = tierOf(val('reflection_quality', 'ultra'), 4)
      if (t >= 4) return { cpuPct: 8, ramMb: 180, vramMb: 520 }
      if (t === 3) return { cpuPct: 5, ramMb: 110, vramMb: 310 }
      if (t === 2) return { cpuPct: 2, ramMb: 50, vramMb: 140 }
      return { cpuPct: 1, ramMb: 20, vramMb: 60 }
    }
    case 'frame_generation': {
      const fg = val('frame_generation', '2x')
      if (fg === 'off' || fg === '1x') return { cpuPct: 0, ramMb: 0, vramMb: 0 }
      if (fg === '2x') return { cpuPct: 3, ramMb: 140, vramMb: 340 }
      if (fg === '3x') return { cpuPct: 4, ramMb: 190, vramMb: 460 }
      return { cpuPct: 5, ramMb: 240, vramMb: 580 }
    }
    case 'directional_shadow_quality': {
      const t = tierOf(val('directional_shadow_quality', 'high'), 3)
      if (t >= 4) return { cpuPct: 7, ramMb: 120, vramMb: 380 }
      if (t === 3) return { cpuPct: 4, ramMb: 80, vramMb: 220 }
      return { cpuPct: 2, ramMb: 40, vramMb: 110 }
    }
    case 'local_shadow_quality': {
      const t = tierOf(val('local_shadow_quality', 'high'), 3)
      return t >= 4 ? { cpuPct: 5, ramMb: 90, vramMb: 290 } : t === 3 ? { cpuPct: 3, ramMb: 60, vramMb: 180 } : { cpuPct: 1, ramMb: 30, vramMb: 80 }
    }
    case 'volumetrics_quality': {
      const t = tierOf(val('volumetrics_quality', 'medium'), 2)
      if (t >= 4) return { cpuPct: 6, ramMb: 110, vramMb: 390 }
      if (t === 3) return { cpuPct: 4, ramMb: 70, vramMb: 230 }
      return { cpuPct: 2, ramMb: 35, vramMb: 110 }
    }
    case 'water_quality': {
      const t = tierOf(val('water_quality', 'high'), 3)
      return t >= 4 ? { cpuPct: 5, ramMb: 90, vramMb: 240 } : t === 3 ? { cpuPct: 3, ramMb: 55, vramMb: 140 } : { cpuPct: 1, ramMb: 25, vramMb: 60 }
    }
    case 'texture_quality': {
      const t = tierOf(val('texture_quality', 'high'), 3)
      if (t >= 4) return { cpuPct: 2, ramMb: 420, vramMb: 780 }
      if (t === 3) return { cpuPct: 1, ramMb: 260, vramMb: 480 }
      return { cpuPct: 1, ramMb: 140, vramMb: 250 }
    }
    case 'ped_max_texture_quality': {
      const t = tierOf(val('ped_max_texture_quality', 'ultra'), 4)
      return t >= 4 ? { cpuPct: 2, ramMb: 240, vramMb: 420 } : { cpuPct: 1, ramMb: 140, vramMb: 240 }
    }
    case 'bvh_quality': {
      const t = tierOf(val('bvh_quality', 'high'), 3)
      return t >= 4 ? { cpuPct: 10, ramMb: 220, vramMb: 340 } : t === 3 ? { cpuPct: 6, ramMb: 140, vramMb: 210 } : { cpuPct: 2, ramMb: 60, vramMb: 90 }
    }
    case 'global_illumination_quality': {
      const t = tierOf(val('global_illumination_quality', 'medium'), 2)
      return t >= 4 ? { cpuPct: 7, ramMb: 140, vramMb: 360 } : t === 3 ? { cpuPct: 5, ramMb: 90, vramMb: 230 } : { cpuPct: 3, ramMb: 50, vramMb: 130 }
    }
    case 'rt_directional_shadows': {
      const t = tierOf(val('rt_directional_shadows', 'high'), 3)
      return t >= 4 ? { cpuPct: 6, ramMb: 90, vramMb: 280 } : t === 3 ? { cpuPct: 4, ramMb: 60, vramMb: 170 } : t >= 1 ? { cpuPct: 2, ramMb: 30, vramMb: 85 } : { cpuPct: 0, ramMb: 0, vramMb: 0 }
    }
    case 'streamBudget': {
      const mb = state.config.launch.streamBudget ?? 5800
      return { cpuPct: mb < 4200 ? 10 : 2, ramMb: Math.round(mb / 3), vramMb: Math.round(mb / 4) }
    }
    case 'frame_rate': {
      const fps = Number(val('frame_rate', '30')) || 30
      return fps >= 60 ? { cpuPct: 18, ramMb: 120, vramMb: 90 } : fps >= 45 ? { cpuPct: 9, ramMb: 60, vramMb: 45 } : { cpuPct: 0, ramMb: 0, vramMb: 0 }
    }
    case 'lighting_quality': {
      const t = tierOf(val('lighting_quality', 'high'), 3)
      return t >= 4 ? { cpuPct: 5, ramMb: 80, vramMb: 210 } : t === 3 ? { cpuPct: 3, ramMb: 50, vramMb: 120 } : { cpuPct: 1, ramMb: 25, vramMb: 50 }
    }
    case 'particle_quality': {
      const t = tierOf(val('particle_quality', 'high'), 3)
      return t >= 4 ? { cpuPct: 4, ramMb: 70, vramMb: 170 } : t === 3 ? { cpuPct: 2, ramMb: 40, vramMb: 90 } : { cpuPct: 1, ramMb: 20, vramMb: 40 }
    }
    case 'tessellation': {
      const t = tierOf(val('tessellation', 'high'), 3)
      return t >= 4 ? { cpuPct: 5, ramMb: 60, vramMb: 200 } : t === 3 ? { cpuPct: 3, ramMb: 35, vramMb: 110 } : t >= 1 ? { cpuPct: 1, ramMb: 15, vramMb: 45 } : { cpuPct: 0, ramMb: 0, vramMb: 0 }
    }
    case 'subsurface_scatter_quality': {
      const t = tierOf(val('subsurface_scatter_quality', 'high'), 3)
      return t >= 4 ? { cpuPct: 3, ramMb: 45, vramMb: 110 } : t === 3 ? { cpuPct: 2, ramMb: 25, vramMb: 55 } : { cpuPct: 1, ramMb: 10, vramMb: 20 }
    }
    case 'decal_quality': {
      const t = tierOf(val('decal_quality', 'high'), 3)
      return t >= 4 ? { cpuPct: 2, ramMb: 55, vramMb: 100 } : t === 3 ? { cpuPct: 1, ramMb: 30, vramMb: 50 } : { cpuPct: 0, ramMb: 15, vramMb: 20 }
    }
    default:
      return { cpuPct: 0, ramMb: 0, vramMb: 0 }
  }
}

const ALL_KEYS = [
  'resolution', 'upscaler_mode', 'upscaler', 'rtGiUltra', 'treeTessellation',
  'reflection_quality', 'frame_generation', 'directional_shadow_quality',
  'local_shadow_quality', 'volumetrics_quality', 'water_quality', 'texture_quality',
  'ped_max_texture_quality', 'bvh_quality', 'global_illumination_quality',
  'rt_directional_shadows', 'streamBudget', 'frame_rate',
  'lighting_quality', 'particle_quality', 'tessellation', 'subsurface_scatter_quality', 'decal_quality',
]

// Extra settings not modeled in budget.ts, expressed as a signed delta (GB) vs baseline defaults
// so changing Advanced/Quality sliders visibly updates the VRAM bar in real time.
export function extraVramDeltaGb(): number {
  let deltaMb = 0
  const gi = tierOf(val('global_illumination_quality', 'medium'), 2)
  deltaMb += gi >= 4 ? 230 : gi === 3 ? 100 : gi === 2 ? 0 : -100

  const vol = tierOf(val('volumetrics_quality', 'medium'), 2)
  deltaMb += vol >= 4 ? 280 : vol === 3 ? 120 : vol === 2 ? 0 : vol === 1 ? -60 : -110

  const refl = tierOf(val('reflection_quality', 'high'), 3)
  deltaMb += refl >= 4 ? 210 : refl === 3 ? 0 : refl === 2 ? -140 : refl === 1 ? -200 : -260

  const dshad = tierOf(val('directional_shadow_quality', 'high'), 3)
  deltaMb += dshad >= 4 ? 160 : dshad === 3 ? 0 : dshad === 2 ? -60 : dshad === 1 ? -110 : -180

  const lshad = tierOf(val('local_shadow_quality', 'high'), 3)
  deltaMb += lshad >= 4 ? 110 : lshad === 3 ? 0 : lshad === 2 ? -50 : lshad === 1 ? -100 : -140

  const water = tierOf(val('water_quality', 'high'), 3)
  deltaMb += water >= 4 ? 100 : water === 3 ? 0 : water === 2 ? -40 : -80

  const tex = tierOf(val('texture_quality', 'high'), 3)
  deltaMb += tex >= 4 ? 300 : tex === 3 ? 0 : tex === 2 ? -120 : -230

  const pedTex = tierOf(val('ped_max_texture_quality', 'high'), 3)
  deltaMb += pedTex >= 4 ? 180 : pedTex === 3 ? 0 : pedTex === 2 ? -80 : -160

  const rtShad = tierOf(val('rt_directional_shadows', 'off'), 0)
  deltaMb += rtShad >= 4 ? 280 : rtShad === 3 ? 170 : rtShad === 2 ? 120 : rtShad === 1 ? 85 : 0

  if (val('rt_gi_ultra', 'off') === 'on') deltaMb += 460
  if (val('tree_tessellation_enabled', 'off') === 'on' || val('tree_tessellation', 'off') === 'on') deltaMb += 240

  const light = tierOf(val('lighting_quality', 'high'), 3)
  deltaMb += light >= 4 ? 90 : light === 3 ? 0 : light === 2 ? -45 : -90

  const part = tierOf(val('particle_quality', 'high'), 3)
  deltaMb += part >= 4 ? 80 : part === 3 ? 0 : part === 2 ? -40 : -70

  const tess = tierOf(val('tessellation', 'high'), 3)
  deltaMb += tess >= 4 ? 90 : tess === 3 ? 0 : tess === 2 ? -45 : tess === 1 ? -80 : -110

  const sss = tierOf(val('subsurface_scatter_quality', 'high'), 3)
  deltaMb += sss >= 4 ? 55 : sss === 3 ? 0 : sss === 2 ? -25 : -50

  const decal = tierOf(val('decal_quality', 'high'), 3)
  deltaMb += decal >= 4 ? 50 : decal === 3 ? 0 : decal === 2 ? -25 : -40

  const fps = Number(val('frame_rate', '30')) || 30
  deltaMb += fps >= 60 ? 90 : fps >= 45 ? 45 : 0

  return deltaMb / 1024
}

export function estimateSystemResources(vramFitGb: number, vramTotalGb: number, windowsBudgetGb = 0): SystemResourceEstimate {
  const cpuThreads = Math.max(1, state.hardware?.logicalCores ?? 16)
  const ramTotalMb = Math.max(4096, state.hardware?.ramMb ?? 16384)
  const ramTotalGb = ramTotalMb / 1024
  const scale = Math.min(2, Math.max(0.5, 16 / Math.max(4, cpuThreads)))

  let cpu = 22 * scale
  let ramMb = 5000
  for (const k of ALL_KEYS) {
    const d = settingResourceDelta(k)
    cpu += d.cpuPct * scale
    ramMb += d.ramMb
  }
  const cpuPct = Math.min(200, Math.max(5, Math.round(cpu)))
  const ramGb = ramMb / 1024
  const vramGb = vramFitGb
  const effVramTotal = vramTotalGb > 0 ? vramTotalGb : 8
  const winLimit = windowsBudgetGb > 0 ? windowsBudgetGb : effVramTotal * 0.85

  const cpuOver = cpuPct > 100
  const ramOver = ramGb > ramTotalGb * 0.88
  const vramOver = vramGb > winLimit || vramGb > effVramTotal * 0.92
  const warnings: string[] = []
  if (cpuOver) warnings.push(`CPU load (${cpuPct}%) exceeds ${cpuThreads}-thread headroom`)
  if (ramOver) warnings.push(`RAM (${ramGb.toFixed(1)} GB) exceeds safe limit of ${ramTotalGb.toFixed(1)} GB`)
  if (vramGb > winLimit) {
    warnings.push(`VRAM (${vramGb.toFixed(1)} GB) exceeds Windows limit of ${winLimit.toFixed(1)} GB`)
  } else if (vramOver) {
    warnings.push(`VRAM (${vramGb.toFixed(1)} GB) exceeds ${effVramTotal.toFixed(1)} GB GPU memory`)
  }

  return { cpuPct, cpuThreads, ramGb, ramTotalGb, vramGb, vramTotalGb: effVramTotal, cpuOver, ramOver, vramOver, warnings }
}

export function renderResourceImpactPill(key: string): string {
  const d = settingResourceDelta(key)
  if (d.cpuPct === 0 && d.ramMb === 0 && d.vramMb === 0) return ''
  const parts: string[] = []
  if (d.cpuPct) parts.push(`CPU +${d.cpuPct}%`)
  if (d.ramMb) parts.push(`RAM +${d.ramMb}M`)
  if (d.vramMb) parts.push(`VRAM +${d.vramMb}M`)
  return `<span class="res-impact" title="Estimated resource impact">${parts.join(' · ')}</span>`
}
