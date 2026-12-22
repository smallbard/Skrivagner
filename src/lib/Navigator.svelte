<script lang="ts">
  // Colonne de gauche : plan du récit et fiches.
  import { ask } from '@tauri-apps/plugin-dialog'
  import { api } from './api'
  import { appState, formatNumber, reportError } from './state.svelte'
  import { STATUS_LABELS } from './types'

  let { refresh }: { refresh: () => Promise<void> } = $props()

  type Editing =
    | { kind: 'chapter' }
    | { kind: 'scene'; chapter: string }
    | { kind: 'rename'; chapter: string }
    | { kind: 'card'; type: string }
    | { kind: 'type' }
  let editing = $state<Editing | null>(null)
  let value = $state('')
  let tab = $state<'story' | 'cards'>('story')
  let openTypes = $state<Record<string, boolean>>({})
  let dragged: string | null = null

  function start(s: Editing, initial = '') {
    editing = s
    value = initial
  }

  function focusOnMount(el: HTMLInputElement) {
    el.focus()
    el.select()
  }

  async function submit() {
    const s = editing
    const text = value.trim()
    editing = null
    if (!s || !text) return
    try {
      switch (s.kind) {
        case 'chapter':
          await api.addChapter(text)
          break
        case 'scene': {
          const id = await api.addScene(s.chapter, text)
          appState.selection = { kind: 'scene', id }
          break
        }
        case 'rename':
          await api.renameChapter(s.chapter, text)
          break
        case 'card': {
          const f = await api.createCard(s.type, text)
          appState.selection = { kind: 'card', card_type: f.card_type, id: f.id }
          break
        }
        case 'type': {
          await api.addCardType(text, ['description'])
          appState.project = await api.projectInfo()
          break
        }
      }
      await refresh()
    } catch (e) {
      reportError(e)
    }
  }

  function onKeydown(e: KeyboardEvent) {
    if (e.key === 'Enter') submit()
    if (e.key === 'Escape') editing = null
  }

  async function deleteChapter(id: string, title: string, sceneCount: number) {
    const msg = sceneCount
      ? `Supprimer « ${title} » et ses ${sceneCount} scène(s) ? Elles seront placées dans le dossier corbeille du roman.`
      : `Supprimer « ${title} » ?`
    if (!(await ask(msg, { title: 'Supprimer le chapitre', kind: 'warning' }))) return
    try {
      await api.deleteChapter(id)
      await refresh()
    } catch (e) {
      reportError(e)
    }
  }

  async function deleteScene(id: string, title: string) {
    if (!(await ask(`Placer la scène « ${title} » dans la corbeille ?`, { title: 'Supprimer', kind: 'warning' })))
      return
    try {
      if (appState.selection?.kind === 'scene' && appState.selection.id === id) appState.selection = null
      await api.deleteScene(id)
      await refresh()
    } catch (e) {
      reportError(e)
    }
  }

  async function deleteCard(type: string, id: string, name: string) {
    if (!(await ask(`Placer la fiche « ${name} » dans la corbeille ?`, { title: 'Supprimer', kind: 'warning' })))
      return
    try {
      const sel = appState.selection
      if (sel?.kind === 'card' && sel.id === id && sel.card_type === type) appState.selection = null
      await api.deleteCard(type, id)
      await refresh()
    } catch (e) {
      reportError(e)
    }
  }

  async function drop(chapter: string, index: number) {
    const id = dragged
    dragged = null
    if (!id) return
    try {
      await api.moveScene(id, chapter, index)
      await refresh()
    } catch (e) {
      reportError(e)
    }
  }

  const cardsOf = (type: string) => appState.cards.filter((f) => f.card_type === type)
  const isSelected = (id: string) => appState.selection?.kind === 'scene' && appState.selection.id === id
</script>

<nav class="navigator">
  <div class="tabs">
    <button class={{ active: tab === 'story' }} onclick={() => (tab = 'story')}>Récit</button>
    <button class={{ active: tab === 'cards' }} onclick={() => (tab = 'cards')}>Fiches</button>
  </div>

  {#if tab === 'story'}
    <div class="list">
      {#each appState.tree as chapter (chapter.id)}
        <section class="chapter">
          <header
            role="group"
            ondragover={(e) => e.preventDefault()}
            ondrop={() => drop(chapter.id, chapter.scenes.length)}
          >
            {#if editing?.kind === 'rename' && editing.chapter === chapter.id}
              <input bind:value={value} onkeydown={onKeydown} onblur={submit} {@attach focusOnMount} />
            {:else}
              <span
                class="chapter-title"
                role="button"
                tabindex="0"
                title="Double-cliquer pour renommer"
                ondblclick={() => start({ kind: 'rename', chapter: chapter.id }, chapter.title)}
              >{chapter.title}</span>
              <span class="actions">
                <button class="icon" title="Nouvelle scène" onclick={() => start({ kind: 'scene', chapter: chapter.id })}>+</button>
                <button class="icon" title="Supprimer le chapitre" onclick={() => deleteChapter(chapter.id, chapter.title, chapter.scenes.length)}>×</button>
              </span>
            {/if}
          </header>
          <ul>
            {#each chapter.scenes as scene, i (scene.id)}
              <li
                class={{ selected: isSelected(scene.id) }}
                draggable="true"
                ondragstart={(ev) => {
                  dragged = scene.id
                  ev.dataTransfer?.setData('text/plain', scene.id)
                }}
                ondragover={(e) => e.preventDefault()}
                ondrop={(e) => {
                  e.stopPropagation()
                  drop(chapter.id, i)
                }}
              >
                <button class="scene" onclick={() => (appState.selection = { kind: 'scene', id: scene.id })}>
                  <span class="dot {scene.status}" title={STATUS_LABELS[scene.status]}></span>
                  <span class="name">{scene.title}</span>
                  <span class="words">{formatNumber(scene.words)}</span>
                </button>
                <button class="icon actions" title="Supprimer la scène" onclick={() => deleteScene(scene.id, scene.title)}>×</button>
              </li>
            {/each}
            {#if editing?.kind === 'scene' && editing.chapter === chapter.id}
              <li><input placeholder="Titre de la scène" bind:value={value} onkeydown={onKeydown} onblur={submit} {@attach focusOnMount} /></li>
            {/if}
          </ul>
        </section>
      {/each}

      {#if editing?.kind === 'chapter'}
        <input placeholder="Titre du chapitre" bind:value={value} onkeydown={onKeydown} onblur={submit} {@attach focusOnMount} />
      {:else}
        <button class="add" onclick={() => start({ kind: 'chapter' }, `Chapitre ${appState.tree.length + 1}`)}>+ Nouveau chapitre</button>
      {/if}
    </div>
  {:else}
    <div class="list">
      {#each appState.project?.card_types ?? [] as t (t.id)}
        <section class="chapter">
          <header>
            <button class="chapter-title link" onclick={() => (openTypes[t.id] = !(openTypes[t.id] ?? true))}>
              {(openTypes[t.id] ?? true) ? '▾' : '▸'} {t.label} <span class="words">{cardsOf(t.id).length}</span>
            </button>
            <span class="actions">
              <button class="icon" title="Nouvelle fiche" onclick={() => { openTypes[t.id] = true; start({ kind: 'card', type: t.id }) }}>+</button>
            </span>
          </header>
          {#if openTypes[t.id] ?? true}
            <ul>
              {#each cardsOf(t.id) as f (f.id)}
                <li class={{ selected: appState.selection?.kind === 'card' && appState.selection.id === f.id && appState.selection.card_type === t.id }}>
                  <button class="scene" onclick={() => (appState.selection = { kind: 'card', card_type: t.id, id: f.id })}>
                    <span class="name">{f.name}</span>
                  </button>
                  <button class="icon actions" title="Supprimer la fiche" onclick={() => deleteCard(t.id, f.id, f.name)}>×</button>
                </li>
              {/each}
              {#if editing?.kind === 'card' && editing.type === t.id}
                <li><input placeholder="Nom" bind:value={value} onkeydown={onKeydown} onblur={submit} {@attach focusOnMount} /></li>
              {/if}
            </ul>
          {/if}
        </section>
      {/each}
      {#if editing?.kind === 'type'}
        <input placeholder="Nom de la catégorie (ex. Sortilèges)" bind:value={value} onkeydown={onKeydown} onblur={submit} {@attach focusOnMount} />
      {:else}
        <button class="add" onclick={() => start({ kind: 'type' })}>+ Nouvelle catégorie</button>
      {/if}
    </div>
  {/if}
</nav>

<style>
  .navigator {
    display: flex;
    flex-direction: column;
    height: 100%;
    background: var(--bg-panel);
    border-right: 1px solid var(--border);
  }
  .tabs {
    display: flex;
    border-bottom: 1px solid var(--border);
  }
  .tabs button {
    flex: 1;
    border: none;
    border-radius: 0;
    background: none;
    padding: 0.7rem;
    color: var(--ink-muted);
    border-bottom: 2px solid transparent;
  }
  .tabs button.active {
    color: var(--ink);
    border-bottom-color: var(--accent);
  }
  .list {
    overflow-y: auto;
    padding: 0.6rem;
    flex: 1;
  }
  .chapter {
    margin-bottom: 0.8rem;
  }
  header {
    display: flex;
    align-items: center;
    gap: 0.3rem;
    padding: 0.2rem 0.3rem;
  }
  .chapter-title {
    flex: 1;
    font-weight: 600;
    font-size: 0.85rem;
    text-align: left;
    cursor: default;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  li {
    display: flex;
    align-items: center;
    border-radius: 6px;
  }
  li:hover,
  header:hover {
    background: var(--hover);
  }
  li.selected {
    background: var(--selection);
  }
  .actions {
    visibility: hidden;
    display: flex;
  }
  li:hover .actions,
  header:hover .actions {
    visibility: visible;
  }
  .scene {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 0.5rem;
    border: none;
    background: none;
    padding: 0.35rem 0.5rem 0.35rem 1rem;
    text-align: left;
    min-width: 0;
  }
  .name {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .words {
    font-size: 0.75rem;
    color: var(--ink-muted);
    font-weight: 400;
  }
  .dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    flex-shrink: 0;
  }
  .dot.draft {
    background: var(--status-draft);
  }
  .dot.to_review {
    background: var(--status-to-review);
  }
  .dot.done {
    background: var(--status-done);
  }
  input {
    width: 100%;
    margin: 0.2rem 0;
  }
  .add {
    width: 100%;
    border-style: dashed;
    background: none;
    color: var(--ink-muted);
  }
</style>
