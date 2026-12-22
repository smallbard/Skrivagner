<script lang="ts">
  // Les éléments du roman présents dans la scène en cours.
  import { api, differer } from './api'
  import { etat, libelleType } from './etat.svelte'
  import type { Mention } from './types'

  let mentions = $state<Mention[]>([])

  const detecter = differer(async (texte: string) => {
    try {
      mentions = await api.mentions(texte)
    } catch {
      mentions = []
    }
  }, 600)

  $effect(() => {
    // Recalcule quand le texte ou les fiches changent.
    const texte = etat.scene?.texte ?? ''
    void etat.fiches
    detecter(texte)
  })
</script>

<section>
  <h2>Dans cette scène</h2>
  {#if !etat.scene}
    <p class="vide">—</p>
  {:else if mentions.length === 0}
    <p class="vide">Aucun élément repéré. Créez des fiches : leurs noms seront détectés dans le texte.</p>
  {:else}
    <ul>
      {#each mentions as m (m.type_fiche + m.id)}
        <li>
          <button class="lien" onclick={() => (etat.selection = { genre: 'fiche', type_fiche: m.type_fiche, id: m.id })}>
            {m.nom}
          </button>
          <span class="type">{libelleType(m.type_fiche)}</span>
          <span class="nb">{m.occurrences}</span>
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
    color: var(--encre-pale);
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
    color: var(--encre-pale);
    flex: 1;
  }
  .nb {
    font-size: 0.75rem;
    color: var(--encre-pale);
  }
  .vide {
    font-size: 0.75rem;
    color: var(--encre-pale);
  }
</style>
