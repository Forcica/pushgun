<script lang="ts">
  import Bouton from '../../composants/Bouton.svelte'
  import { app } from '../../lib/application.svelte'
  import { remplaceLeMien } from '../../lib/assets'
  import type { Ligne } from '../../lib/lignes'
  import { choixVoulu } from '../../lib/retenue.svelte'
  import { t } from '../../lib/textes'
  import type { Garder } from '../../lib/types'
  import AnciensGardes from './AnciensGardes.svelte'
  import DeuxBoutons from './DeuxBoutons.svelte'

  let { c, conseil }: { c: Ligne; conseil: Garder | 'recents' } = $props()

  const choix = $derived(app.lectures.choix.de(c.id))
  const n = $derived(choix.fichiers)
  const seulementEnLigne = $derived(c.raisonConseil === 'seulement_en_ligne')
  const remplace = $derived(
    choix.differences.some((d) => d.conseil === 'leur' && remplaceLeMien(d)),
  )

  function choisirTous(garder: Garder) {
    choixVoulu()
    choix.choisirReste(garder)
  }
</script>

{#if conseil === 'mien'}
  <p class="doux">{t('choix.raison.mien', { n })}</p>
{:else if conseil === 'recents'}
  <p class="doux">{t('choix.raison.recents')}</p>
{/if}
{#if remplace}
  <div class="doux"><AnciensGardes /></div>
{/if}
<DeuxBoutons>
  {#if conseil !== 'mien'}
    <Bouton tout onclick={() => choisirTous('mien')}>
      {t(seulementEnLigne ? 'choix.ne_pas_les_prendre' : 'choix.garder_les_miens', { n })}
    </Bouton>
  {/if}
  {#if conseil !== 'leur'}
    <Bouton tout onclick={() => choisirTous('leur')}>{t('choix.garder_les_leurs', { n })}</Bouton>
  {/if}
</DeuxBoutons>
<Bouton
  plein
  large
  principal
  ecrit
  desactive={!app.steam.connecte}
  onclick={() => app.envois.suivreLeConseil(c.id)}
>
  {#if conseil === 'mien'}
    {t('choix.garder_mes', { n })}
  {:else if conseil === 'recents'}
    {t('choix.garder_recents')}
  {:else if seulementEnLigne}
    {t('agir.telecharger', { n })}
  {:else}
    {t('choix.garder_les_leurs', { n })}
  {/if}
</Bouton>
