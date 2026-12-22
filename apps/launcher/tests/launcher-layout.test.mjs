import assert from 'node:assert/strict'
import { registerHooks } from 'node:module'
import test from 'node:test'

registerHooks({
  resolve(specifier, context, next) {
    return next(specifier.startsWith('.') && !specifier.endsWith('.ts') ? specifier + '.ts' : specifier, context)
  },
})

const { applyLayout, changeLayout, renderLayoutControl, useDuskPalette } = await import('../src/layout.ts')
const { launchFields } = await import('../src/controls.ts')
const { settingsSections } = await import('../src/pages/settings/sections.ts')

test('all layouts use a local presentation preference', () => {
  const prefs = new Map()
  let orientation
  globalThis.localStorage = { getItem: key => prefs.get(key), setItem: (key, value) => prefs.set(key, value) }
  globalThis.document = {
    documentElement: { dataset: {} },
    querySelector: () => ({ setAttribute: (_, value) => { orientation = value } }),
  }
  applyLayout()
  assert.equal(document.documentElement.dataset.launcherLayout, 'dusk')
  for (const [id, direction] of [['top-tabs', 'horizontal'], ['compact', 'vertical'], ['classic', 'vertical'], ['dusk', 'vertical']]) {
    changeLayout(id)
    assert.equal(document.documentElement.dataset.launcherLayout, id)
    assert.equal(orientation, direction)
    assert.match(renderLayoutControl(), new RegExp(`value="${id}" selected`))
  }
  assert.deepEqual([...prefs.keys()], ['vodka.launcherLayout.dusk'])
  assert.equal(document.documentElement.dataset.duskPalette, 'reference')
  useDuskPalette(true)
  assert.equal(document.documentElement.dataset.duskPalette, 'custom')
  useDuskPalette(false)
  assert.equal(document.documentElement.dataset.duskPalette, 'reference')
})

test('all launch fields and uncategorized F10 fields are discoverable', () => {
  const definitions = [
    { key: 'rr_raw_reflections', sharedWithF10: true },
    { key: 'uncategorized_f10', sharedWithF10: true },
    { key: 'uncategorized_launcher' },
  ]
  const sections = settingsSections(definitions)
  const keys = sections.flatMap(section => section.keys)
  for (const { key } of [...launchFields, ...definitions]) {
    assert.equal(keys.filter(candidate => candidate === key).length, 1, key)
  }
  assert.ok(keys.includes('launcherLayout'))
})
