<script lang="ts">
  import Icone from '../../composants/Icone.svelte'
  import { app } from '../../lib/application.svelte'
  import { bulleSiCoupe, infobulle } from '../../lib/infobulle'
  import type { Ligne } from '../../lib/lignes'
  import { lisible } from '../../lib/lisible'
  import type { RechercheDeDoublons } from '../../lib/recherche.svelte'
  import { dateRelative, t } from '../../lib/textes'
  import type { Doublons } from '../../lib/types'

  let {
    c,
    recherche,
    resultat,
    titre,
    active,
  }: {
    c: Ligne
    recherche: RechercheDeDoublons
    resultat: Doublons
    titre: string
    active: boolean
  } = $props()

  const occupe = $derived(active || recherche.occupe !== null)
</script>

<div class="collection">
  <b class="deux-lignes" data-nom {@attach bulleSiCoupe(titre)}>
    {lisible(titre)}
  </b>
  <button
    type="button"
    class="icone nue"
    aria-label={t('doublons.relire')}
    disabled={occupe || !app.steam.connecte}
    onclick={() => app.doublons.chercher(c.id, false)}
    {@attach infobulle(t('doublons.relire'))}
  >
    <Icone nom="relire" />
  </button>
  <button type="button" class="lien" disabled={occupe} onclick={() => (recherche.changer = true)}>
    {t('doublons.changer')}
  </button>
  <p class="doux petit">
    {resultat.compares
      ? t('doublons.compares', {
          n: resultat.compares,
          date: dateRelative(resultat.verifieLe, app.maintenant),
        })
      : t('doublons.rien_compare')}
  </p>
</div>

<style>
  .collection {
    display: grid;
    flex: none;
    grid-template-columns: minmax(0, 1fr) auto auto;
    gap: 0 6px;
    align-items: center;
    padding: 4px 24px 10px;
  }
  .collection p {
    grid-column: 1 / -1;
  }
  .lien:disabled {
    opacity: 0.45;
  }
  b {
    font-weight: 600;
  }
</style>
