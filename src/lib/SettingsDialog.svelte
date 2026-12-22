<script lang="ts">
  import { ask, open } from '@tauri-apps/plugin-dialog'
  import { api } from './api'
  import { formatBytes, formatDate } from './dictionary'
  import { appState, formatNumber, installDictionary, refreshDictionaryStatus, reportError } from './state.svelte'
  import type { Settings } from './types'

  let { close }: { close: () => void } = $props()

  let r = $state<Settings | null>(null)
  let models = $state<string[]>([])
  let aiTest = $state('')
  let grammalecteTest = $state('')

  api.readSettings().then((x) => (r = x), reportError)
  refreshDictionaryStatus()

  async function removeDictionary() {
    const ok = await ask('Supprimer le Wiktionnaire de cet ordinateur ? Il faudra le télécharger de nouveau pour retrouver les définitions.', {
      title: 'Supprimer le dictionnaire',
      kind: 'warning',
    })
    if (!ok) return
    try {
      await api.removeDictionary()
    } catch (e) {
      reportError(e)
    }
    await refreshDictionaryStatus()
  }

  const progress = $derived(appState.dictionaryProgress)
  const progressLabel = $derived.by(() => {
    if (!progress) return 'Préparation…'
    if (progress.phase === 'download') {
      const total = progress.total ? ` sur ${formatBytes(progress.total)}` : ''
      return `Téléchargement : ${formatBytes(progress.done)}${total}`
    }
    const percent = progress.total ? ` ${Math.floor((progress.done / progress.total) * 100)} %` : '…'
    return `Import des définitions :${percent}`
  })

  async function testAi() {
    if (!r) return
    aiTest = 'Connexion…'
    try {
      const e = await api.probeLocalAi($state.snapshot(r.ai.local))
      models = e.models
      aiTest = `Connecté : ${e.models.length} modèle(s) servi(s).`
      if (!r.ai.local.model && e.models.length) r.ai.local.model = e.models[0]
    } catch (e) {
      aiTest = String(e)
    }
  }

  async function testGrammalecte() {
    if (!r) return
    grammalecteTest = 'Connexion…'
    try {
      await api.probeGrammalecte(r.grammalecte.url)
      grammalecteTest = 'Grammalecte répond.'
    } catch (e) {
      grammalecteTest = String(e)
    }
  }

  async function chooseFolder() {
    if (!r) return
    const d = await open({ directory: true, title: 'Dossier contenant grammalecte-server.py' })
    if (typeof d === 'string') r.grammalecte.folder = d
  }

  async function save() {
    if (!r) return
    try {
      const copy = $state.snapshot(r)
      for (const k of ['key', 'key_env'] as const) {
        if (!copy.ai.local[k]?.trim()) copy.ai.local[k] = null
      }
      if (!copy.grammalecte.folder?.trim()) copy.grammalecte.folder = null
      await api.writeSettings(copy)
      appState.settings = copy
      close()
    } catch (e) {
      reportError(e)
    }
  }
</script>

<div class="backdrop" role="presentation" onclick={close}></div>
<div class="dialog" role="dialog" aria-modal="true" aria-labelledby="settings-title">
  <h2 id="settings-title">Réglages</h2>
  {#if r}
    <section>
      <h3>Assistant IA</h3>
      <label class="choice">
        <input type="radio" bind:group={r.ai.provider} value="claude" />
        <span><strong>Claude</strong> (Anthropic, en ligne) : identifiants par <code>ant auth login</code> ou <code>ANTHROPIC_API_KEY</code>.</span>
      </label>
      <label class="choice">
        <input type="radio" bind:group={r.ai.provider} value="local" />
        <span><strong>Modèle local</strong>, par une API compatible OpenAI (Unsloth Studio, vLLM, llama.cpp, Ollama…) : le texte ne quitte pas votre ordinateur.</span>
      </label>

      {#if r.ai.provider === 'local'}
        <div class="grid">
          <label for="url">Adresse</label>
          <input id="url" bind:value={r.ai.local.url} placeholder="http://127.0.0.1:8888/v1" />
          <label for="model">Modèle</label>
          <div>
            <input id="model" list="models" bind:value={r.ai.local.model} placeholder="(premier modèle servi)" />
            <datalist id="models">
              {#each models as m (m)}<option value={m}></option>{/each}
            </datalist>
          </div>
          <label for="key">Clé d’API</label>
          <input id="key" type="password" bind:value={r.ai.local.key} placeholder="si le serveur en demande une" autocomplete="off" />
          <label for="key-env">ou variable</label>
          <input id="key-env" bind:value={r.ai.local.key_env} placeholder="nom d’une variable d’environnement contenant la clé" />
          <label for="timeout">Délai (s)</label>
          <input id="timeout" type="number" min="30" bind:value={r.ai.local.timeout_seconds} />
          <span></span>
          <label class="checkbox"><input type="checkbox" bind:checked={r.ai.local.thinking} /> Laisser le modèle réfléchir avant de répondre (Qwen : plus juste, plus lent)</label>
        </div>
        <p class="test">
          <button onclick={testAi}>Tester la connexion</button>
          <span>{aiTest}</span>
        </p>
      {/if}
    </section>

    <section>
      <h3>Correcteur Grammalecte</h3>
      <label class="checkbox"><input type="checkbox" bind:checked={r.grammalecte.enabled} /> Souligner les fautes d’orthographe et de grammaire</label>
      <div class="grid">
        {#if r.grammalecte.enabled}
          <label for="g-url">Serveur</label>
          <input id="g-url" bind:value={r.grammalecte.url} placeholder="http://127.0.0.1:8080" />
        {/if}
        <label for="g-folder">Dossier</label>
        <div class="row">
          <input id="g-folder" bind:value={r.grammalecte.folder} placeholder="pour les synonymes, et pour que Skrivagner lance le serveur" />
          <button onclick={chooseFolder}>…</button>
        </div>
      </div>
      <p class="help">
        Grammalecte (grammalecte.net, licence GPL 3) demande Python 3. Téléchargez « Grammalecte pour Python »,
        décompressez-le et indiquez son dossier ; ou lancez vous-même
        <code>python3 grammalecte-server.py -ht 127.0.0.1 -p 8080</code>.
        Son thésaurus fournit les synonymes du panneau Dictionnaire, même si la correction est désactivée.
      </p>
      {#if r.grammalecte.enabled}
        <p class="test">
          <button onclick={testGrammalecte}>Tester</button>
          <span>{grammalecteTest}</span>
        </p>
      {/if}
    </section>

    <section>
      <h3>Dictionnaire</h3>
      {#if appState.dictionary?.installed}
        <p class="status">
          Wiktionnaire installé{#if appState.dictionary.installed_at} le {formatDate(appState.dictionary.installed_at)}{/if} :
          {formatNumber(appState.dictionary.entries)} entrées, {formatBytes(appState.dictionary.size_bytes)}.
        </p>
      {:else if appState.dictionary}
        <p class="status">Le Wiktionnaire n’est pas installé : le panneau Dictionnaire n’affiche alors que les synonymes.</p>
      {/if}
      <p class="help">
        Définitions du Wiktionnaire en français (CC BY-SA), extraites par kaikki.org et consultées
        sans connexion. Le téléchargement pèse environ 720 Mo ; l’import prend ensuite quelques minutes.
        Ces actions sont immédiates, sans attendre « Enregistrer ».
      </p>
      {#if appState.dictionaryInstalling}
        <div class="progress">
          {#if progress?.total}
            <progress value={progress.done} max={progress.total}></progress>
          {:else}
            <progress></progress>
          {/if}
          <span>{progressLabel}</span>
        </div>
      {/if}
      <p class="test">
        <button disabled={appState.dictionaryInstalling || !appState.dictionary} onclick={installDictionary}>
          {appState.dictionary?.installed ? 'Mettre à jour' : 'Télécharger le Wiktionnaire (≈ 720 Mo)'}
        </button>
        {#if appState.dictionary?.installed}
          <button disabled={appState.dictionaryInstalling} onclick={removeDictionary}>Supprimer</button>
        {/if}
      </p>
    </section>

    <footer>
      <button onclick={close}>Annuler</button>
      <button class="primary" onclick={save}>Enregistrer</button>
    </footer>
  {/if}
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    background: rgb(0 0 0 / 0.3);
    z-index: 10;
  }
  .dialog {
    position: fixed;
    top: 50%;
    left: 50%;
    transform: translate(-50%, -50%);
    width: min(640px, 92vw);
    max-height: 88vh;
    overflow-y: auto;
    background: var(--paper);
    border: 1px solid var(--border);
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
    color: var(--ink-muted);
    margin: 1.2rem 0 0.6rem;
  }
  .choice {
    display: flex;
    gap: 0.6rem;
    align-items: baseline;
    margin: 0.4rem 0;
    font-size: 0.9rem;
  }
  .grid {
    display: grid;
    grid-template-columns: 7rem 1fr;
    gap: 0.5rem 0.8rem;
    align-items: center;
    margin: 0.8rem 0 0 1.6rem;
    font-size: 0.9rem;
  }
  .grid input:not([type='checkbox']) {
    width: 100%;
  }
  .row {
    display: flex;
    gap: 0.4rem;
  }
  .checkbox {
    font-size: 0.9rem;
    display: flex;
    gap: 0.5rem;
    align-items: baseline;
  }
  .help {
    font-size: 0.8rem;
    color: var(--ink-muted);
    margin-left: 1.6rem;
  }
  .test {
    display: flex;
    gap: 0.8rem;
    align-items: center;
    font-size: 0.8rem;
    color: var(--ink-muted);
    margin-left: 1.6rem;
  }
  code {
    font-size: 0.8rem;
  }
  .status {
    font-size: 0.9rem;
    margin: 0.4rem 0 0 1.6rem;
  }
  .progress {
    display: flex;
    flex-direction: column;
    gap: 0.3rem;
    margin: 0.6rem 0 0 1.6rem;
    font-size: 0.8rem;
    color: var(--ink-muted);
  }
  .progress progress {
    width: 100%;
    accent-color: var(--accent);
  }
  footer {
    display: flex;
    justify-content: flex-end;
    gap: 0.6rem;
    margin-top: 1.5rem;
  }
</style>
