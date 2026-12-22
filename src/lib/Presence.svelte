<script lang="ts">
  // Les éléments du roman présents dans la scène en cours.
  import { api, debounce } from './api'
  import { appState, typeLabel } from './state.svelte'
  import type { Mention } from './types'

  let mentions = $state<Mention[]>([])

  const detect = debounce(async (text: string) => {
    try {
      mentions = await api.mentions(text)
    } catch {
      mentions = []
    }
  }, 600)

  $effect(() => {
    // Recalcule quand le texte ou les fiches changent.
    const text = appState.scene?.text ?? ''
    void appState.cards
    detect(text)
  })
</script>

<section>
  <h2>Dans cette scène</h2>
  {#if !appState.scene}
    <p class="empty">—</p>
  {:else if mentions.length === 0}
    <p class="empty">Aucun élément repéré. Créez des fiches : leurs noms seront détectés dans le texte.</p>
  {:else}
    <ul>
      {#each mentions as m (m.card_type + m.id)}
        <li>
          <button class="link" onclick={() => (appState.selection = { kind: 'card', card_type: m.card_type, id: m.id })}>
            {m.name}
          </button>
          <span class="type">{typeLabel(m.card_type)}</span>
          <span class="count">{m.occurrences}</span>
        </li>
      {/each}
    </ul>
  {/if}
</section>

<style>
  h2 {
    font-size: 0.8rem;
    text-transform: uppercase;
    letter-spacing: 0.08em;
    color: var(--ink-muted);
    margin: 0 0 0.6rem;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  li {
    display: flex;
    align-items: baseline;
    gap: 0.5rem;
    padding: 0.15rem 0;
  }
  .type {
    font-size: 0.7rem;
    color: var(--ink-muted);
    flex: 1;
  }
  .count {
    font-size: 0.75rem;
    color: var(--ink-muted);
  }
  .empty {
    font-size: 0.75rem;
    color: var(--ink-muted);
  }
</style>
