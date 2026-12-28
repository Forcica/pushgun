<script lang="ts">
  import Bouton from '../../composants/Bouton.svelte'
  import { app } from '../../lib/application.svelte'
  import type { Asset } from '../../lib/assets'
  import type { Ligne } from '../../lib/lignes'
  import type { ListeDuContent } from '../../lib/liste.svelte'
  import { choixVoulu } from '../../lib/retenue.svelte'
  import {
    autrui,
    boutonDuTelechargement,
    compteDesChoix,
    etapeUne,
    phraseDAvis,
    t,
  } from '../../lib/textes'
  import type { Garder } from '../../lib/types'
  import DeuxBoutons from './DeuxBoutons.svelte'
  import NoteEnLigne from './NoteEnLigne.svelte'

  let { c, liste }: { c: Ligne; liste: ListeDuContent } = $props()

  const choix = $derived(app.lectures.choix.de(c.id))
  const { restants, differences } = $derived(choix)

  const retires = (mien: Asset | null) =>
    (mien?.changements ?? []).map((x) => ({ ...x, genre: 'supprime' as const }))
  const aPrendre = $derived([
    ...choix.pris.flatMap((d) => d.leur?.changements ?? retires(d.mien)),
    ...liste.autres,
  ])

  function choisirLeReste(garder: Garder) {
    choixVoulu()
    choix.choisirReste(garder)
  }
</script>

{#if choix.intact && (c.raisonConseil === 'dates_douteuses' || c.raisonConseil === 'melange')}
  <p class="doux">{t(`choix.raison.${c.raisonConseil}`)}</p>
{/if}
{#if choix.avis}
  <p role="status">{phraseDAvis(choix.avis.noms, choix.avis.ou)}</p>
{:else if restants.length}
  <p>{compteDesChoix(differences.length, restants.length)}</p>
{:else if differences.length && app.envois.resteAPublier(c.id)}
  <p role="status">
    {etapeUne(
      choix.gardes.map((d) => d.type),
      liste.autres,
      autrui(c, app.moi),
    )}
  </p>
{/if}
<NoteEnLigne {c} />
{#if restants.length > 1}
  <DeuxBoutons>
    <Bouton tout onclick={() => choisirLeReste('mien')}>{t('choix.tous_les_miens')}</Bouton>
    <Bouton tout onclick={() => choisirLeReste('leur')}>{t('choix.tous_en_ligne')}</Bouton>
  </DeuxBoutons>
{/if}
<Bouton
  plein
  large
  principal
  ecrit
  desactive={restants.length > 0 || !differences.length || !app.steam.connecte}
  onclick={() => app.envois.appliquerChoix(c.id)}
>
  {#if restants.length === 1}
    {t(`choix.bouton.${restants[0]!.type}`)}
  {:else if restants.length || !differences.length}
    {t('choix.bouton.autre')}
  {:else if aPrendre.length}
    {boutonDuTelechargement(aPrendre, aPrendre.length)}
  {:else}
    {t('agir.garder_mes_fichiers')}
  {/if}
</Bouton>
