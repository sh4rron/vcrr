import { el, tx } from './render'
import { state } from './state'
import { icons } from './controls'

const tabs = [
  ['Home', 'Play', 'data-tab="Play"', icons.play],
  ['Graphics', 'graphics', 'data-jump-settings="graphics"', icons.settings],
  ['Display', 'display', 'data-jump-settings="display"', icons.runtimes],
  ['Controls', 'controls', 'data-jump-settings="controls"', icons.settings],
  ['Game', 'game', 'data-jump-settings="game"', icons.console],
  ['Advanced', 'advanced', 'data-jump-settings="advanced"', icons.shaders],
  ['Mods', 'Mods', 'data-tab="Mods"', icons.mods],
  ['System', 'System', 'data-tab="System"', icons.runtimes],
] as const

const links = [
  ['Launcher', 'launcher', 'data-jump-settings="launcher"', icons.setup],
  ['Saves', 'Saves', 'data-tab="Saves"', icons.folder],
  ['Logs', 'Logs', 'data-tab="Logs"', icons.console],
] as const

export function duskNavigation(): string {
  return `<aside class="dusk-header" id="dusk-navigation">
    <div class="dusk-brand" data-tauri-drag-region><strong>VI</strong><span>VCRR</span></div>
    <nav class="dusk-nav" aria-label="${tx('Primary views')}">
      ${tabs.map(([label, key, route, icon]) =>
        `<button type="button" data-dusk-key="${key}" ${route} title="${tx(label)}">${icon}<span>${tx(label)}</span></button>`).join('')}
    </nav>
    <nav class="dusk-links" aria-label="${tx('More pages')}">
      ${links.map(([label, key, route, icon]) =>
        `<button type="button" data-dusk-key="${key}" ${route} title="${tx(label)}">${icon}<span>${tx(label)}</span></button>`).join('')}
    </nav>
  </aside>`
}

export function updateDuskNavigation(): void {
  const selected = state.tab === 'Settings'
    ? (['graphics', 'display', 'controls', 'experimental', 'advanced'].includes(state.settingsTab) ? state.settingsTab : 'Settings')
    : state.tab
  for (const button of document.querySelectorAll<HTMLButtonElement>('[data-dusk-key]')) {
    if (button.dataset.duskKey === selected) button.setAttribute('aria-current', 'page')
    else button.removeAttribute('aria-current')
  }
}

export function placeLaunchGroup(useHome: boolean): void {
  const group = el('launcher-actions')
  const footer = el('launcher-footer')
  const home = document.documentElement.dataset.launcherLayout === 'dusk' && useHome ? el('dusk-home-launch') : null
  const destination = home ?? footer
  if (group && destination && group.parentElement !== destination) destination.append(group)
}
