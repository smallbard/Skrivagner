<script lang="ts">
  // Poignée glissée à la souris sur le bord intérieur d'une colonne latérale.
  // Aussi au clavier (flèches, Origine pour la largeur par défaut) ; double-clic : largeur par défaut.
  import { PANEL_LIMITS, type Side } from './panels'

  let {
    side,
    width,
    resize,
    done,
  }: {
    side: Side
    width: number
    /** Nouvelle largeur demandée, encore à borner. */
    resize: (width: number) => void
    /** Fin du réglage : le moment d'enregistrer. */
    done: () => void
  } = $props()

  let dragging = $state(false)
  let startX = 0
  let startWidth = 0

  // Vers la droite, la colonne de gauche s'élargit et celle de droite se rétrécit.
  const direction = $derived(side === 'left' ? 1 : -1)

  function down(e: PointerEvent) {
    if (e.button !== 0) return
    e.preventDefault()
    ;(e.currentTarget as HTMLElement).setPointerCapture(e.pointerId)
    dragging = true
    startX = e.clientX
    startWidth = width
  }

  function move(e: PointerEvent) {
    if (dragging) resize(startWidth + direction * (e.clientX - startX))
  }

  function up() {
    if (!dragging) return
    dragging = false
    done()
  }

  function key(e: KeyboardEvent) {
    const step = e.shiftKey ? 50 : 10
    if (e.key === 'ArrowLeft') resize(width - direction * step)
    else if (e.key === 'ArrowRight') resize(width + direction * step)
    else if (e.key === 'Home') resize(PANEL_LIMITS[side].default)
    else return
    e.preventDefault()
    done()
  }

  function reset() {
    resize(PANEL_LIMITS[side].default)
    done()
  }
</script>

<!-- Séparateur réglable au sens WAI-ARIA : focalisable et piloté au clavier, ce que Svelte ne reconnaît pas. -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<div
  class={['handle', side, { dragging }]}
  role="separator"
  aria-orientation="vertical"
  aria-label={side === 'left' ? 'Largeur de la colonne Récit et fiches' : 'Largeur de la colonne Assistant et dictionnaire'}
  aria-valuenow={width}
  aria-valuemin={PANEL_LIMITS[side].min}
  aria-valuemax={PANEL_LIMITS[side].max}
  title="Glisser pour élargir ou rétrécir · double-clic : largeur par défaut"
  tabindex="0"
  onpointerdown={down}
  onpointermove={move}
  onpointerup={up}
  onpointercancel={up}
  onlostpointercapture={up}
  ondblclick={reset}
  onkeydown={key}
></div>

{#if dragging}
  <!-- Pendant le glissement : curseur partout et pas de sélection de texte. -->
  <div class="drag-cover"></div>
{/if}

<style>
  .handle {
    position: absolute;
    top: 0;
    bottom: 0;
    width: 7px;
    z-index: 3;
    cursor: col-resize;
    touch-action: none;
  }
  .handle.left {
    right: 0;
  }
  .handle.right {
    left: 0;
  }
  .handle::after {
    content: '';
    position: absolute;
    top: 0;
    bottom: 0;
    width: 2px;
    background: transparent;
    transition: background 0.15s;
  }
  .handle.left::after {
    right: 0;
  }
  .handle.right::after {
    left: 0;
  }
  .handle:hover::after,
  .handle:focus-visible::after,
  .handle.dragging::after {
    background: var(--accent);
  }
  .handle:focus-visible {
    outline: none;
  }
  .drag-cover {
    position: fixed;
    inset: 0;
    z-index: 2;
    cursor: col-resize;
    user-select: none;
  }
</style>
