<script lang="ts">
  // Chronologie : l'ordre dans lequel les choses arrivent, distinct de l'ordre de lecture.
  import { api } from './api'
  import { appState, reportError } from './state.svelte'

  type Item =
    | { key: string; kind: 'scene'; title: string; story_time: string | null; reading: number; chapter: string }
    | { key: string; kind: 'event'; title: string; card_type: string; id: string }

  // Toutes les scènes, numérotées dans l'ordre de lecture.
  const scenes = $derived(
    appState.tree.flatMap((c) => c.scenes.map((s) => ({ ...s, chapter: c.title }))).map(
      (s, i): Item => ({ key: s.id, kind: 'scene', title: s.title, story_time: s.story_time, reading: i + 1, chapter: s.chapter }),
    ),
  )
  const events = $derived(
    appState.cards
      .filter((f) => f.card_type === 'events')
      .map((f): Item => ({ key: `card:${f.card_type}/${f.id}`, kind: 'event', title: f.name, card_type: f.card_type, id: f.id })),
  )
  const all = $derived(new Map([...scenes, ...events].map((e) => [e.key, e])))
  const line = $derived((appState.project?.timeline ?? []).map((c) => all.get(c)).filter((e) => e !== undefined))
  const unplaced = $derived([...scenes, ...events].filter((e) => !appState.project?.timeline.includes(e.key)))

  // Une scène est un retour en arrière si une scène postérieure dans l'histoire est lue avant elle.
  const flashbacks = $derived.by(() => {
    const res = new Set<string>()
    let minimum = Infinity
    for (const e of [...line].reverse()) {
      if (e.kind !== 'scene') continue
      if (e.reading > minimum) res.add(e.key)
      minimum = Math.min(minimum, e.reading)
    }
    return res
  })

  let dragged: string | null = null
  let target = $state<number | null>(null)

  async function save(list: string[]) {
    try {
      await api.setTimeline(list)
      if (appState.project) appState.project.timeline = list
    } catch (e) {
      reportError(e)
    }
  }

  function drop(index: number) {
    const key = dragged
    dragged = null
    target = null
    if (!key) return
    const list = [...(appState.project?.timeline ?? [])]
    const previous = list.indexOf(key)
    if (previous >= 0) {
      list.splice(previous, 1)
      if (previous < index) index--
    }
    list.splice(index, 0, key)
    save(list)
  }

  function start(ev: DragEvent, key: string) {
    dragged = key
    ev.dataTransfer?.setData('text/plain', key)
  }

  function end() {
    dragged = null
    target = null
  }

  // Alternatives au glisser-déposer : placer en fin de ligne, monter, descendre.
  function place(key: string) {
    save([...(appState.project?.timeline ?? []), key])
  }

  function move(key: string, delta: -1 | 1) {
    const list = [...(appState.project?.timeline ?? [])]
    const i = list.indexOf(key)
    const j = i + delta
    if (i < 0 || j < 0 || j >= list.length) return
    ;[list[i], list[j]] = [list[j], list[i]]
    save(list)
  }

  function remove(key: string) {
    save((appState.project?.timeline ?? []).filter((c) => c !== key))
  }

  function open(e: Item) {
    if (e.kind === 'scene') {
      appState.selection = { kind: 'scene', id: e.key }
      appState.view = 'writing'
    } else {
      appState.selection = { kind: 'card', card_type: e.card_type, id: e.id }
      appState.view = 'writing'
    }
  }
</script>

<div class="timeline">
  <section class="line" role="list" ondragover={(e) => e.preventDefault()} ondrop={() => drop(target ?? line.length)}>
    <h3>Ordre de l’histoire</h3>
    {#each line as e, i (e.key)}
      <div
        class={['item', e.kind, { before: target === i }]}
        role="listitem"
        draggable="true"
        ondragstart={(ev) => start(ev, e.key)}
        ondragend={end}
        ondragover={(ev) => {
          ev.preventDefault()
          target = i
        }}
        ondblclick={() => open(e)}
      >
        <span class="dot"></span>
        <div class="content">
          <strong>{e.title}</strong>
          {#if e.kind === 'scene'}
            <span class="info">{e.story_time ?? ''}{e.story_time ? ' · ' : ''}lue en n°{e.reading} ({e.chapter})</span>
            {#if flashbacks.has(e.key)}<span class="badge" title="Racontée après des scènes qui se passent plus tard">retour en arrière</span>{/if}
          {:else}
            <span class="info">Événement</span>
          {/if}
        </div>
        <div class="actions">
          <button class="icon" title="Plus tôt dans l’histoire" disabled={i === 0} onclick={() => move(e.key, -1)}>↑</button>
          <button class="icon" title="Plus tard dans l’histoire" disabled={i === line.length - 1} onclick={() => move(e.key, 1)}>↓</button>
          <button class="icon" title="Retirer de la chronologie" onclick={() => remove(e.key)}>×</button>
        </div>
      </div>
    {:else}
      <p class="empty">Glissez ici les scènes et les événements (ou cliquez sur « + »), dans l’ordre où ils se produisent.</p>
    {/each}
    <div class={['end', { before: target === line.length }]} role="presentation" ondragover={(ev) => { ev.preventDefault(); target = line.length }}></div>
  </section>

  <aside class="unplaced">
    <h3>À placer</h3>
    {#each unplaced as e (e.key)}
      <div
        class="card {e.kind}"
        role="listitem"
        draggable="true"
        ondragstart={(ev) => start(ev, e.key)}
        ondragend={end}
        ondblclick={() => open(e)}
      >
        <div class="content">
          <strong>{e.title}</strong>
          <span class="info">{e.kind === 'scene' ? `n°${e.reading} · ${e.chapter}` : 'Événement (fiche)'}</span>
        </div>
        <button class="icon" title="Placer à la fin de la chronologie" onclick={() => place(e.key)}>+</button>
      </div>
    {:else}
      <p class="empty">Tout est placé.</p>
    {/each}
    <p class="help">Les événements sont les fiches de la catégorie « Événements » : utiles pour ce qui se passe hors champ.</p>
  </aside>
</div>

<style>
  .timeline {
    display: grid;
    grid-template-columns: 1fr 280px;
    gap: 2rem;
    padding: 1.5rem 2rem;
    min-height: 100%;
  }
  h3 {
    font-size: 0.8rem;
    text-transform: uppercase;
    letter-spacing: 0.08em;
    color: var(--ink-muted);
    margin: 0 0 1rem;
  }
  .line {
    position: relative;
    padding-left: 1rem;
  }
  .item {
    display: flex;
    align-items: flex-start;
    gap: 0.8rem;
    padding: 0.5rem 0.4rem;
    border-left: 2px solid var(--border);
    margin-left: 0.3rem;
    cursor: grab;
    border-radius: 0 6px 6px 0;
  }
  .item:hover {
    background: var(--hover);
  }
  .item.before,
  .end.before {
    box-shadow: 0 -3px 0 var(--accent);
  }
  .end {
    height: 3rem;
  }
  .dot {
    width: 10px;
    height: 10px;
    border-radius: 50%;
    background: var(--accent);
    margin-left: -1.15rem;
    margin-top: 0.35rem;
    flex-shrink: 0;
  }
  .event .dot {
    background: var(--paper);
    border: 2px solid var(--accent);
  }
  .content {
    flex: 1;
    display: flex;
    flex-direction: column;
  }
  .info,
  .empty,
  .help {
    font-size: 0.75rem;
    color: var(--ink-muted);
  }
  .badge {
    align-self: flex-start;
    margin-top: 0.2rem;
    font-size: 0.65rem;
    background: color-mix(in srgb, var(--status-to-review) 30%, transparent);
    border-radius: 4px;
    padding: 0.05rem 0.4rem;
  }
  .unplaced {
    display: flex;
    flex-direction: column;
    gap: 0.4rem;
  }
  .actions {
    display: flex;
    gap: 0.1rem;
  }
  .card {
    display: flex;
    align-items: flex-start;
    gap: 0.4rem;
    background: var(--paper);
    border: 1px solid var(--border);
    border-radius: 6px;
    padding: 0.45rem 0.6rem;
    cursor: grab;
    font-size: 0.85rem;
  }
  .card.event {
    border-style: dashed;
  }
</style>
