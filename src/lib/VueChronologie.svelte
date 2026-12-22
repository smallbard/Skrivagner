<script lang="ts">
  // Chronologie : l'ordre dans lequel les choses arrivent, distinct de l'ordre de lecture.
  import { api } from './api'
  import { etat, signalerErreur } from './etat.svelte'

  type Element =
    | { cle: string; genre: 'scene'; titre: string; moment: string | null; lecture: number; chapitre: string }
    | { cle: string; genre: 'evenement'; titre: string; type_fiche: string; id: string }

  // Toutes les scènes, numérotées dans l'ordre de lecture.
  const scenes = $derived(
    etat.arbre.flatMap((c) => c.scenes.map((s) => ({ ...s, chapitre: c.titre }))).map(
      (s, i): Element => ({ cle: s.id, genre: 'scene', titre: s.titre, moment: s.moment, lecture: i + 1, chapitre: s.chapitre }),
    ),
  )
  const evenements = $derived(
    etat.fiches
      .filter((f) => f.type_fiche === 'evenements')
      .map((f): Element => ({ cle: `fiche:${f.type_fiche}/${f.id}`, genre: 'evenement', titre: f.nom, type_fiche: f.type_fiche, id: f.id })),
  )
  const tous = $derived(new Map([...scenes, ...evenements].map((e) => [e.cle, e])))
  const frise = $derived((etat.projet?.chronologie ?? []).map((c) => tous.get(c)).filter((e) => e !== undefined))
  const aPlacer = $derived([...scenes, ...evenements].filter((e) => !etat.projet?.chronologie.includes(e.cle)))

  // Une scène est un retour en arrière si une scène postérieure dans l'histoire est lue avant elle.
  const analepses = $derived.by(() => {
    const res = new Set<string>()
    let minimum = Infinity
    for (const e of [...frise].reverse()) {
      if (e.genre !== 'scene') continue
      if (e.lecture > minimum) res.add(e.cle)
      minimum = Math.min(minimum, e.lecture)
    }
    return res
  })

  let glisse: string | null = null
  let cible = $state<number | null>(null)

  async function enregistrer(liste: string[]) {
    try {
      await api.definirChronologie(liste)
      if (etat.projet) etat.projet.chronologie = liste
    } catch (e) {
      signalerErreur(e)
    }
  }

  function deposer(index: number) {
    const cle = glisse
    glisse = null
    cible = null
    if (!cle) return
    const liste = [...(etat.projet?.chronologie ?? [])]
    const ancien = liste.indexOf(cle)
    if (ancien >= 0) {
      liste.splice(ancien, 1)
      if (ancien < index) index--
    }
    liste.splice(index, 0, cle)
    enregistrer(liste)
  }

  function retirer(cle: string) {
    enregistrer((etat.projet?.chronologie ?? []).filter((c) => c !== cle))
  }

  function ouvrir(e: Element) {
    if (e.genre === 'scene') {
      etat.selection = { genre: 'scene', id: e.cle }
      etat.vue = 'ecriture'
    } else {
      etat.selection = { genre: 'fiche', type_fiche: e.type_fiche, id: e.id }
      etat.vue = 'ecriture'
    }
  }
</script>

<div class="chronologie">
  <section class="frise" role="list" ondragover={(e) => e.preventDefault()} ondrop={() => deposer(cible ?? frise.length)}>
    <h3>Ordre de l’histoire</h3>
    {#each frise as e, i (e.cle)}
      <div
        class={['element', e.genre, { avant: cible === i }]}
        role="listitem"
        draggable="true"
        ondragstart={() => (glisse = e.cle)}
        ondragover={(ev) => {
          ev.preventDefault()
          cible = i
        }}
        ondblclick={() => ouvrir(e)}
      >
        <span class="point"></span>
        <div class="contenu">
          <strong>{e.titre}</strong>
          {#if e.genre === 'scene'}
            <span class="info">{e.moment ?? ''}{e.moment ? ' · ' : ''}lue en n°{e.lecture} ({e.chapitre})</span>
            {#if analepses.has(e.cle)}<span class="badge" title="Racontée après des scènes qui se passent plus tard">retour en arrière</span>{/if}
          {:else}
            <span class="info">Événement</span>
          {/if}
        </div>
        <button class="icone" title="Retirer de la chronologie" onclick={() => retirer(e.cle)}>×</button>
      </div>
    {:else}
      <p class="vide">Glissez ici les scènes et les événements, dans l’ordre où ils se produisent.</p>
    {/each}
    <div class={['fin', { avant: cible === frise.length }]} role="presentation" ondragover={(ev) => { ev.preventDefault(); cible = frise.length }}></div>
  </section>

  <aside class="a-placer">
    <h3>À placer</h3>
    {#each aPlacer as e (e.cle)}
      <div class="carte {e.genre}" role="listitem" draggable="true" ondragstart={() => (glisse = e.cle)} ondblclick={() => ouvrir(e)}>
        <strong>{e.titre}</strong>
        <span class="info">{e.genre === 'scene' ? `n°${e.lecture} · ${e.chapitre}` : 'Événement (fiche)'}</span>
      </div>
    {:else}
      <p class="vide">Tout est placé.</p>
    {/each}
    <p class="aide">Les événements sont les fiches de la catégorie « Événements » : utiles pour ce qui se passe hors champ.</p>
  </aside>
</div>

<style>
  .chronologie {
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
    color: var(--encre-pale);
    margin: 0 0 1rem;
  }
  .frise {
    position: relative;
    padding-left: 1rem;
  }
  .element {
    display: flex;
    align-items: flex-start;
    gap: 0.8rem;
    padding: 0.5rem 0.4rem;
    border-left: 2px solid var(--bordure);
    margin-left: 0.3rem;
    cursor: grab;
    border-radius: 0 6px 6px 0;
  }
  .element:hover {
    background: var(--survol);
  }
  .element.avant,
  .fin.avant {
    box-shadow: 0 -3px 0 var(--accent);
  }
  .fin {
    height: 3rem;
  }
  .point {
    width: 10px;
    height: 10px;
    border-radius: 50%;
    background: var(--accent);
    margin-left: -1.15rem;
    margin-top: 0.35rem;
    flex-shrink: 0;
  }
  .evenement .point {
    background: var(--papier);
    border: 2px solid var(--accent);
  }
  .contenu {
    flex: 1;
    display: flex;
    flex-direction: column;
  }
  .info,
  .vide,
  .aide {
    font-size: 0.75rem;
    color: var(--encre-pale);
  }
  .badge {
    align-self: flex-start;
    margin-top: 0.2rem;
    font-size: 0.65rem;
    background: color-mix(in srgb, var(--statut-revoir) 30%, transparent);
    border-radius: 4px;
    padding: 0.05rem 0.4rem;
  }
  .a-placer {
    display: flex;
    flex-direction: column;
    gap: 0.4rem;
  }
  .carte {
    display: flex;
    flex-direction: column;
    background: var(--papier);
    border: 1px solid var(--bordure);
    border-radius: 6px;
    padding: 0.45rem 0.6rem;
    cursor: grab;
    font-size: 0.85rem;
  }
  .carte.evenement {
    border-style: dashed;
  }
</style>
