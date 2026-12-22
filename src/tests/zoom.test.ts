import { describe, expect, it } from 'vitest'
import { clampZoom, formatZoom, loadZoom, saveZoom, stepZoom, zoomShortcut, ZOOM_MAX, ZOOM_MIN } from '../lib/zoom'

describe('writing zoom', () => {
  it('stays within bounds and rounds to a tenth', () => {
    expect(clampZoom(0.1)).toBe(ZOOM_MIN)
    expect(clampZoom(9)).toBe(ZOOM_MAX)
    expect(clampZoom(Number.NaN)).toBe(1)
    expect(stepZoom(1.1, 1)).toBe(1.2)
    expect(stepZoom(ZOOM_MAX, 1)).toBe(ZOOM_MAX)
    expect(stepZoom(ZOOM_MIN, -1)).toBe(ZOOM_MIN)
  })

  it('formats as a percentage with a no-break space', () => {
    expect(formatZoom(1.3)).toBe('130\u00a0%')
  })

  it('recognises keyboard shortcuts', () => {
    const k = (key: string, ctrlKey = true, code = '') => zoomShortcut({ key, code, ctrlKey, metaKey: false, altKey: false })
    expect(k('+')).toBe('in')
    expect(k('=')).toBe('in')
    expect(k('-')).toBe('out')
    expect(k('0')).toBe('reset')
    expect(k('+', false)).toBeNull()
    expect(k('a')).toBeNull()
    // AZERTY : la touche 0 sans Maj donne « à » ; pavé numérique.
    expect(k('à', true, 'Digit0')).toBe('reset')
    expect(k('+', true, 'NumpadAdd')).toBe('in')
    expect(k('-', true, 'NumpadSubtract')).toBe('out')
    expect(k('à', false, 'Digit0')).toBeNull()
  })

  it('persists the level', () => {
    const store = new Map<string, string>()
    const storage = { getItem: (k: string) => store.get(k) ?? null, setItem: (k: string, v: string) => void store.set(k, v) }
    expect(loadZoom(storage)).toBe(1)
    saveZoom(1.4, storage)
    expect(loadZoom(storage)).toBe(1.4)
    store.set('skrivagner.writingZoom', 'abc')
    expect(loadZoom(storage)).toBe(1)
  })
})
