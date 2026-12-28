<script lang="ts">
  import Attente from '../../composants/Attente.svelte'
  import Bouton from '../../composants/Bouton.svelte'
  import PhraseErreur from '../../composants/PhraseErreur.svelte'
  import { app } from '../../lib/application.svelte'
  import { quiDure } from '../../lib/attente'
  import { Essai } from '../../lib/essai.svelte'
  import { t } from '../../lib/textes'
  import CaseDeReglage from './CaseDeReglage.svelte'

  const { reglages } = $derived(app)
  const essai = new Essai()
  let adresseEnRoute = $state(false)
  let webhook = $state('')
  let essaiParti = $state(false)

  const garderAdresse = () =>
    essai.faire(async () => {
      const url = webhook.trim()
      if (!url) return
      adresseEnRoute = true
      await app.moteur.reglerDiscord(url).finally(() => (adresseEnRoute = false))
      app.reglages = { ...reglages, discordConfigure: true }
      await app.ecrireReglages({ discordActif: true })
      webhook = ''
    })
  const retirerAdresse = () =>
    essai.faire(async () => {
      await app.moteur.reglerDiscord(null)
      app.reglages = { ...reglages, discordConfigure: false }
      essaiParti = false
    })
  const envoyerEssai = () =>
    essai.faire(async () => {
      essaiParti = false
      await app.moteur.testerDiscord()
      essaiParti = true
    })
</script>

<div class="etiquette">
  <label for="webhook">{t('reglages.discord')}</label>
  {#if reglages.discordConfigure}
    <CaseDeReglage cle="discordActif">{t('reglages.discord_actif')}</CaseDeReglage>
    <div class="rang">
      <Bouton onclick={envoyerEssai}>
        {t(essaiParti ? 'reglages.discord_essai_parti' : 'reglages.discord_essai')}
      </Bouton>
      <Bouton onclick={retirerAdresse}>{t('reglages.discord_retirer')}</Bouton>
    </div>
  {:else}
    <input
      id="webhook"
      class="champ"
      type="url"
      autocomplete="off"
      spellcheck="false"
      placeholder={t('reglages.discord_vide')}
      disabled={adresseEnRoute}
      bind:value={webhook}
      onchange={garderAdresse}
    />
    {#if adresseEnRoute}
      <Attente texte={t('reglages.discord_verification')} />
    {/if}
    <p class="petit">
      <button
        type="button"
        class="lien"
        onclick={quiDure(() => app.faire(app.moteur.ouvrirAideDiscord()))}
      >
        {t('reglages.discord_aide')}
      </button>
    </p>
  {/if}
  {#if essai.erreur}<PhraseErreur erreur={essai.erreur} />{/if}
</div>

<style>
  .rang {
    display: flex;
    gap: 8px;
    align-items: center;
  }
</style>
