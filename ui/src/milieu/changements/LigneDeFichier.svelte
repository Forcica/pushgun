<script lang="ts">
  import CaseDeListe from '../../composants/CaseDeListe.svelte'
  import Etat from '../../composants/Etat.svelte'
  import Icone from '../../composants/Icone.svelte'
  import VignetteDAsset from '../../composants/VignetteDAsset.svelte'
  import type { Element } from '../../lib/assets'
  import { nomDuDossier } from '../../lib/chemins'
  import { bulleSiCoupe, infobulle } from '../../lib/infobulle'
  import type { Ligne } from '../../lib/lignes'
  import { cheminLisible } from '../../lib/lisible'
  import type { ListeDuContent } from '../../lib/liste.svelte'
  import Detail from '../Detail.svelte'
  import { doubleDe, etatDe } from './lecture'

  let {
    c,
    e,
    liste,
    coche,
    choisi,
  }: {
    c: Ligne
    e: Element
    liste: ListeDuContent
    coche: boolean | 'mixed' | null
    choisi: boolean
  } = $props()

  const enDouble = $derived(doubleDe(c, e))
  const cote = $derived(
    (liste.sens === 'publier') === (e.genre !== 'supprime') ? 'dossier' : 'workshop',
  )
</script>

<div class={['ligne', { choisi }]}>
  {#if coche !== null}<CaseDeListe etat={coche} desactive={!liste.cases} />{/if}
  <VignetteDAsset
    id={c.id}
    type={e.type}
    chemin={e.chemin}
    {cote}
    empreinte={e.changements[0]!.empreinte}
  />
  <span class="noms" {@attach bulleSiCoupe(cheminLisible(e.chemin), '.coupe')}>
    <b class="coupe" data-nom>{cheminLisible(nomDuDossier(e.chemin))}</b>
    <Detail chemin={e.chemin} octets={e.taille} fichiers={e.modele ? e.changements.length : null} />
  </span>
  {#if enDouble}
    <span class="double" role="img" aria-label={enDouble} {@attach infobulle(enDouble)}>
      <Icone nom="double" />
    </span>
  {/if}
  <Etat etat={etatDe(c, e)} />
</div>

<style>
  .ligne {
    display: flex;
    gap: 12px;
    align-items: center;
    height: 52px;
    padding: 0 12px;
    border-radius: 9px;
  }
  .ligne:hover {
    background: var(--survol);
  }
  .ligne.choisi {
    background: var(--choisi);
  }
  b {
    font-weight: 600;
  }
  .noms {
    display: grid;
    flex: 1;
    line-height: 18px;
  }
  .double {
    color: var(--jaune);
  }
</style>
