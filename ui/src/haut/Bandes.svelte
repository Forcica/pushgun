<script lang="ts">
  import Bouton from '../composants/Bouton.svelte'
  import Icone from '../composants/Icone.svelte'
  import { app } from '../lib/application.svelte'
  import { nomCite } from '../lib/lisible'
  import { t } from '../lib/textes'
  import BandeMiseAJour from './BandeMiseAJour.svelte'

  const dossierPerdu = $derived(app.message?.erreur?.action === 'choisir_dossier')
  function ouvrirReglages() {
    app.boite = { nom: 'reglages' }
    app.message = null
  }

  const { connectes, demande } = $derived(app.assistant.etat)
  const presence = $derived.by(() => {
    const n = connectes.length
    if (demande && !app.accord)
      return t('assistant.demandes', {
        n: app.assistant.demandes,
        nom: nomCite(demande.assistant),
      })
    const { niveau } = app.assistant.etat
    const droit = app.lecture || niveau === 'arrete' ? 'regarder' : niveau
    return t(`assistant.connecte.${droit}`, { n, nom: nomCite(connectes[0]?.nom ?? '') })
  })
</script>

{#if app.lecture}<p class="bande">{t('bande.lecture')}</p>{/if}
{#if !app.steam.connecte && !app.premier}
  <div class="bande" role="alert">
    <span class="texte">{t(`bande.steam_${app.steam.raison ?? 'ferme'}`)}</span>
    <Bouton occupe={app.ouvertureDeSteam} onclick={() => app.ouvrirSteam()}>
      {t('bande.ouvrir_steam')}
    </Bouton>
  </div>
{/if}
{#if connectes.length}
  <div class="bande" role="status">
    <span class="texte">
      {presence}
      {#if app.taches.envoiDeLAssistant}{t('assistant.envoi_en_cours')}{/if}
    </span>
    {#if app.assistant.attend && !app.accord}
      <Bouton onclick={() => app.assistant.rouvrir()}>{t('assistant.voir')}</Bouton>
    {/if}
    <Bouton onclick={() => app.faire(app.couperAssistant())}>{t('assistant.couper')}</Bouton>
  </div>
{/if}
{#if app.message}
  <div class="bande" role="status">
    <span class="texte copiable">{app.message.dire()}</span>
    {#if dossierPerdu}
      <Bouton onclick={ouvrirReglages}>{t('gauche.reglages')}</Bouton>
    {/if}
    <button
      type="button"
      class="icone nue"
      aria-label={t('commun.fermer')}
      onclick={() => (app.message = null)}
    >
      <Icone nom="croix" />
    </button>
  </div>
{/if}
<BandeMiseAJour />
