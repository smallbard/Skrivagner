// Zoom de la zone d'écriture : facteur appliqué à la taille du texte de la scène.

export const ZOOM_MIN = 0.6
export const ZOOM_MAX = 2.5
export const ZOOM_STEP = 0.1
const STORAGE_KEY = 'skrivagner.writingZoom'

/** Ramène un facteur dans les bornes, arrondi au dixième (évite 1.2000000000000002). */
export function clampZoom(value: number): number {
  if (!Number.isFinite(value)) return 1
  return Math.round(Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, value)) * 10) / 10
}

/** Facteur suivant (`direction` = 1) ou précédent (-1). */
export function stepZoom(value: number, direction: 1 | -1): number {
  return clampZoom(value + direction * ZOOM_STEP)
}

export function formatZoom(value: number): string {
  return `${Math.round(value * 100)}\u00a0%`
}

/**
 * Action d'un raccourci clavier sur le zoom, ou `null` s'il ne s'agit pas d'un raccourci de zoom.
 * La touche physique (`code`) compte aussi : sur un clavier AZERTY, Ctrl + 0 produit « à ».
 */
export function zoomShortcut(
  e: Pick<KeyboardEvent, 'key' | 'code' | 'ctrlKey' | 'metaKey' | 'altKey'>,
): 'in' | 'out' | 'reset' | null {
  if (!(e.ctrlKey || e.metaKey) || e.altKey) return null
  switch (e.code) {
    case 'NumpadAdd':
      return 'in'
    case 'NumpadSubtract':
      return 'out'
    case 'Digit0':
    case 'Numpad0':
      return 'reset'
  }
  switch (e.key) {
    case '+':
    case '=':
      return 'in'
    case '-':
    case '_':
      return 'out'
    case '0':
      return 'reset'
    default:
      return null
  }
}

export function loadZoom(storage: Pick<Storage, 'getItem'> = localStorage): number {
  const raw = storage.getItem(STORAGE_KEY)
  return raw === null ? 1 : clampZoom(Number(raw))
}

export function saveZoom(value: number, storage: Pick<Storage, 'setItem'> = localStorage) {
  storage.setItem(STORAGE_KEY, String(clampZoom(value)))
}
