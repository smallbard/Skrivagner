<script lang="ts">
  // Infobulle de l'éditeur : aperçu d'une fiche, ou faute avec ses suggestions.
  import { libelleType } from './etat.svelte'
  import type { Faute, Fiche } from './types'

  export type ContenuBulle =
    | { genre: 'fiche'; fiche: Fiche | null }
    | { genre: 'faute'; faute: Faute }

  interface Props {
    x: number
    y: number
    contenu: ContenuBulle
    surEntree?: () => void
    surSortie?: () => void
    ouvrirFiche?: () => void
    appliquer?: (suggestion: string) => void
    ignorer?: () => void
  }
  let { x, y, contenu, surEntree, surSortie, ouvrirFiche, appliquer, ignorer }: Props = $props()

  const champs = (f: Fiche) =>
    Object.entries(f.meta.champs)
      .filter(([, v]) => v.trim())
      .slice(0, 4)
</script>

<div
  class="bulle"
  style:left="{x}px"
  style:top="{y}px"
  role="tooltip"
  onmouseenter={surEntree}
  onmouseleave={surSortie}
>
  {#if contenu.genre === 'fiche'}
    {#if contenu.fiche}
      <p class="categorie">{libelleType(contenu.fiche.type_fiche)}</p>
      <p class="nom">{contenu.fiche.meta.nom}</p>
      {#if contenu.fiche.meta.alias.length}<p class="alias">aussi : {contenu.fiche.meta.alias.join(', ')}</p>{/if}
      <dl>
        {#each champs(contenu.fiche) as [cle, valeur] (cle)}
          <dt>{cle}</dt>
          <dd>{valeur.length > 160 ? valeur.slice(0, 160) + '…' : valeur}</dd>
        {/each}
      </dl>
      {#if contenu.fiche.notes.trim() && champs(contenu.fiche).length === 0}
        <p class="notes">{contenu.fiche.notes.trim().slice(0, 220)}{contenu.fiche.notes.trim().length > 220 ? '…' : ''}</p>
      {/if}
      <button class="lien" onclick={ouvrirFiche}>Ouvrir la fiche</button>
      <span class="astuce">ou Ctrl+clic sur le nom</span>
    {:else}
      <p class="astuce">Chargement…</p>
    {/if}
  {:else}
    <p class="categorie">{contenu.faute.genre === 'orthographe' ? 'Orthographe' : 'Grammaire'}</p>
    <p class="message">{contenu.faute.message}</p>
    {#if contenu.faute.suggestions.length}
      <div class="suggestions">
        {#each contenu.faute.suggestions.slice(0, 6) as s (s)}
          <button onclick={() => appliquer?.(s)}>{s}</button>
        {/each}
      </div>
    {/if}
    <button class="lien" onclick={ignorer}>Ignorer</button>
  {/if}
</div>

<style>
  .bulle {
    position: fixed;
    z-index: 20;
    width: 300px;
    background: var(--papier);
    border: 1px solid var(--bordure);
    border-radius: 8px;
    box-shadow: 0 6px 24px rgb(0 0 0 / 0.15);
    padding: 0.7rem 0.9rem;
    font-size: 0.85rem;
  }
  p {
    margin: 0 0 0.3rem;
  }
  .categorie {
    text-transform: uppercase;
    letter-spacing: 0.08em;
    font-size: 0.65rem;
    color: var(--accent);
  }
  .nom {
    font-family: var(--police-texte);
    font-size: 1.1rem;
  }
  .alias,
  .astuce,
  .notes {
    color: var(--encre-pale);
    font-size: 0.75rem;
  }
  dl {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 0.15rem 0.6rem;
    margin: 0.4rem 0;
  }
  dt {
    color: var(--encre-pale);
  }
  dd {
    margin: 0;
  }
  .suggestions {
    display: flex;
    flex-wrap: wrap;
    gap: 0.3rem;
    margin: 0.4rem 0;
  }
  .suggestions button {
    padding: 0.15rem 0.5rem;
  }
  .astuce {
    margin-left: 0.5rem;
  }
</style>
