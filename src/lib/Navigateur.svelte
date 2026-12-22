<script lang="ts">
  // Colonne de gauche : plan du récit et fiches.
  import { ask } from '@tauri-apps/plugin-dialog'
  import { api } from './api'
  import { etat, formaterNombre, signalerErreur } from './etat.svelte'
  import { LIBELLES_STATUT } from './types'

  let { rafraichir }: { rafraichir: () => Promise<void> } = $props()

  type Saisie =
    | { genre: 'chapitre' }
    | { genre: 'scene'; chapitre: string }
    | { genre: 'renommer'; chapitre: string }
    | { genre: 'fiche'; type: string }
    | { genre: 'type' }
  let saisie = $state<Saisie | null>(null)
  let valeur = $state('')
  let onglet = $state<'recit' | 'fiches'>('recit')
  let typesOuverts = $state<Record<string, boolean>>({})
  let glisse: string | null = null

  function commencer(s: Saisie, initial = '') {
    saisie = s
    valeur = initial
  }

  function focusAuMontage(el: HTMLInputElement) {
    el.focus()
    el.select()
  }

  async function valider() {
    const s = saisie
    const texte = valeur.trim()
    saisie = null
    if (!s || !texte) return
    try {
      switch (s.genre) {
        case 'chapitre':
          await api.ajouterChapitre(texte)
          break
        case 'scene': {
          const id = await api.ajouterScene(s.chapitre, texte)
          etat.selection = { genre: 'scene', id }
          break
        }
        case 'renommer':
          await api.renommerChapitre(s.chapitre, texte)
          break
        case 'fiche': {
          const f = await api.creerFiche(s.type, texte)
          etat.selection = { genre: 'fiche', type_fiche: f.type_fiche, id: f.id }
          break
        }
        case 'type': {
          await api.ajouterTypeFiche(texte, ['description'])
          etat.projet = await api.infosProjet()
          break
        }
      }
      await rafraichir()
    } catch (e) {
      signalerErreur(e)
    }
  }

  function clavier(e: KeyboardEvent) {
    if (e.key === 'Enter') valider()
    if (e.key === 'Escape') saisie = null
  }

  async function supprimerChapitre(id: string, titre: string, nbScenes: number) {
    const msg = nbScenes
      ? `Supprimer « ${titre} » et ses ${nbScenes} scène(s) ? Elles seront placées dans le dossier corbeille du roman.`
      : `Supprimer « ${titre} » ?`
    if (!(await ask(msg, { title: 'Supprimer le chapitre', kind: 'warning' }))) return
    try {
      await api.supprimerChapitre(id)
      await rafraichir()
    } catch (e) {
      signalerErreur(e)
    }
  }

  async function supprimerScene(id: string, titre: string) {
    if (!(await ask(`Placer la scène « ${titre} » dans la corbeille ?`, { title: 'Supprimer', kind: 'warning' })))
      return
    try {
      if (etat.selection?.genre === 'scene' && etat.selection.id === id) etat.selection = null
      await api.supprimerScene(id)
      await rafraichir()
    } catch (e) {
      signalerErreur(e)
    }
  }

  async function supprimerFiche(type: string, id: string, nom: string) {
    if (!(await ask(`Placer la fiche « ${nom} » dans la corbeille ?`, { title: 'Supprimer', kind: 'warning' })))
      return
    try {
      const sel = etat.selection
      if (sel?.genre === 'fiche' && sel.id === id && sel.type_fiche === type) etat.selection = null
      await api.supprimerFiche(type, id)
      await rafraichir()
    } catch (e) {
      signalerErreur(e)
    }
  }

  async function deposer(chapitre: string, index: number) {
    const id = glisse
    glisse = null
    if (!id) return
    try {
      await api.deplacerScene(id, chapitre, index)
      await rafraichir()
    } catch (e) {
      signalerErreur(e)
    }
  }

  const fichesDe = (type: string) => etat.fiches.filter((f) => f.type_fiche === type)
  const estSelectionnee = (id: string) => etat.selection?.genre === 'scene' && etat.selection.id === id
</script>

<nav class="navigateur">
  <div class="onglets">
    <button class={{ actif: onglet === 'recit' }} onclick={() => (onglet = 'recit')}>Récit</button>
    <button class={{ actif: onglet === 'fiches' }} onclick={() => (onglet = 'fiches')}>Fiches</button>
  </div>

  {#if onglet === 'recit'}
    <div class="liste">
      {#each etat.arbre as chapitre (chapitre.id)}
        <section class="chapitre">
          <header
            role="group"
            ondragover={(e) => e.preventDefault()}
            ondrop={() => deposer(chapitre.id, chapitre.scenes.length)}
          >
            {#if saisie?.genre === 'renommer' && saisie.chapitre === chapitre.id}
              <input bind:value={valeur} onkeydown={clavier} onblur={valider} {@attach focusAuMontage} />
            {:else}
              <span
                class="titre-chapitre"
                role="button"
                tabindex="0"
                title="Double-cliquer pour renommer"
                ondblclick={() => commencer({ genre: 'renommer', chapitre: chapitre.id }, chapitre.titre)}
              >{chapitre.titre}</span>
              <span class="actions">
                <button class="icone" title="Nouvelle scène" onclick={() => commencer({ genre: 'scene', chapitre: chapitre.id })}>+</button>
                <button class="icone" title="Supprimer le chapitre" onclick={() => supprimerChapitre(chapitre.id, chapitre.titre, chapitre.scenes.length)}>×</button>
              </span>
            {/if}
          </header>
          <ul>
            {#each chapitre.scenes as scene, i (scene.id)}
              <li
                class={{ selectionnee: estSelectionnee(scene.id) }}
                draggable="true"
                ondragstart={() => (glisse = scene.id)}
                ondragover={(e) => e.preventDefault()}
                ondrop={(e) => {
                  e.stopPropagation()
                  deposer(chapitre.id, i)
                }}
              >
                <button class="scene" onclick={() => (etat.selection = { genre: 'scene', id: scene.id })}>
                  <span class="pastille {scene.statut}" title={LIBELLES_STATUT[scene.statut]}></span>
                  <span class="nom">{scene.titre}</span>
                  <span class="mots">{formaterNombre(scene.mots)}</span>
                </button>
                <button class="icone actions" title="Supprimer la scène" onclick={() => supprimerScene(scene.id, scene.titre)}>×</button>
              </li>
            {/each}
            {#if saisie?.genre === 'scene' && saisie.chapitre === chapitre.id}
              <li><input placeholder="Titre de la scène" bind:value={valeur} onkeydown={clavier} onblur={valider} {@attach focusAuMontage} /></li>
            {/if}
          </ul>
        </section>
      {/each}

      {#if saisie?.genre === 'chapitre'}
        <input placeholder="Titre du chapitre" bind:value={valeur} onkeydown={clavier} onblur={valider} {@attach focusAuMontage} />
      {:else}
        <button class="ajout" onclick={() => commencer({ genre: 'chapitre' }, `Chapitre ${etat.arbre.length + 1}`)}>+ Nouveau chapitre</button>
      {/if}
    </div>
  {:else}
    <div class="liste">
      {#each etat.projet?.types_fiches ?? [] as t (t.id)}
        <section class="chapitre">
          <header>
            <button class="titre-chapitre lien" onclick={() => (typesOuverts[t.id] = !(typesOuverts[t.id] ?? true))}>
              {(typesOuverts[t.id] ?? true) ? '▾' : '▸'} {t.libelle} <span class="mots">{fichesDe(t.id).length}</span>
            </button>
            <span class="actions">
              <button class="icone" title="Nouvelle fiche" onclick={() => { typesOuverts[t.id] = true; commencer({ genre: 'fiche', type: t.id }) }}>+</button>
            </span>
          </header>
          {#if typesOuverts[t.id] ?? true}
            <ul>
              {#each fichesDe(t.id) as f (f.id)}
                <li class={{ selectionnee: etat.selection?.genre === 'fiche' && etat.selection.id === f.id && etat.selection.type_fiche === t.id }}>
                  <button class="scene" onclick={() => (etat.selection = { genre: 'fiche', type_fiche: t.id, id: f.id })}>
                    <span class="nom">{f.nom}</span>
                  </button>
                  <button class="icone actions" title="Supprimer la fiche" onclick={() => supprimerFiche(t.id, f.id, f.nom)}>×</button>
                </li>
              {/each}
              {#if saisie?.genre === 'fiche' && saisie.type === t.id}
                <li><input placeholder="Nom" bind:value={valeur} onkeydown={clavier} onblur={valider} {@attach focusAuMontage} /></li>
              {/if}
            </ul>
          {/if}
        </section>
      {/each}
      {#if saisie?.genre === 'type'}
        <input placeholder="Nom de la catégorie (ex. Sortilèges)" bind:value={valeur} onkeydown={clavier} onblur={valider} {@attach focusAuMontage} />
      {:else}
        <button class="ajout" onclick={() => commencer({ genre: 'type' })}>+ Nouvelle catégorie</button>
      {/if}
    </div>
  {/if}
</nav>

<style>
  .navigateur {
    display: flex;
    flex-direction: column;
    height: 100%;
    background: var(--fond-panneau);
    border-right: 1px solid var(--bordure);
  }
  .onglets {
    display: flex;
    border-bottom: 1px solid var(--bordure);
  }
  .onglets button {
    flex: 1;
    border: none;
    border-radius: 0;
    background: none;
    padding: 0.7rem;
    color: var(--encre-pale);
    border-bottom: 2px solid transparent;
  }
  .onglets button.actif {
    color: var(--encre);
    border-bottom-color: var(--accent);
  }
  .liste {
    overflow-y: auto;
    padding: 0.6rem;
    flex: 1;
  }
  .chapitre {
    margin-bottom: 0.8rem;
  }
  header {
    display: flex;
    align-items: center;
    gap: 0.3rem;
    padding: 0.2rem 0.3rem;
  }
  .titre-chapitre {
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
    background: var(--survol);
  }
  li.selectionnee {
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
  .nom {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .mots {
    font-size: 0.75rem;
    color: var(--encre-pale);
    font-weight: 400;
  }
  .pastille {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    flex-shrink: 0;
  }
  .pastille.brouillon {
    background: var(--statut-brouillon);
  }
  .pastille.a_revoir {
    background: var(--statut-revoir);
  }
  .pastille.termine {
    background: var(--statut-termine);
  }
  input {
    width: 100%;
    margin: 0.2rem 0;
  }
  .ajout {
    width: 100%;
    border-style: dashed;
    background: none;
    color: var(--encre-pale);
  }
</style>
