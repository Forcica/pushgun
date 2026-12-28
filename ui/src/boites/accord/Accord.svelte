<script lang="ts">
  import Bouton from '../../composants/Bouton.svelte'
  import Icone from '../../composants/Icone.svelte'
  import ImageDuContent from '../../composants/ImageDuContent.svelte'
  import Vignette from '../../composants/Vignette.svelte'
  import VignetteDuContent from '../../composants/VignetteDuContent.svelte'
  import { app } from '../../lib/application.svelte'
  import { alertesDe, champsChanges, ouiDe, rangsDe, titreDe } from '../../lib/demande'
  import { ImageDessinee } from '../../lib/image-dessinee.svelte'
  import { nomCite } from '../../lib/lisible'
  import { heure, t } from '../../lib/textes'
  import { titre as classe } from '../../lib/titre'
  import type { DemandeAssistant } from '../../lib/types'
  import Details from './Details.svelte'
  import Fichiers from './Fichiers.svelte'
  import PageChangee from './PageChangee.svelte'

  let { demande }: { demande: DemandeAssistant } = $props()

  const uid = $props.id()
  const { action } = $derived(demande)
  const c = $derived(app.contents.parId.get(demande.id ?? ''))
  const nom = $derived(nomCite(c?.nom ?? demande.nom))
  const titre = $derived(titreDe(action, nom))
  const rangs = $derived(rangsDe(action))
  const champs = $derived(champsChanges(action))
  const alertes = $derived(alertesDe(demande, app.assistant.niveau))
  const remplaceDesFichiers = $derived(
    (action.genre === 'telecharger' && action.modifies + action.supprimes > 0) ||
      (action.genre === 'resoudre' && action.pris.length > 0),
  )
  const dessinee = new ImageDessinee(() => (action.genre === 'creer' ? demande.nom : null))

  // ─── Retenue ───────────────────────────────────────────────────────────────────────────────────

  const ATTENTE = 1000
  let boite: HTMLDivElement | null = null
  let pret = $state(false)
  let reponse = $state(false)
  let echap = false

  $effect(() => {
    let minuteur: ReturnType<typeof setTimeout> | undefined
    const image = requestAnimationFrame(() => {
      const reste = demande.montreeLe + ATTENTE - Date.now()
      const attente = Math.min(2 * ATTENTE, Math.max(ATTENTE, reste))
      minuteur = setTimeout(() => (pret = true), attente)
    })
    boite?.showPopover()
    return () => {
      cancelAnimationFrame(image)
      clearTimeout(minuteur)
    }
  })
  function fermerOuRouvrir(evenement: ToggleEvent) {
    if (evenement.newState === 'open' || !boite?.isConnected) return
    if (pret || echap) app.assistant.fermer(demande.cle)
    else boite.showPopover()
  }

  // ─── Réponse ───────────────────────────────────────────────────────────────────────────────────

  async function repondre(accord: boolean) {
    if (!pret || reponse) return
    reponse = true
    const image = accord ? await dessinee.choisie() : null
    await app.faire(app.repondreAssistant(demande, accord, image))
    reponse = false
  }
  function entreeNeRepondJamais(evenement: KeyboardEvent) {
    if (evenement.key === 'Enter') evenement.preventDefault()
  }
</script>

<svelte:window onkeydowncapture={(e) => (echap ||= e.key === 'Escape')} />

<p class="lu-seulement" role="alert">{titre}</p>
<div
  bind:this={boite}
  class="accord"
  popover="auto"
  role="dialog"
  tabindex="-1"
  aria-labelledby="{uid}-titre"
  ontoggle={fermerOuRouvrir}
>
  <header>
    {#if c}
      <VignetteDuContent {c} />
    {:else if action.genre !== 'creer'}
      <Vignette {nom} image={demande.image} />
    {/if}
    <div>
      <h2 id="{uid}-titre" class={classe(titre)}>{titre}</h2>
      <p class="doux petit">{t('assistant.demande_de', { nom: nomCite(demande.assistant) })}</p>
    </div>
  </header>

  <div class="corps">
    {#if action.genre === 'creer'}<ImageDuContent {dessinee} desactive={reponse} />{/if}
    <Details {action} />
    {#if champs.length}<PageChangee {champs} />{/if}
    {#if rangs.length}<Fichiers {rangs} />{/if}
    {#if alertes.length}
      <div class="attention">
        <Icone nom="alerte" />
        <div>
          {#each alertes as phrase (phrase)}<p>{phrase}</p>{/each}
        </div>
      </div>
    {/if}
    {#if action.genre === 'choisir'}
      <p class="doux">{t(action.coche ? 'assistant.suite.cocher' : 'assistant.suite.decocher')}</p>
    {/if}
    {#if remplaceDesFichiers}
      <p class="doux">{t('agir.anciens_gardes', { jours: app.reglages.joursSauvegarde })}</p>
    {/if}
    {#if action.genre === 'retirer_doublons'}
      <p class="doux">{t('doublons.gardes', { jours: app.reglages.joursSauvegarde })}</p>
    {/if}
    {#if action.genre === 'publier' && action.discord}
      <p class="doux">{t('assistant.discord')}</p>
    {/if}
  </div>

  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="bas" onkeydown={entreeNeRepondJamais}>
    <span class="doux petit">{t('assistant.delai', { heure: heure(demande.expireLe) })}</span>
    <Bouton desactive={!pret} onclick={() => repondre(false)}>{t('assistant.refuser')}</Bouton>
    <Bouton plein desactive={!pret} onclick={() => repondre(true)}>{ouiDe(action)}</Bouton>
  </div>
</div>

<style>
  .accord {
    position: fixed;
    inset: 0;
    width: min(560px, calc(100vw - 24px));
    max-height: calc(100vh - 24px);
    margin: auto;
    padding: 0;
    overflow: hidden;
    border: 0;
    border-radius: 14px;
    background: var(--milieu);
    box-shadow: 0 24px 70px #000c;
    color: var(--texte);
  }
  .accord:popover-open {
    display: flex;
    flex-direction: column;
    height: fit-content;
  }
  .accord::backdrop {
    background: #000a;
  }
  header {
    display: flex;
    flex: none;
    gap: 14px;
    align-items: center;
    padding: 24px 24px 14px;
  }
  h2 {
    margin-block-end: 5px;
    font-size: 18px;
  }
  .corps {
    display: grid;
    flex: 0 1 auto;
    gap: 14px;
    align-content: start;
    padding: 4px 24px 14px;
    overflow: auto;
  }
  .attention {
    display: flex;
    gap: 10px;
    align-items: start;
  }
  .attention > div {
    display: grid;
    gap: 4px;
  }
  .attention > :global(svg) {
    margin-block-start: 2px;
    color: var(--jaune);
  }
  .bas {
    display: flex;
    flex: none;
    gap: 10px;
    align-items: center;
    padding: 10px 24px 24px;
    box-shadow: 0 -12px 16px var(--milieu);
  }
  .bas > span {
    margin-inline-end: auto;
  }
  .bas > :global(.bouton) {
    flex: none;
  }
</style>
