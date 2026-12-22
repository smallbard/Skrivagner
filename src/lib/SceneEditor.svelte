<script lang="ts">
  import { onDestroy } from 'svelte'
  import type { Editor as TiptapEditor } from '@tiptap/core'
  import { api, debounce } from './api'
  import Tooltip, { type TooltipContent } from './Tooltip.svelte'
  import Editor from './Editor.svelte'
  import Snapshots from './Snapshots.svelte'
  import { appState, reportError } from './state.svelte'
  import {
    showIssues,
    setNames,
    issueAt,
    paragraphs,
    removeIssue,
    type TrackedName,
  } from './highlighting'
  import { replaceSelectedWord } from './dictionary'
  import { clampZoom, formatZoom, loadZoom, saveZoom, stepZoom, zoomShortcut, ZOOM_MAX, ZOOM_MIN } from './zoom'
  import { STATUS_LABELS, type Card, type Scene, type Status } from './types'

  let { id, refresh }: { id: string; refresh: () => Promise<void> } = $props()

  let scene = $state<Scene | null>(null)
  let version = $state(0) // force la recréation de l'éditeur quand le texte est remplacé
  let detailsOpen = $state(false)
  let versionsOpen = $state(false)
  /** Zoom de la zone d'écriture (1 = 100 %), mémorisé d'une session à l'autre. */
  let zoom = $state(loadZoom())
  let saved = $state(true)
  let editor: TiptapEditor | undefined
  let snapshotTaken = false

  async function load() {
    try {
      scene = await api.readScene(id)
      appState.scene = { id, title: scene.meta.title, text: scene.text, selection: '' }
      computeStats(scene.text)
    } catch (e) {
      reportError(e)
    }
  }
  load()

  const computeStats = debounce(async (text: string) => {
    appState.sceneStats = await api.stats(text)
  }, 300)

  const save = debounce(async () => {
    if (!scene) return
    try {
      await api.writeScene($state.snapshot(scene))
      saved = true
      await refresh()
    } catch (e) {
      reportError(e)
    }
  }, 800)

  async function modified() {
    // Première modification de la séance : on garde le texte tel qu'il était.
    if (!snapshotTaken) {
      snapshotTaken = true
      await api.autoSnapshot(id).catch(() => {})
    }
    saved = false
    save()
  }

  function textChanged(markdown: string) {
    if (!scene) return
    scene.text = markdown
    if (appState.scene) appState.scene.text = markdown
    computeStats(markdown)
    modified()
    check()
  }

  async function fixTypography() {
    if (!scene) return
    save.now()
    await api.createSnapshot(id, 'Avant correction typographique').catch(() => {})
    scene.text = await api.fixTypography(scene.text)
    version++
    textChanged(scene.text)
  }

  async function afterRestore() {
    versionsOpen = false
    snapshotTaken = true
    await load()
    version++
    await refresh()
  }

  // -- Surlignage des noms --------------------------------------------------

  const names = $derived<TrackedName[]>(
    appState.cards.flatMap((f) =>
      [f.name, ...f.aliases].map((name) => ({ name, card_type: f.card_type, id: f.id })),
    ),
  )

  $effect(() => {
    const n = names
    if (editor) setNames(editor, n)
  })

  function ready(e: TiptapEditor) {
    editor = e
    setNames(e, names)
    check.now()
    appState.replaceSelection = replaceSelection
  }

  // -- Remplacement par un synonyme (panneau Dictionnaire) ----------------------

  function replaceSelection(expected: string, replacement: string) {
    return editor ? replaceSelectedWord(editor, expected, replacement) : false
  }

  // -- Grammalecte ------------------------------------------------------------

  const check = debounce(async () => {
    if (!editor || !appState.settings?.grammalecte.enabled) return
    const sent = paragraphs(editor.state.doc).map((p) => p.text)
    try {
      const issues = await api.checkGrammar(sent)
      if (editor) showIssues(editor, sent, issues)
    } catch (e) {
      reportError(e)
    }
  }, 1500)

  // -- Infobulle --------------------------------------------------------------

  let tooltip = $state<{ x: number; y: number; content: TooltipContent; from?: number; to?: number; card?: { type: string; id: string } } | null>(null)
  let closeTimer: ReturnType<typeof setTimeout> | undefined
  const cardCache = new Map<string, Card>()

  function positionBelow(el: Element) {
    const r = el.getBoundingClientRect()
    return { x: Math.min(r.left, window.innerWidth - 320), y: r.bottom + 6 }
  }

  async function hover(e: MouseEvent) {
    const target = (e.target as HTMLElement).closest('.mention') as HTMLElement | null
    if (!target) return
    clearTimeout(closeTimer)
    const type = target.dataset.type!
    const cid = target.dataset.id!
    if (tooltip?.card?.id === cid && tooltip.card.type === type) return
    const key = `${type}/${cid}`
    tooltip = { ...positionBelow(target), content: { kind: 'card', card: cardCache.get(key) ?? null }, card: { type, id: cid } }
    if (!cardCache.has(key)) {
      try {
        const f = await api.readCard(type, cid)
        cardCache.set(key, f)
        if (tooltip?.card?.id === cid) tooltip.content = { kind: 'card', card: f }
      } catch {
        tooltip = null
      }
    }
  }

  function leave(e: MouseEvent) {
    if ((e.target as HTMLElement).closest('.mention') && tooltip?.content.kind === 'card') {
      closeTimer = setTimeout(() => (tooltip = null), 300)
    }
  }

  function click(e: MouseEvent) {
    const target = e.target as HTMLElement
    const mention = target.closest('.mention') as HTMLElement | null
    if (mention && (e.ctrlKey || e.metaKey)) {
      e.preventDefault()
      openCard(mention.dataset.type!, mention.dataset.id!)
      return
    }
    const issueEl = target.closest('.issue')
    if (issueEl && editor) {
      const pos = editor.view.posAtDOM(issueEl, 0)
      const f = issueAt(editor.state, pos)
      if (f) {
        tooltip = { ...positionBelow(issueEl), content: { kind: 'issue', issue: f.issue }, from: f.from, to: f.to }
        return
      }
    }
    if (tooltip?.content.kind === 'issue') tooltip = null
  }

  function openCard(type: string, cid: string) {
    tooltip = null
    appState.selection = { kind: 'card', card_type: type, id: cid }
  }

  function apply(suggestion: string) {
    if (!editor || tooltip?.from === undefined || tooltip.to === undefined) return
    const { from, to } = tooltip
    removeIssue(editor, from, to)
    editor.chain().focus().insertContentAt({ from, to }, suggestion).run()
    tooltip = null
  }

  function ignore() {
    if (editor && tooltip?.from !== undefined && tooltip.to !== undefined) removeIssue(editor, tooltip.from, tooltip.to)
    tooltip = null
  }

  onDestroy(() => {
    if (!saved) save.now()
    appState.scene = null
    appState.sceneStats = null
    if (appState.replaceSelection === replaceSelection) appState.replaceSelection = null
  })

  function setZoom(value: number) {
    zoom = clampZoom(value)
    saveZoom(zoom)
  }

  // Ctrl + / Ctrl - / Ctrl 0, où que soit le focus (la vue web n'a pas de zoom à elle).
  function zoomKeys(e: KeyboardEvent) {
    const action = zoomShortcut(e)
    if (!action) return
    e.preventDefault()
    setZoom(action === 'reset' ? 1 : stepZoom(zoom, action === 'in' ? 1 : -1))
  }

  // Ctrl + molette sur le texte. L'écouteur doit être actif (non passif) pour bloquer le défilement.
  function zoomWheel(node: HTMLElement) {
    const onWheel = (e: WheelEvent) => {
      if (!(e.ctrlKey || e.metaKey) || e.deltaY === 0) return
      e.preventDefault()
      setZoom(stepZoom(zoom, e.deltaY < 0 ? 1 : -1))
    }
    node.addEventListener('wheel', onWheel, { passive: false })
    return () => node.removeEventListener('wheel', onWheel)
  }
</script>

<svelte:window onkeydown={zoomKeys} />

{#if scene}
  <div class={["scene", { "with-versions": versionsOpen }]}>
    <article class="sheet" style:--writing-zoom={zoom}>
      <header>
        <input
          class="title"
          bind:value={scene.meta.title}
          oninput={() => {
            if (appState.scene && scene) appState.scene.title = scene.meta.title
            modified()
          }}
        />
        <div class="toolbar">
          <select bind:value={scene.meta.status} onchange={modified}>
            {#each Object.entries(STATUS_LABELS) as [value, label] (value)}
              <option value={value as Status}>{label}</option>
            {/each}
          </select>
          <button class="link" onclick={() => (detailsOpen = !detailsOpen)}>
            {detailsOpen ? 'Masquer' : 'Résumé, point de vue, notes'}
          </button>
          <button class="link" onclick={fixTypography} title="Applique les règles typographiques françaises à toute la scène (un instantané est pris avant)">
            Corriger la typographie
          </button>
          <button class="link" onclick={() => { save.now(); versionsOpen = !versionsOpen }}>Versions</button>
          <span class="zoom" role="group" aria-label="Zoom du texte">
            <button class="icon" title="Réduire le texte (Ctrl −)" disabled={zoom <= ZOOM_MIN} onclick={() => setZoom(stepZoom(zoom, -1))}>−</button>
            <button class="link zoom-level" title="Revenir à 100 % (Ctrl 0)" onclick={() => setZoom(1)}>{formatZoom(zoom)}</button>
            <button class="icon" title="Agrandir le texte (Ctrl +)" disabled={zoom >= ZOOM_MAX} onclick={() => setZoom(stepZoom(zoom, 1))}>+</button>
          </span>
          <span class="save-status">{saved ? 'Enregistré' : 'Modifications…'}</span>
        </div>
        {#if detailsOpen}
          <div class="details">
            <label>Résumé <textarea rows="2" bind:value={scene.meta.summary} oninput={modified}></textarea></label>
            <div class="row">
              <label>Point de vue
                <select bind:value={scene.meta.point_of_view} onchange={modified}>
                  <option value={null}>—</option>
                  {#each appState.cards.filter((f) => f.card_type === 'characters') as p (p.id)}
                    <option value={p.id}>{p.name}</option>
                  {/each}
                </select>
              </label>
              <label>Moment de l’histoire <input bind:value={scene.meta.story_time} oninput={modified} placeholder="ex. printemps 1832" /></label>
            </div>
            <label>Notes <textarea rows="3" bind:value={scene.meta.notes} oninput={modified}></textarea></label>
          </div>
        {/if}
      </header>

      <!-- Les interactions clavier restent celles de l'éditeur ; la souris ajoute l'aperçu des fiches. -->
      <div class="text-area" role="presentation" {@attach zoomWheel} onmouseover={hover} onmouseout={leave} onclick={click} onfocus={() => {}} onblur={() => {}}>
        {#key version}
          <Editor
            content={scene.text}
            onChange={textChanged}
            onSelect={(t) => appState.scene && (appState.scene.selection = t)}
            onReady={ready}
            placeholder="Il était une fois…"
            extraClass="novel-text"
          />
        {/key}
      </div>
    </article>

    {#if versionsOpen}
      <Snapshots scene={id} currentText={scene.text} onRestore={afterRestore} close={() => (versionsOpen = false)} />
    {/if}
  </div>

  {#if tooltip}
    <Tooltip
      x={tooltip.x}
      y={tooltip.y}
      content={tooltip.content}
      onEnter={() => clearTimeout(closeTimer)}
      onLeave={() => tooltip?.content.kind === 'card' && (tooltip = null)}
      openCard={() => tooltip?.card && openCard(tooltip.card.type, tooltip.card.id)}
      {apply}
      {ignore}
    />
  {/if}
{/if}

<style>
  .scene {
    display: grid;
    grid-template-columns: 1fr;
    min-height: 100%;
  }
  .scene.with-versions {
    grid-template-columns: 1fr 340px;
    height: 100%;
  }
  .with-versions .sheet {
    overflow-y: auto;
  }
  .sheet {
    width: 100%;
    /* La page s'élargit avec le zoom : la longueur des lignes (en caractères) reste la même. */
    max-width: calc(42rem * var(--writing-zoom, 1));
    margin: 0 auto;
    padding: 2.5rem 2rem 30vh;
  }
  .title {
    width: 100%;
    font-family: var(--font-text);
    font-size: calc(1.9rem * var(--writing-zoom, 1));
    border: none;
    background: none;
    padding: 0;
    outline: none;
  }
  .toolbar {
    display: flex;
    align-items: center;
    gap: 1rem;
    margin: 0.6rem 0 1.8rem;
    font-size: 0.85rem;
    flex-wrap: wrap;
  }
  .text-area :global(.prose) {
    font-size: calc(1.15rem * var(--writing-zoom, 1));
  }
  .zoom {
    display: inline-flex;
    align-items: center;
    gap: 0.1rem;
  }
  .zoom-level {
    min-width: 3.2rem;
    text-align: center;
    font-variant-numeric: tabular-nums;
  }
  .save-status {
    margin-left: auto;
    color: var(--ink-muted);
  }
  .details {
    display: flex;
    flex-direction: column;
    gap: 0.7rem;
    margin-bottom: 2rem;
    padding: 1rem;
    background: var(--bg-panel);
    border-radius: 8px;
  }
  .details label {
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
    font-size: 0.8rem;
    color: var(--ink-muted);
    flex: 1;
  }
  .row {
    display: flex;
    gap: 1rem;
  }
  .text-area :global(.mention) {
    border-bottom: 1px dotted var(--accent);
    cursor: help;
  }
  .text-area :global(.issue) {
    text-decoration-line: underline;
    text-decoration-style: wavy;
    text-decoration-thickness: 1px;
    text-underline-offset: 3px;
    cursor: pointer;
  }
  .text-area :global(.issue-spelling) {
    text-decoration-color: var(--error);
  }
  .text-area :global(.issue-grammar) {
    text-decoration-color: #3a6fc4;
  }
</style>
