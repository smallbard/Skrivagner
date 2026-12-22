import { describe, expect, it } from 'vitest'
import { CENTER_MIN, clampPanelWidth, loadPanelWidth, PANEL_LIMITS, savePanelWidth } from '../lib/panels'

describe('side panel widths', () => {
  it('stays within the panel bounds', () => {
    expect(clampPanelWidth('left', 10)).toBe(PANEL_LIMITS.left.min)
    expect(clampPanelWidth('left', 5000)).toBe(PANEL_LIMITS.left.max)
    expect(clampPanelWidth('right', 300.6)).toBe(301)
    expect(clampPanelWidth('right', Number.NaN)).toBe(PANEL_LIMITS.right.default)
  })

  it('leaves room for the writing area', () => {
    // 1000 px de fenêtre moins la colonne de droite = 700 px disponibles.
    expect(clampPanelWidth('left', 500, 700)).toBe(700 - CENTER_MIN)
    // Fenêtre trop étroite : la colonne garde sa largeur minimale.
    expect(clampPanelWidth('left', 500, 300)).toBe(PANEL_LIMITS.left.min)
  })

  it('persists each side separately', () => {
    const store = new Map<string, string>()
    const storage = { getItem: (k: string) => store.get(k) ?? null, setItem: (k: string, v: string) => void store.set(k, v) }
    expect(loadPanelWidth('left', storage)).toBe(PANEL_LIMITS.left.default)
    savePanelWidth('left', 400, storage)
    savePanelWidth('right', 9999, storage)
    expect(loadPanelWidth('left', storage)).toBe(400)
    expect(loadPanelWidth('right', storage)).toBe(PANEL_LIMITS.right.max)
  })
})
