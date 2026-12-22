<script lang="ts">
  import { onDestroy } from 'svelte'
  import { api, debounce } from './api'
  import Editor from './Editor.svelte'
  import { typeLabel, reportError } from './state.svelte'
  import type { Card } from './types'

  let { cardType, id, refresh }: { cardType: string; id: string; refresh: () => Promise<void> } =
    $props()

  let card = $state<Card | null>(null)
  let aliases = $state('')
  let newField = $state('')
  let saved = $state(true)

  async function load() {
    try {
      card = await api.readCard(cardType, id)
      aliases = card.meta.aliases.join(', ')
    } catch (e) {
      reportError(e)
    }
  }
  load()

  const save = debounce(async () => {
    if (!card) return
    card.meta.aliases = aliases
      .split(',')
      .map((a) => a.trim())
      .filter(Boolean)
    try {
      await api.writeCard($state.snapshot(card))
      saved = true
      await refresh()
    } catch (e) {
      reportError(e)
    }
  }, 800)

  function modified() {
    saved = false
    save()
  }

  function addField() {
    const name = newField.trim()
    if (!card || !name || name in card.meta.fields) return
    card.meta.fields[name] = ''
    newField = ''
    modified()
  }

  function removeField(name: string) {
    if (!card) return
    delete card.meta.fields[name]
    modified()
  }

  function autoHeight(el: HTMLTextAreaElement) {
    const adjust = () => {
      el.style.height = 'auto'
      el.style.height = el.scrollHeight + 'px'
    }
    adjust()
    el.addEventListener('input', adjust)
    return () => el.removeEventListener('input', adjust)
  }

  onDestroy(() => {
    if (!saved) save.now()
  })
</script>

{#if card}
  <article class="card">
    <p class="category">{typeLabel(card.card_type)}</p>
    <input class="title" bind:value={card.meta.name} oninput={modified} />
    <label class="aliases">
      Aussi appelé
      <input bind:value={aliases} oninput={modified} placeholder="Surnoms, titres, diminutifs… séparés par des virgules" />
    </label>
    <p class="help">Le nom et ces alias servent à repérer l’élément dans le texte.</p>

    <dl>
      {#each Object.keys(card.meta.fields) as name (name)}
        <div class="field">
          <dt>
            {name}
            <button class="icon" title="Retirer ce champ" onclick={() => removeField(name)}>×</button>
          </dt>
          <dd><textarea rows="1" {@attach autoHeight} bind:value={card.meta.fields[name]} oninput={modified}></textarea></dd>
        </div>
      {/each}
    </dl>
    <form
      class="new-field"
      onsubmit={(e) => {
        e.preventDefault()
        addField()
      }}
    >
      <input bind:value={newField} placeholder="Ajouter un champ…" />
    </form>

    <h3>Notes</h3>
    <div class="notes">
      <Editor
        content={card.notes}
        onChange={(md) => {
          if (card) card.notes = md
          modified()
        }}
        placeholder="Tout ce que vous savez de cet élément…"
      />
    </div>
    <p class="save-status">{saved ? 'Enregistré' : 'Modifications…'}</p>
  </article>
{/if}

<style>
  .card {
    max-width: 42rem;
    margin: 0 auto;
    padding: 2.5rem 2rem 20vh;
  }
  .category {
    text-transform: uppercase;
    letter-spacing: 0.08em;
    font-size: 0.75rem;
    color: var(--accent);
    margin: 0;
  }
  .title {
    width: 100%;
    font-family: var(--font-text);
    font-size: 1.9rem;
    border: none;
    background: none;
    padding: 0;
    outline: none;
  }
  .aliases {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    margin-top: 0.8rem;
    font-size: 0.85rem;
    color: var(--ink-muted);
  }
  .aliases input {
    flex: 1;
  }
  .help {
    font-size: 0.75rem;
    color: var(--ink-muted);
    margin: 0.3rem 0 1.5rem;
  }
  dl {
    margin: 0;
  }
  .field {
    display: grid;
    grid-template-columns: 9rem 1fr;
    gap: 1rem;
    padding: 0.4rem 0;
    border-bottom: 1px solid var(--border);
  }
  dt {
    font-size: 0.85rem;
    color: var(--ink-muted);
    padding-top: 0.4rem;
    display: flex;
    justify-content: space-between;
  }
  dt .icon {
    visibility: hidden;
  }
  .field:hover dt .icon {
    visibility: visible;
  }
  dd {
    margin: 0;
  }
  dd textarea {
    width: 100%;
    border: none;
    background: none;
    resize: none;
    font-family: var(--font-text);
    font-size: 1rem;
    overflow: hidden;
  }
  .new-field input {
    margin-top: 0.6rem;
    border-style: dashed;
    width: 9rem;
  }
  h3 {
    margin: 2rem 0 0.6rem;
    font-size: 0.85rem;
    color: var(--ink-muted);
    font-weight: 600;
  }
  .notes {
    font-family: var(--font-text);
    min-height: 8rem;
  }
  .save-status {
    font-size: 0.75rem;
    color: var(--ink-muted);
    text-align: right;
  }
</style>
