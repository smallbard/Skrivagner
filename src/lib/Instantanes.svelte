<script lang="ts">
  // Versions d'une scène : liste, comparaison avec le texte actuel, restauration.
  import { ask } from '@tauri-apps/plugin-dialog'
  import { diffWords } from 'diff'
  import { api } from './api'
  import { signalerErreur } from './etat.svelte'
  import type { VueInstantane } from './types'

  interface Props {
    scene: string
    texteActuel: string
    /** Appelé après une restauration, pour recharger la scène. */
    restaure: () => void
    fermer: () => void
  }
  let { scene, texteActuel, restaure, fermer }: Props = $props()

  let liste = $state<VueInstantane[]>([])
  let choisi = $state<{ vue: VueInstantane; texte: string } | null>(null)
  let nom = $state('')

  async function charger() {
    try {
      liste = await api.listerInstantanes(scene)
    } catch (e) {
      signalerErreur(e)
    }
  }
  charger()

  async function creer() {
    try {
      await api.creerInstantane(scene, nom)
      nom = ''
      await charger()
    } catch (e) {
      signalerErreur(e)
    }
  }

  async function voir(v: VueInstantane) {
    try {
      choisi = await api.lireInstantane(scene, v.id)
    } catch (e) {
      signalerErreur(e)
    }
  }

  async function restaurer() {
    if (!choisi) return
    const ok = await ask(
      `Remplacer le texte actuel par « ${choisi.vue.nom} » ? Le texte actuel sera conservé dans un nouvel instantané.`,
      { title: 'Restaurer', kind: 'warning' },
    )
    if (!ok) return
    try {
      await api.restaurerInstantane(scene, choisi.vue.id)
      restaure()
    } catch (e) {
      signalerErreur(e)
    }
  }

  async function supprimer(v: VueInstantane) {
    if (!(await ask(`Supprimer définitivement l’instantané « ${v.nom} » ?`, { kind: 'warning' }))) return
    try {
      await api.supprimerInstantane(scene, v.id)
      if (choisi?.vue.id === v.id) choisi = null
      await charger()
    } catch (e) {
      signalerErreur(e)
    }
  }

  const date = (d: string) =>
    new Date(d).toLocaleString('fr-FR', { dateStyle: 'medium', timeStyle: 'short' })

  // Différences : de l'instantané (ancien) vers le texte actuel (nouveau).
  const differences = $derived(choisi ? diffWords(choisi.texte.trim(), texteActuel.trim()) : [])
</script>

<aside class="instantanes">
  <header>
    <h3>Versions de la scène</h3>
    <button class="icone" onclick={fermer} title="Fermer">×</button>
  </header>
  <form
    onsubmit={(e) => {
      e.preventDefault()
      creer()
    }}
  >
    <input bind:value={nom} placeholder="Nom (ex. avant réécriture)" />
    <button>Prendre un instantané</button>
  </form>
  <div class="corps">
    <ul>
      {#each liste as v (v.id)}
        <li class={{ choisi: choisi?.vue.id === v.id }}>
          <button class="entree" onclick={() => voir(v)}>
            <span class="nom">{v.nom}</span>
            <span class="date">{date(v.date)} · {v.mots} mots</span>
          </button>
          <button class="icone" title="Supprimer" onclick={() => supprimer(v)}>×</button>
        </li>
      {:else}
        <li class="vide">Aucun instantané. Une sauvegarde automatique est prise quand vous reprenez une scène.</li>
      {/each}
    </ul>
    {#if choisi}
      <div class="apercu">
        <p class="legende">
          <span class="retire">supprimé depuis</span> · <span class="ajoute">ajouté depuis</span>
        </p>
        <div class="texte">
          {#each differences as d, i (i)}
            {#if d.added}<ins>{d.value}</ins>{:else if d.removed}<del>{d.value}</del>{:else}{d.value}{/if}
          {/each}
        </div>
        <button class="principal" onclick={restaurer}>Restaurer cette version</button>
      </div>
    {/if}
  </div>
</aside>

<style>
  .instantanes {
    display: flex;
    flex-direction: column;
    height: 100%;
    border-left: 1px solid var(--bordure);
    background: var(--fond-panneau);
    padding: 1rem;
    gap: 0.6rem;
    min-height: 0;
  }
  header {
    display: flex;
    justify-content: space-between;
  }
  h3 {
    margin: 0;
    font-size: 0.8rem;
    text-transform: uppercase;
    letter-spacing: 0.08em;
    color: var(--encre-pale);
  }
  form {
    display: flex;
    gap: 0.4rem;
  }
  form input {
    flex: 1;
    min-width: 0;
  }
  .corps {
    overflow-y: auto;
    min-height: 0;
    flex: 1;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  li {
    display: flex;
    border-radius: 6px;
  }
  li:hover {
    background: var(--survol);
  }
  li.choisi {
    background: var(--selection);
  }
  .entree {
    flex: 1;
    text-align: left;
    border: none;
    background: none;
    display: flex;
    flex-direction: column;
    padding: 0.35rem 0.5rem;
  }
  .date,
  .vide,
  .legende {
    font-size: 0.75rem;
    color: var(--encre-pale);
  }
  .apercu {
    margin-top: 1rem;
  }
  .texte {
    font-family: var(--police-texte);
    font-size: 0.9rem;
    line-height: 1.5;
    white-space: pre-wrap;
    background: var(--papier);
    border: 1px solid var(--bordure);
    border-radius: 6px;
    padding: 0.7rem;
    margin-bottom: 0.6rem;
  }
  ins,
  .ajoute {
    background: color-mix(in srgb, var(--statut-termine) 30%, transparent);
    text-decoration: none;
  }
  del,
  .retire {
    background: color-mix(in srgb, var(--erreur) 25%, transparent);
  }
</style>
