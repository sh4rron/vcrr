import { t } from './i18n'
import { esc } from './ui'

const layouts = [
  ['dusk', 'VCRR Dusk'],
  ['classic', 'VCRR sidebar'],
  ['top-tabs', 'Top tabs'],
  ['compact', 'Compact sidebar'],
] as const

const storageKey = 'vcrr.launcherLayout.v1'
const duskPaletteKey = 'vodka.duskPalette'
export const defaultLayout = 'classic'
let fallback = defaultLayout
let customDuskPalette = false

export function readLayout(): string {
  try {
    const saved = localStorage.getItem(storageKey)
    if (saved && layouts.some(([id]) => id === saved)) return saved
  } catch {
    // The layout still works if WebView storage is unavailable.
  }
  return fallback
}

export function applyLayout(): void {
  const layout = readLayout()
  document.documentElement.dataset.launcherLayout = layout
  try {
    customDuskPalette = localStorage.getItem(duskPaletteKey) === 'custom'
  } catch {
    // Retain the session preference.
  }
  document.documentElement.dataset.duskPalette = customDuskPalette ? 'custom' : 'reference'
  document.querySelector('.top .nav')?.setAttribute('aria-orientation', layout === 'top-tabs' ? 'horizontal' : 'vertical')
}

export function useDuskPalette(custom: boolean): void {
  if (readLayout() !== 'dusk') return
  customDuskPalette = custom
  try {
    localStorage.setItem(duskPaletteKey, custom ? 'custom' : 'reference')
  } catch {
    // Retain the session preference.
  }
  applyLayout()
}

export function changeLayout(value: string): void {
  if (!layouts.some(([id]) => id === value)) return
  fallback = value
  try {
    localStorage.setItem(storageKey, value)
  } catch {
    // Fall back to the session preference.
  }
  applyLayout()
}

export function renderLayoutControl(): string {
  const current = readLayout()
  return `<div class="select-wrap">
    <select class="select-native" id="launcher-layout" data-launcher-layout>
      ${layouts.map(([id, name]) => `<option value="${id}"${id === current ? ' selected' : ''}>${esc(t(name))}</option>`).join('')}
    </select>
    </div>`
}
