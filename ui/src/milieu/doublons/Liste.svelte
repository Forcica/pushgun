<script lang="ts">
  import CaseDeListe from '../../composants/CaseDeListe.svelte'
  import ListeVirtuelle from '../../composants/ListeVirtuelle.svelte'
  import VignetteDAsset from '../../composants/VignetteDAsset.svelte'
  import { etatCase } from '../../lib/assets'
  import { nomDuDossier } from '../../lib/chemins'
  import type { AssetEnDouble, LigneDeDoublons } from '../../lib/doublons'
  import { bulleSiCoupe } from '../../lib/infobulle'
  import type { Ligne } from '../../lib/lignes'
  import { cheminLisible } from '../../lib/lisible'
  import type { RechercheDeDoublons } from '../../lib/recherche.svelte'
  import { choixVoulu } from '../../lib/retenue.svelte'
  import { nombre, t, taille } from '../../lib/textes'

  let {
    c,
    recherche,
    aucunParmi,
  }: { c: Ligne; recherche: RechercheDeDoublons; aucunParmi: number } = $props()

  const assetsDe = (l: LigneDeDoublons) => (l.sorte === 'genre' ? l.groupe.assets : [l.asset])
  const etat = (l: LigneDeDoublons) => etatCase(assetsDe(l), (a) => recherche.coche(a))
  function cocher(l: LigneDeDoublons) {
    choixVoulu()
    recherche.cocher(assetsDe(l), etat(l) !== true)
  }
  function choisir(l: LigneDeDoublons, source: string) {
    if (l.sorte === 'genre') {
      if (source !== 'fleche') cocher(l)
      return
    }
    if (l.cle !== recherche.ouvert?.cle) choixVoulu()
    recherche.ouvertVoulu = l.cle
    recherche.bilan = false
  }

  function ou({ ailleurs }: AssetEnDouble): string {
    const [premier, ...autres] = ailleurs
    if (!premier) return ''
    return autres.length
      ? t('doublons.dans_plusieurs', { nom: premier.titre, n: autres.length })
      : t('doublons.dans', { nom: premier.titre })
  }
  const total = (l: { fichiers: number; taille: number }) =>
    t('doublons.total', { n: l.fichiers, taille: taille(l.taille) })
  const nomLu = (l: LigneDeDoublons) =>
    l.sorte === 'genre'
      ? t('doublons.ligne_genre', {
          genre: t(`doublons.genre.${l.groupe.genre}`),
          total: total(l.groupe),
        })
      : t('doublons.ligne', {
          nom: l.asset.nom,
          ailleurs: ou(l.asset),
          taille: taille(l.asset.taille),
        })
</script>

<div class="liste">
  {#if recherche.lignes.length}
    <ListeVirtuelle
      elements={recherche.lignes}
      cleDe={(l) => l.cle}
      hauteurDe={(l) => (l.sorte === 'genre' ? 46 : 52)}
      nom={t('milieu.doublons')}
      {nomLu}
      choisi={recherche.ouvert?.cle ?? null}
      cochee={etat}
      onchoisir={choisir}
      oncocher={cocher}
    >
      {#snippet ligne(l: LigneDeDoublons, choisi: boolean)}
        <div class={['ligne', { choisi, genre: l.sorte === 'genre' }]}>
          <CaseDeListe etat={etat(l)} />
          {#if l.sorte === 'genre'}
            <b>{t(`doublons.genre.${l.groupe.genre}`)}</b>
            <span class="doux">{nombre(l.groupe.fichiers)}</span>
          {:else}
            <VignetteDAsset
              id={c.id}
              type={l.asset.type}
              chemin={l.asset.chemin}
              cote="dossier"
              empreinte={String(l.asset.taille)}
            />
            {const autre = $derived(ou(l.asset))}
            <div {@attach bulleSiCoupe(cheminLisible(l.asset.chemin), '.coupe')}>
              <p class="nom">
                <b class="coupe" data-nom>{cheminLisible(nomDuDossier(l.asset.chemin))}</b>
                {#if l.asset.modele}
                  <span class="suite doux">
                    {t('milieu.modele', { n: l.asset.fichiers.length })}
                  </span>
                {/if}
              </p>
              <p class="doux petit coupe" data-nom {@attach bulleSiCoupe(autre)}>{autre}</p>
            </div>
          {/if}
        </div>
      {/snippet}
    </ListeVirtuelle>
  {:else if aucunParmi}
    <p class="seul doux">{t('doublons.aucun', { n: aucunParmi })}</p>
  {/if}
</div>

<style>
  .seul {
    padding: 14px 12px;
  }
  .liste {
    flex: 1;
    min-height: 0;
  }
  .liste {
    padding-inline: 12px;
  }
  b {
    font-weight: 600;
  }
  .ligne {
    display: flex;
    gap: 12px;
    align-items: center;
    height: 52px;
    padding: 0 12px;
    border-radius: 9px;
    line-height: 18px;
  }
  .ligne > div {
    flex: 1;
  }
  .ligne:hover {
    background: var(--survol);
  }
  .ligne.choisi {
    background: var(--choisi);
  }
  .ligne.genre {
    gap: 8px;
    height: 46px;
    padding-block-start: 12px;
    background: none;
    font-size: 12.5px;
  }
  .genre > :global([data-coche]) {
    margin-inline-end: -6px;
  }
  .nom {
    display: flex;
    gap: 6px;
    white-space: nowrap;
  }
  .suite {
    flex: none;
  }
</style>
