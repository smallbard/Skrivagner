<script lang="ts">
  // Tableau de liège : une colonne par chapitre, une carte par scène, déplaçables.
  import { api } from './api'
  import { appState, formatNumber, reportError } from './state.svelte'
  import { STATUS_LABELS } from './types'

  let { refresh }: { refresh: () => Promise<void> } = $props()

  let dragged: string | null = null
  let target = $state<{ chapter: string; index: number } | null>(null)

  const characterName = (id: string | null) =>
    id ? (appState.cards.find((f) => f.card_type === 'characters' && f.id === id)?.name ?? id) : null

  async function drop(chapter: string, index: number) {
    const id = dragged
    dragged = null
    target = null
    if (!id) return
    try {
      await api.moveScene(id, chapter, index)
      await refresh()
    } catch (e) {
      reportError(e)
    }
  }

  function open(id: string) {
    appState.selection = { kind: 'scene', id }
    appState.view = 'writing'
  }
</script>

<div class="board">
  {#each appState.tree as chapter (chapter.id)}
    <section
      class="column"
      role="list"
      ondragover={(e) => {
        e.preventDefault()
        if (!target || target.chapter !== chapter.id) target = { chapter: chapter.id, index: chapter.scenes.length }
      }}
      ondrop={() => target && drop(target.chapter, target.index)}
    >
      <h3>{chapter.title} <span class="count">{formatNumber(chapter.scenes.reduce((n, s) => n + s.words, 0))} mots</span></h3>
      {#each chapter.scenes as s, i (s.id)}
        <article
          class={['card', s.status, { before: target?.chapter === chapter.id && target.index === i }]}
          role="listitem"
          draggable="true"
          ondragstart={(ev) => {
            dragged = s.id
            ev.dataTransfer?.setData('text/plain', s.id)
          }}
          ondragend={() => (target = null)}
          ondragover={(e) => {
            e.preventDefault()
            e.stopPropagation()
            target = { chapter: chapter.id, index: i }
          }}
          ondblclick={() => open(s.id)}
        >
          <h4>{s.title}</h4>
          {#if s.summary}<p class="summary">{s.summary}</p>{:else}<p class="summary empty">Pas de résumé</p>{/if}
          <footer>
            <span class="status">{STATUS_LABELS[s.status]}</span>
            {#if s.point_of_view}<span>👁 {characterName(s.point_of_view)}</span>{/if}
            {#if s.story_time}<span>⌚ {s.story_time}</span>{/if}
            <span class="words">{formatNumber(s.words)} mots</span>
          </footer>
        </article>
      {/each}
      {#if target?.chapter === chapter.id && target.index === chapter.scenes.length}
        <div class="marker"></div>
      {/if}
    </section>
  {:else}
    <p class="empty">Aucun chapitre pour l’instant.</p>
  {/each}
</div>
<p class="help">Glissez les cartes pour réorganiser le récit ; double-cliquez pour ouvrir une scène. Le résumé se renseigne dans l’éditeur de scène.</p>

<style>
  .board {
    display: flex;
    gap: 1rem;
    padding: 1.5rem;
    overflow-x: auto;
    align-items: flex-start;
    min-height: calc(100% - 3rem);
    background: color-mix(in srgb, #b08a5a 12%, var(--bg));
  }
  .column {
    flex: 0 0 260px;
    display: flex;
    flex-direction: column;
    gap: 0.6rem;
    padding-bottom: 2rem;
  }
  h3 {
    font-family: var(--font-text);
    font-weight: 600;
    font-size: 1rem;
    margin: 0 0 0.3rem;
  }
  .count {
    font-family: var(--font-ui);
    font-weight: 400;
    font-size: 0.7rem;
    color: var(--ink-muted);
  }
  .card {
    background: var(--paper);
    border-radius: 4px;
    padding: 0.7rem 0.8rem;
    box-shadow: 0 1px 3px rgb(0 0 0 / 0.12);
    border-top: 3px solid var(--status-draft);
    cursor: grab;
  }
  .card.to_review {
    border-top-color: var(--status-to-review);
  }
  .card.done {
    border-top-color: var(--status-done);
  }
  .card.before {
    box-shadow: 0 -3px 0 var(--accent), 0 1px 3px rgb(0 0 0 / 0.12);
  }
  .marker {
    height: 3px;
    background: var(--accent);
  }
  h4 {
    margin: 0 0 0.3rem;
    font-size: 0.95rem;
  }
  .summary {
    font-family: var(--font-text);
    font-size: 0.85rem;
    margin: 0 0 0.5rem;
    display: -webkit-box;
    -webkit-line-clamp: 5;
    line-clamp: 5;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .empty,
  .help {
    color: var(--ink-muted);
    font-style: italic;
  }
  .help {
    font-size: 0.75rem;
    padding: 0 1.5rem;
  }
  footer {
    display: flex;
    flex-wrap: wrap;
    gap: 0.2rem 0.6rem;
    font-size: 0.7rem;
    color: var(--ink-muted);
  }
  .words {
    margin-left: auto;
  }
</style>
