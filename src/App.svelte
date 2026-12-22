<script lang="ts">
  import { api } from './lib/api'
  import Home from './lib/Home.svelte'
  import Assistant from './lib/Assistant.svelte'
  import DictionaryPanel from './lib/DictionaryPanel.svelte'
  import CardEditor from './lib/CardEditor.svelte'
  import SceneEditor from './lib/SceneEditor.svelte'
  import Navigator from './lib/Navigator.svelte'
  import Presence from './lib/Presence.svelte'
  import SettingsDialog from './lib/SettingsDialog.svelte'
  import TimelineView from './lib/TimelineView.svelte'
  import BoardView from './lib/BoardView.svelte'
  import ResizeHandle from './lib/ResizeHandle.svelte'
  import { clampPanelWidth, loadPanelWidth, savePanelWidth, type Side } from './lib/panels'
  import { save } from '@tauri-apps/plugin-dialog'
  import { appState, formatNumber, reportError } from './lib/state.svelte'
  import type { ExportFormat, ProjectInfo, View } from './lib/types'

  let settingsOpen = $state(false)
  let exportMenu = $state(false)
  let exportStatus = $state('')
  let rightTab = $state<'assistant' | 'dictionary'>('assistant')
  let panelWidths = $state({ left: loadPanelWidth('left'), right: loadPanelWidth('right') })

  function resizePanel(side: Side, width: number) {
    const other = side === 'left' ? panelWidths.right : panelWidths.left
    panelWidths[side] = clampPanelWidth(side, width, window.innerWidth - other)
  }

  // Fenêtre rétrécie : les colonnes cèdent la place pour garder la zone d'écriture.
  function windowResized() {
    resizePanel('left', panelWidths.left)
    resizePanel('right', panelWidths.right)
  }

  api.readSettings().then((r) => {
    appState.settings = r
  }, reportError)

  const VIEWS: [View, string][] = [
    ['writing', 'Écriture'],
    ['board', 'Tableau'],
    ['timeline', 'Chronologie'],
  ]

  const FORMATS: { format: ExportFormat; label: string; extension: string; filter: string }[] = [
    { format: 'pdf', label: 'PDF (format roman)', extension: 'pdf', filter: 'PDF' },
    { format: 'epub', label: 'EPUB (liseuse)', extension: 'epub', filter: 'EPUB' },
    { format: 'docx', label: 'Word (mise en page roman)', extension: 'docx', filter: 'Word' },
    { format: 'manuscript', label: 'Manuscrit pour éditeur (Word)', extension: 'docx', filter: 'Word' },
    { format: 'markdown', label: 'Markdown (un seul fichier)', extension: 'md', filter: 'Markdown' },
  ]

  async function exportNovel(f: (typeof FORMATS)[number]) {
    exportMenu = false
    if (!appState.project) return
    const suffix = f.format === 'manuscript' ? ' - manuscrit' : ''
    const destination = await save({
      title: 'Exporter le roman',
      defaultPath: `${appState.project.title}${suffix}.${f.extension}`,
      filters: [{ name: f.filter, extensions: [f.extension] }],
    })
    if (!destination) return
    exportStatus = `Export ${f.label}…`
    try {
      await api.exportNovel(f.format, destination)
      exportStatus = `Exporté : ${destination}`
      setTimeout(() => (exportStatus = ''), 5000)
    } catch (e) {
      exportStatus = ''
      reportError(e)
    }
  }

  async function refresh() {
    try {
      const [tree, cards, stats] = await Promise.all([
        api.tree(),
        api.listCards(),
        api.novelStats(),
      ])
      appState.tree = tree
      appState.cards = cards
      appState.novelStats = stats
    } catch (e) {
      reportError(e)
    }
  }

  async function opened(p: ProjectInfo) {
    appState.project = p
    appState.selection = null
    await refresh()
    const first = appState.tree.flatMap((c) => c.scenes)[0]
    if (first) appState.selection = { kind: 'scene', id: first.id }
  }

  function close() {
    appState.selection = null
    appState.view = 'writing'
    appState.project = null
  }

  const pages = (f: number) => f.toLocaleString('fr-FR', { maximumFractionDigits: 1 })
</script>

<svelte:window onresize={windowResized} />

{#if !appState.project}
  <Home onOpen={opened} />
{:else}
  <div class="workspace" style:--left-width="{panelWidths.left}px" style:--right-width="{panelWidths.right}px">
    <header class="header">
      <button class="link" onclick={close} title="Revenir à l’accueil">←</button>
      <strong>{appState.project.title}</strong>
      {#if appState.project.author}<span class="author">{appState.project.author}</span>{/if}
      <nav class="views">
        {#each VIEWS as [v, label] (v)}
          <button class={{ active: appState.view === v }} onclick={() => (appState.view = v)}>{label}</button>
        {/each}
      </nav>
      <div class="menu">
        <button onclick={() => (exportMenu = !exportMenu)}>Exporter ▾</button>
        {#if exportMenu}
          <ul class="dropdown">
            {#each FORMATS as f (f.format)}
              <li><button onclick={() => exportNovel(f)}>{f.label}</button></li>
            {/each}
          </ul>
        {/if}
      </div>
      <button onclick={() => (settingsOpen = true)} title="Réglages">Réglages</button>
    </header>

    <aside class="left">
      <Navigator {refresh} />
      <ResizeHandle side="left" width={panelWidths.left} resize={(w) => resizePanel('left', w)} done={() => savePanelWidth('left', panelWidths.left)} />
    </aside>

    <main class="center">
      {#if appState.view === 'board'}
        <BoardView {refresh} />
      {:else if appState.view === 'timeline'}
        <TimelineView />
      {:else if appState.selection?.kind === 'scene'}
        {#key appState.selection.id}
          <SceneEditor id={appState.selection.id} {refresh} />
        {/key}
      {:else if appState.selection?.kind === 'card'}
        {#key appState.selection.card_type + '/' + appState.selection.id}
          <CardEditor cardType={appState.selection.card_type} id={appState.selection.id} {refresh} />
        {/key}
      {:else}
        <div class="placeholder">
          {#if appState.tree.length === 0}
            <p>Commencez par créer un chapitre dans la colonne de gauche.</p>
          {:else}
            <p>Choisissez une scène ou une fiche.</p>
          {/if}
        </div>
      {/if}
    </main>

    <aside class="right">
      <ResizeHandle side="right" width={panelWidths.right} resize={(w) => resizePanel('right', w)} done={() => savePanelWidth('right', panelWidths.right)} />
      <Presence />
      <div class="tabs" role="tablist">
        <button role="tab" aria-selected={rightTab === 'assistant'} class={{ active: rightTab === 'assistant' }} onclick={() => (rightTab = 'assistant')}>Assistant</button>
        <button role="tab" aria-selected={rightTab === 'dictionary'} class={{ active: rightTab === 'dictionary' }} onclick={() => (rightTab = 'dictionary')}>Dictionnaire</button>
      </div>
      <!-- Les deux panneaux restent montés : la conversation de l'assistant n'est pas perdue. -->
      <div class="tab-panel" role="tabpanel" hidden={rightTab !== 'assistant'}>
        <Assistant />
      </div>
      <div class="tab-panel" role="tabpanel" hidden={rightTab !== 'dictionary'}>
        <DictionaryPanel active={rightTab === 'dictionary'} openSettings={() => (settingsOpen = true)} />
      </div>
    </aside>

    <footer class="footer">
      {#if appState.sceneStats}
        <span>Scène : {formatNumber(appState.sceneStats.words)} mots · {formatNumber(appState.sceneStats.characters)} signes · {pages(appState.sceneStats.standard_pages)} feuillets</span>
      {/if}
      {#if exportStatus}<span>{exportStatus}</span>{/if}
      {#if appState.novelStats}
        <span class="total">Roman : {formatNumber(appState.novelStats.words)} mots · {pages(appState.novelStats.standard_pages)} feuillets</span>
      {/if}
    </footer>
  </div>
{/if}

{#if settingsOpen}
  <SettingsDialog close={() => (settingsOpen = false)} />
{/if}

{#if appState.error}
  <div class="alert" role="alert">{appState.error}</div>
{/if}

<style>
  .workspace {
    display: grid;
    grid-template-columns: var(--left-width, 260px) minmax(0, 1fr) var(--right-width, 320px);
    grid-template-rows: auto 1fr auto;
    grid-template-areas:
      'header header header'
      'left center right'
      'footer footer footer';
    height: 100vh;
  }
  .header {
    grid-area: header;
    display: flex;
    align-items: center;
    gap: 0.8rem;
    padding: 0.5rem 1rem;
    border-bottom: 1px solid var(--border);
    background: var(--bg-panel);
  }
  .header strong {
    font-family: var(--font-text);
    font-weight: 600;
  }
  .author {
    color: var(--ink-muted);
    font-size: 0.85rem;
  }
  .views {
    margin-left: auto;
    display: flex;
    border: 1px solid var(--border);
    border-radius: 6px;
    overflow: hidden;
  }
  .views button {
    border: none;
    border-radius: 0;
    padding: 0.25rem 0.8rem;
    font-size: 0.85rem;
  }
  .views button.active {
    background: var(--selection);
  }
  .header > button,
  .menu > button {
    font-size: 0.85rem;
    padding: 0.25rem 0.7rem;
  }
  .menu {
    position: relative;
  }
  .dropdown {
    position: absolute;
    right: 0;
    top: calc(100% + 4px);
    z-index: 5;
    list-style: none;
    margin: 0;
    padding: 0.3rem;
    background: var(--paper);
    border: 1px solid var(--border);
    border-radius: 8px;
    box-shadow: 0 6px 24px rgb(0 0 0 / 0.12);
    min-width: 240px;
  }
  .dropdown button {
    width: 100%;
    text-align: left;
    border: none;
    background: none;
  }
  .dropdown button:hover {
    background: var(--hover);
  }
  .left {
    grid-area: left;
    position: relative;
    min-width: 0;
    min-height: 0;
  }
  .center {
    grid-area: center;
    overflow-y: auto;
    background: var(--paper);
  }
  .right {
    grid-area: right;
    position: relative;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 1.5rem;
    padding: 1rem;
    border-left: 1px solid var(--border);
    background: var(--bg-panel);
    min-height: 0;
  }
  .tabs {
    display: flex;
    border: 1px solid var(--border);
    border-radius: 6px;
    overflow: hidden;
    margin-bottom: -0.6rem;
  }
  .tabs button {
    flex: 1;
    border: none;
    border-radius: 0;
    padding: 0.25rem 0.8rem;
    font-size: 0.85rem;
  }
  .tabs button.active {
    background: var(--selection);
  }
  .tab-panel {
    display: flex;
    flex-direction: column;
    flex: 1;
    min-height: 0;
  }
  .tab-panel[hidden] {
    display: none;
  }
  .footer {
    grid-area: footer;
    display: flex;
    gap: 2rem;
    padding: 0.35rem 1rem;
    font-size: 0.75rem;
    color: var(--ink-muted);
    border-top: 1px solid var(--border);
    background: var(--bg-panel);
  }
  .total {
    margin-left: auto;
  }
  .placeholder {
    display: grid;
    place-items: center;
    height: 100%;
    color: var(--ink-muted);
    font-family: var(--font-text);
    font-style: italic;
  }
  .alert {
    position: fixed;
    bottom: 2.5rem;
    left: 50%;
    transform: translateX(-50%);
    background: var(--error);
    color: white;
    padding: 0.6rem 1.2rem;
    border-radius: 8px;
    max-width: 70vw;
    font-size: 0.85rem;
  }
</style>
