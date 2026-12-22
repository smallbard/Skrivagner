// Largeur des colonnes latérales, réglable à la souris et mémorisée d'une session à l'autre.

export type Side = 'left' | 'right'

export const PANEL_LIMITS: Record<Side, { min: number; max: number; default: number }> = {
  left: { min: 180, max: 560, default: 260 },
  right: { min: 240, max: 720, default: 320 },
}

/** Place minimale laissée à la zone d'écriture, entre les deux colonnes. */
export const CENTER_MIN = 360

const STORAGE_KEY = (side: Side) => `skrivagner.panelWidth.${side}`

/**
 * Ramène une largeur dans les bornes de la colonne, sans manger la zone centrale :
 * `available` est ce qui reste de la fenêtre une fois l'autre colonne retirée.
 */
export function clampPanelWidth(side: Side, width: number, available = Infinity): number {
  const { min, max, default: fallback } = PANEL_LIMITS[side]
  if (!Number.isFinite(width)) return fallback
  const upper = Math.max(min, Math.min(max, available - CENTER_MIN))
  return Math.round(Math.min(upper, Math.max(min, width)))
}

export function loadPanelWidth(side: Side, storage: Pick<Storage, 'getItem'> = localStorage): number {
  const raw = storage.getItem(STORAGE_KEY(side))
  return raw === null ? PANEL_LIMITS[side].default : clampPanelWidth(side, Number(raw))
}

export function savePanelWidth(side: Side, width: number, storage: Pick<Storage, 'setItem'> = localStorage) {
  storage.setItem(STORAGE_KEY(side), String(clampPanelWidth(side, width)))
}
