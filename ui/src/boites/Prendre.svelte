<script lang="ts">
  import { untrack } from 'svelte'
  import Bouton from '../composants/Bouton.svelte'
  import ListeEnLigne from '../composants/ListeEnLigne.svelte'
  import { app } from '../lib/application.svelte'
  import { nomPourWindows } from '../lib/chemins'
  import { t } from '../lib/textes'
  import type { Id } from '../lib/types'
  import Boite from './Boite.svelte'

  let choisi = $state<Id | null>(null)
  const dossierNeuf = $derived(
    nomPourWindows(app.contents.parId.get(choisi ?? '')?.titreWorkshop ?? ''),
  )

  untrack(() => {
    if (app.premier && app.steam.connecte) void app.dossiers.commencerSans()
  })

  function telecharger() {
    if (!choisi || app.lecture || !app.steam.connecte) return
    app.contents.recherche = ''
    app.contents.choisir(choisi)
    app.boite = null
    void app.envois.telechargerDans(choisi)
  }
</script>

<Boite titre={t('gauche.prendre')}>
  <ListeEnLigne contents={app.contents.groupes.loin} bind:choisi onvalider={telecharger} />
  {#if app.contents.groupes.loin.length}
    <p class="doux">
      {dossierNeuf ? t('agir.dossier_cree', { nom: dossierNeuf }) : t('agir.dossier_cree_sans_nom')}
    </p>
  {/if}
  {#snippet bas()}
    <Bouton onclick={() => (app.boite = null)}>{t('commun.annuler')}</Bouton>
    <Bouton plein ecrit desactive={!choisi || !app.steam.connecte} onclick={telecharger}>
      {t('agir.telecharger_dans')}
    </Bouton>
  {/snippet}
</Boite>
