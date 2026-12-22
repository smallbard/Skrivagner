<script lang="ts">
  // Tableau de liège : une colonne par chapitre, une carte par scène, déplaçables.
  import { api } from './api'
  import { etat, formaterNombre, signalerErreur } from './etat.svelte'
  import { LIBELLES_STATUT } from './types'

  let { rafraichir }: { rafraichir: () => Promise<void> } = $props()

  let glisse: string | null = null
  let cible = $state<{ chapitre: string; index: number } | null>(null)

  const nomPersonnage = (id: string | null) =>
    id ? (etat.fiches.find((f) => f.type_fiche === 'personnages' && f.id === id)?.nom ?? id) : null

  async function deposer(chapitre: string, index: number) {
    const id = glisse
    glisse = null
    cible = null
    if (!id) return
    try {
      await api.deplacerScene(id, chapitre, index)
      await rafraichir()
    } catch (e) {
      signalerErreur(e)
    }
  }

  function ouvrir(id: string) {
    etat.selection = { genre: 'scene', id }
    etat.vue = 'ecriture'
  }
</script>

<div class="tableau">
  {#each etat.arbre as chapitre (chapitre.id)}
    <section
      class="colonne"
      role="list"
      ondragover={(e) => {
        e.preventDefault()
        if (!cible || cible.chapitre !== chapitre.id) cible = { chapitre: chapitre.id, index: chapitre.scenes.length }
      }}
      ondrop={() => cible && deposer(cible.chapitre, cible.index)}
    >
      <h3>{chapitre.titre} <span class="nb">{formaterNombre(chapitre.scenes.reduce((n, s) => n + s.mots, 0))} mots</span></h3>
      {#each chapitre.scenes as s, i (s.id)}
        <article
          class={['carte', s.statut, { avant: cible?.chapitre === chapitre.id && cible.index === i }]}
          role="listitem"
          draggable="true"
          ondragstart={() => (glisse = s.id)}
          ondragend={() => (cible = null)}
          ondragover={(e) => {
            e.preventDefault()
            e.stopPropagation()
            cible = { chapitre: chapitre.id, index: i }
          }}
          ondblclick={() => ouvrir(s.id)}
        >
          <h4>{s.titre}</h4>
          {#if s.resume}<p class="resume">{s.resume}</p>{:else}<p class="resume vide">Pas de résumé</p>{/if}
          <footer>
            <span class="statut">{LIBELLES_STATUT[s.statut]}</span>
            {#if s.point_de_vue}<span>👁 {nomPersonnage(s.point_de_vue)}</span>{/if}
            {#if s.moment}<span>⌚ {s.moment}</span>{/if}
            <span class="mots">{formaterNombre(s.mots)} mots</span>
          </footer>
        </article>
      {/each}
      {#if cible?.chapitre === chapitre.id && cible.index === chapitre.scenes.length}
        <div class="repere"></div>
      {/if}
    </section>
  {:else}
    <p class="vide">Aucun chapitre pour l’instant.</p>
  {/each}
</div>
<p class="aide">Glissez les cartes pour réorganiser le récit ; double-cliquez pour ouvrir une scène. Le résumé se renseigne dans l’éditeur de scène.</p>

<style>
  .tableau {
    display: flex;
    gap: 1rem;
    padding: 1.5rem;
    overflow-x: auto;
    align-items: flex-start;
    min-height: calc(100% - 3rem);
    background: color-mix(in srgb, #b08a5a 12%, var(--fond));
  }
  .colonne {
    flex: 0 0 260px;
    display: flex;
    flex-direction: column;
    gap: 0.6rem;
    padding-bottom: 2rem;
  }
  h3 {
    font-family: var(--police-texte);
    font-weight: 600;
    font-size: 1rem;
    margin: 0 0 0.3rem;
  }
  .nb {
    font-family: var(--police-interface);
    font-weight: 400;
    font-size: 0.7rem;
    color: var(--encre-pale);
  }
  .carte {
    background: var(--papier);
    border-radius: 4px;
    padding: 0.7rem 0.8rem;
    box-shadow: 0 1px 3px rgb(0 0 0 / 0.12);
    border-top: 3px solid var(--statut-brouillon);
    cursor: grab;
  }
  .carte.a_revoir {
    border-top-color: var(--statut-revoir);
  }
  .carte.termine {
    border-top-color: var(--statut-termine);
  }
  .carte.avant {
    box-shadow: 0 -3px 0 var(--accent), 0 1px 3px rgb(0 0 0 / 0.12);
  }
  .repere {
    height: 3px;
    background: var(--accent);
  }
  h4 {
    margin: 0 0 0.3rem;
    font-size: 0.95rem;
  }
  .resume {
    font-family: var(--police-texte);
    font-size: 0.85rem;
    margin: 0 0 0.5rem;
    display: -webkit-box;
    -webkit-line-clamp: 5;
    line-clamp: 5;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .vide,
  .aide {
    color: var(--encre-pale);
    font-style: italic;
  }
  .aide {
    font-size: 0.75rem;
    padding: 0 1.5rem;
  }
  footer {
    display: flex;
    flex-wrap: wrap;
    gap: 0.2rem 0.6rem;
    font-size: 0.7rem;
    color: var(--encre-pale);
  }
  .mots {
    margin-left: auto;
  }
</style>
