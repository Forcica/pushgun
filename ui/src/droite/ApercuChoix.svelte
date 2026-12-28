<script lang="ts">
  import Bouton from '../composants/Bouton.svelte'
  import Icone from '../composants/Icone.svelte'
  import { ApercuDUnCote, sourceDe } from '../lib/apercu.svelte'
  import { app } from '../lib/application.svelte'
  import type { Asset, Difference } from '../lib/assets'
  import { comparerTextes, toutEn } from '../lib/diff'
  import { infoDuContenu, infoDuNom } from '../lib/infos'
  import type { Ligne } from '../lib/lignes'
  import { choixVoulu } from '../lib/retenue.svelte'
  import {
    absence,
    autrui,
    datesCoteACote,
    garderLAutre,
    garderLeMien,
    t,
    taille,
    titreDeLAutre,
  } from '../lib/textes'
  import type { Garder } from '../lib/types'
  import EnLecture from './EnLecture.svelte'
  import Infos from './Infos.svelte'
  import Modele from './Modele.svelte'
  import Sons from './Sons.svelte'
  import Texte from './Texte.svelte'
  import Toile from './Toile.svelte'

  let { c, difference }: { c: Ligne; difference: Difference } = $props()

  function choisir(garder: Garder) {
    choixVoulu()
    choix.choisir(difference, garder)
  }

  const present = (a: Asset | null) => (a && a.genre !== 'supprime' ? a : null)
  const mien = $derived(present(difference.mien))
  const leur = $derived(present(difference.leur))
  const auteur = $derived(autrui(c, app.moi))
  const choix = $derived(app.lectures.choix.de(c.id))
  const garde = $derived(choix.garde(difference.cle))

  const ici = new ApercuDUnCote(() => mien && sourceDe(c.id, mien, 'dossier'))
  const enLigne = new ApercuDUnCote(() => leur && sourceDe(c.id, leur, 'workshop'))

  const dates = $derived(datesCoteACote(c.date, mien?.date, app.maintenant))
  const cotes = $derived([
    {
      garder: 'leur' as Garder,
      titre: titreDeLAutre(auteur),
      asset: leur,
      date: dates[0],
      lecteur: enLigne,
      bouton: garderLAutre(difference.cas, auteur),
    },
    {
      garder: 'mien' as Garder,
      titre: t('choix.la_mienne'),
      asset: mien,
      date: dates[1],
      lecteur: ici,
      bouton: garderLeMien(difference.cas),
    },
  ])
  const presents = $derived(cotes.filter(({ asset }) => asset))
  const seul = $derived(presents.length === 1 ? presents[0]! : null)
  const gestes = $derived(seul ? [seul, cotes.find((x) => x !== seul)!] : cotes)

  const lus = $derived(
    presents.flatMap(({ titre, garder, lecteur: { lu } }) =>
      lu ? [{ titre, apercu: lu, pris: garde === garder }] : [],
    ),
  )
  const enLecture = $derived(presents.some(({ lecteur }) => lecteur.vue === 'lecture'))
  const genre = $derived(
    lus.length === presents.length &&
      lus.every(({ apercu }) => apercu.genre === lus[0]!.apercu.genre)
      ? lus[0]!.apercu.genre
      : 'aucun',
  )
  const lignes = $derived.by(() => {
    const [a, b] = lus.map(({ apercu }) => apercu.texte ?? '')
    return b === undefined ? toutEn(a ?? '', ' ') : comparerTextes(a!, b)
  })
</script>

{#if enLecture}
  <EnLecture />
{:else if genre === 'image'}
  <Toile couches={lus} />
{:else if genre === 'texte'}
  <Texte
    {lignes}
    chemin={difference.chemin}
    cotes={seul ? null : { moins: lus[0]!.titre, plus: lus[1]!.titre }}
    note={lus[0]}
  />
{:else if genre === 'son'}
  <Sons pistes={lus} />
{:else}
  <Modele
    type={difference.type}
    chemin={difference.chemin}
    connus={(seul?.asset ?? presents[0]!.asset!).changements}
    apercu={null}
    cotes={seul
      ? null
      : presents.map(({ titre, asset }) => ({ titre, fichiers: asset!.changements }))}
    retire={true}
    texte={seul ? seul.titre : t('choix.differentes')}
  />
{/if}

<div class="gestes" role="group" aria-label={t('choix.versions')}>
  {#if seul}<p class="absence">{absence(difference.cas, auteur)}</p>{/if}
  {#each gestes as { garder, date, bouton, asset } (garder)}
    <div>
      <p class="doux petit">
        {#if asset}{date}{/if}
        {#if difference.conseil === garder}<b>{t('choix.conseillee')}</b>{/if}
      </p>
      <div class={['geste', { pris: garde === garder }]}>
        <Bouton tout onclick={() => choisir(garder)}>
          {#if garde === garder}<Icone nom="oui" />{/if}{bouton}
        </Bouton>
      </div>
    </div>
  {/each}
</div>
<Infos
  {c}
  infos={[
    infoDuNom(difference.chemin),
    ...infoDuContenu(ici.lu ?? enLigne.lu, ici.lu && enLigne.lu, 'en_ligne'),
    ...presents.map(({ asset, garder }) => ({
      valeur: taille(asset!.taille),
      legende: t(garder === 'leur' ? 'apercu.en_ligne' : 'apercu.ta_version'),
    })),
  ]}
/>

<style>
  .gestes {
    display: grid;
    flex: none;
    grid-template-columns: 1fr 1fr;
    gap: 4px 10px;
    padding: 14px 24px 6px;
    background: var(--fond);
  }
  .gestes > div {
    display: grid;
    grid-row: span 2;
    grid-template-rows: subgrid;
    gap: 6px;
  }
  .absence {
    grid-column: 1 / -1;
  }
  .petit {
    display: flex;
    flex-wrap: wrap;
    gap: 0 8px;
    align-self: end;
  }
  b {
    color: var(--texte);
    font-weight: 600;
  }
  .geste {
    border-radius: 9px;
  }
  .pris {
    outline: 2px solid var(--texte);
  }
  .pris:has(:global(:focus-visible)) {
    outline-color: transparent;
  }
</style>
