<script lang="ts">
  import { open } from '@tauri-apps/plugin-dialog'
  import { api } from './api'
  import { etat, signalerErreur } from './etat.svelte'
  import type { Reglages } from './types'

  let { fermer }: { fermer: () => void } = $props()

  let r = $state<Reglages | null>(null)
  let modeles = $state<string[]>([])
  let testIa = $state('')
  let testGrammalecte = $state('')

  api.lireReglages().then((x) => (r = x), signalerErreur)

  async function testerIa() {
    if (!r) return
    testIa = 'Connexion…'
    try {
      const e = await api.sonderIaLocale($state.snapshot(r.ia.local))
      modeles = e.modeles
      testIa = `Connecté : ${e.modeles.length} modèle(s) servi(s).`
      if (!r.ia.local.modele && e.modeles.length) r.ia.local.modele = e.modeles[0]
    } catch (e) {
      testIa = String(e)
    }
  }

  async function testerGrammalecte() {
    if (!r) return
    testGrammalecte = 'Connexion…'
    try {
      await api.sonderGrammalecte(r.grammalecte.url)
      testGrammalecte = 'Grammalecte répond.'
    } catch (e) {
      testGrammalecte = String(e)
    }
  }

  async function choisirDossier() {
    if (!r) return
    const d = await open({ directory: true, title: 'Dossier contenant grammalecte-server.py' })
    if (typeof d === 'string') r.grammalecte.dossier = d
  }

  async function enregistrer() {
    if (!r) return
    try {
      const copie = $state.snapshot(r)
      for (const k of ['cle', 'cle_env'] as const) {
        if (!copie.ia.local[k]?.trim()) copie.ia.local[k] = null
      }
      if (!copie.grammalecte.dossier?.trim()) copie.grammalecte.dossier = null
      await api.ecrireReglages(copie)
      etat.reglages = copie
      fermer()
    } catch (e) {
      signalerErreur(e)
    }
  }
</script>

<div class="voile" role="presentation" onclick={fermer}></div>
<div class="fenetre" role="dialog" aria-modal="true" aria-labelledby="titre-reglages">
  <h2 id="titre-reglages">Réglages</h2>
  {#if r}
    <section>
      <h3>Assistant IA</h3>
      <label class="choix">
        <input type="radio" bind:group={r.ia.fournisseur} value="claude" />
        <span><strong>Claude</strong> (Anthropic, en ligne) : identifiants par <code>ant auth login</code> ou <code>ANTHROPIC_API_KEY</code>.</span>
      </label>
      <label class="choix">
        <input type="radio" bind:group={r.ia.fournisseur} value="local" />
        <span><strong>Modèle local</strong>, par une API compatible OpenAI (Unsloth Studio, vLLM, llama.cpp, Ollama…) : le texte ne quitte pas votre ordinateur.</span>
      </label>

      {#if r.ia.fournisseur === 'local'}
        <div class="grille">
          <label for="url">Adresse</label>
          <input id="url" bind:value={r.ia.local.url} placeholder="http://127.0.0.1:8888/v1" />
          <label for="modele">Modèle</label>
          <div>
            <input id="modele" list="modeles" bind:value={r.ia.local.modele} placeholder="(premier modèle servi)" />
            <datalist id="modeles">
              {#each modeles as m (m)}<option value={m}></option>{/each}
            </datalist>
          </div>
          <label for="cle">Clé d’API</label>
          <input id="cle" type="password" bind:value={r.ia.local.cle} placeholder="si le serveur en demande une" autocomplete="off" />
          <label for="cle-env">ou variable</label>
          <input id="cle-env" bind:value={r.ia.local.cle_env} placeholder="nom d’une variable d’environnement contenant la clé" />
          <label for="delai">Délai (s)</label>
          <input id="delai" type="number" min="30" bind:value={r.ia.local.delai_secondes} />
          <span></span>
          <label class="case"><input type="checkbox" bind:checked={r.ia.local.reflexion} /> Laisser le modèle réfléchir avant de répondre (Qwen : plus juste, plus lent)</label>
        </div>
        <p class="test">
          <button onclick={testerIa}>Tester la connexion</button>
          <span>{testIa}</span>
        </p>
      {/if}
    </section>

    <section>
      <h3>Correcteur Grammalecte</h3>
      <label class="case"><input type="checkbox" bind:checked={r.grammalecte.actif} /> Souligner les fautes d’orthographe et de grammaire</label>
      {#if r.grammalecte.actif}
        <div class="grille">
          <label for="g-url">Serveur</label>
          <input id="g-url" bind:value={r.grammalecte.url} placeholder="http://127.0.0.1:8080" />
          <label for="g-dossier">Dossier</label>
          <div class="ligne">
            <input id="g-dossier" bind:value={r.grammalecte.dossier} placeholder="facultatif : Skrivagner lancera alors le serveur" />
            <button onclick={choisirDossier}>…</button>
          </div>
        </div>
        <p class="aide">
          Grammalecte (grammalecte.net, licence GPL 3) demande Python 3. Téléchargez « Grammalecte pour Python »,
          décompressez-le et indiquez son dossier ; ou lancez vous-même
          <code>python3 grammalecte-server.py -ht 127.0.0.1 -p 8080</code>.
        </p>
        <p class="test">
          <button onclick={testerGrammalecte}>Tester</button>
          <span>{testGrammalecte}</span>
        </p>
      {/if}
    </section>

    <footer>
      <button onclick={fermer}>Annuler</button>
      <button class="principal" onclick={enregistrer}>Enregistrer</button>
    </footer>
  {/if}
</div>

<style>
  .voile {
    position: fixed;
    inset: 0;
    background: rgb(0 0 0 / 0.3);
    z-index: 10;
  }
  .fenetre {
    position: fixed;
    top: 50%;
    left: 50%;
    transform: translate(-50%, -50%);
    width: min(640px, 92vw);
    max-height: 88vh;
    overflow-y: auto;
    background: var(--papier);
    border: 1px solid var(--bordure);
    border-radius: 12px;
    padding: 1.5rem;
    z-index: 11;
  }
  h2 {
    margin: 0 0 1rem;
    font-size: 1.2rem;
  }
  h3 {
    font-size: 0.8rem;
    text-transform: uppercase;
    letter-spacing: 0.08em;
    color: var(--encre-pale);
    margin: 1.2rem 0 0.6rem;
  }
  .choix {
    display: flex;
    gap: 0.6rem;
    align-items: baseline;
    margin: 0.4rem 0;
    font-size: 0.9rem;
  }
  .grille {
    display: grid;
    grid-template-columns: 7rem 1fr;
    gap: 0.5rem 0.8rem;
    align-items: center;
    margin: 0.8rem 0 0 1.6rem;
    font-size: 0.9rem;
  }
  .grille input:not([type='checkbox']) {
    width: 100%;
  }
  .ligne {
    display: flex;
    gap: 0.4rem;
  }
  .case {
    font-size: 0.9rem;
    display: flex;
    gap: 0.5rem;
    align-items: baseline;
  }
  .aide {
    font-size: 0.8rem;
    color: var(--encre-pale);
    margin-left: 1.6rem;
  }
  .test {
    display: flex;
    gap: 0.8rem;
    align-items: center;
    font-size: 0.8rem;
    color: var(--encre-pale);
    margin-left: 1.6rem;
  }
  code {
    font-size: 0.8rem;
  }
  footer {
    display: flex;
    justify-content: flex-end;
    gap: 0.6rem;
    margin-top: 1.5rem;
  }
</style>
