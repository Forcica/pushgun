<script lang="ts">
  import { ApercuDUnCote, sourceDe } from '../lib/apercu.svelte'
  import { app } from '../lib/application.svelte'
  import type { Asset } from '../lib/assets'
  import { comparerTextes, toutEn } from '../lib/diff'
  import { infoDeLaTaille, infoDuContenu, infoDuNom } from '../lib/infos'
  import type { Ligne } from '../lib/lignes'
  import { t } from '../lib/textes'
  import type { Cote } from '../lib/types'
  import EnLecture from './EnLecture.svelte'
  import Fichier from './Fichier.svelte'
  import Infos from './Infos.svelte'
  import Modele from './Modele.svelte'
  import Sons from './Sons.svelte'
  import Texte from './Texte.svelte'
  import Toile, { type Couche } from './Toile.svelte'

  let { c, asset, sens }: { c: Ligne; asset: Asset; sens: 'publier' | 'telecharger' } = $props()

  const { genre, type } = $derived(asset)
  const existe = (cote: Cote) => {
    const remplace = cote === (sens === 'publier' ? 'dossier' : 'workshop')
    return genre !== (remplace ? 'supprime' : 'ajoute')
  }
  const enLigne = new ApercuDUnCote(() =>
    existe('workshop') ? sourceDe(c.id, asset, 'workshop') : null,
  )
  const ici = new ApercuDUnCote(() => (existe('dossier') ? sourceDe(c.id, asset, 'dossier') : null))
  const apres = $derived(sens === 'publier' ? ici : enLigne)
  const avant = $derived(sens === 'publier' ? enLigne : ici)

  const montre = $derived(genre === 'supprime' ? avant : apres)
  const vue = $derived(montre.lu)
  const coche = $derived.by(() => {
    void app.lectures.tour
    return asset.changements.every((x) => x.coche)
  })

  const retrait = $derived.by(() => {
    const quoi = type === 'modele' ? 'modele' : 'fichier'
    if (sens === 'telecharger') return t(`apercu.${quoi}_plus_en_ligne`)
    if (asset.changements.some((x) => x.exclu))
      return t(coche ? `apercu.${quoi}_exclu_retire` : `apercu.${quoi}_exclu_a_retirer`)
    return t(coche ? `apercu.${quoi}_retire` : `apercu.${quoi}_a_retirer`)
  })
  const cotes = $derived(
    [
      { titre: t('apercu.en_ligne'), lecteur: enLigne },
      { titre: t('apercu.ta_version'), lecteur: ici },
    ].filter(({ lecteur }) => lecteur.vue !== null),
  )
  const lisibles = $derived(
    cotes.flatMap(({ titre, lecteur: { lu } }) => (lu ? [{ titre, apercu: lu }] : [])),
  )
  const manque = $derived(cotes.some(({ lecteur }) => lecteur.vue === 'erreur'))
  const couches = $derived.by((): Couche[] => {
    if (lisibles.length === 2) return lisibles
    const [seule] = lisibles
    if (!seule) return []
    if (genre === 'supprime') return [{ ...seule, detail: retrait }]
    if (genre === 'ajoute') return [{ ...seule, titre: t(`apercu.nouveau.${type}`) }]
    return [{ ...seule, ...(manque && { detail: t('apercu.pas_sur_ce_pc') }) }]
  })
  const lignes = $derived.by(() => {
    const ancien = avant.lu?.texte
    const nouveau = apres.lu?.texte
    if (genre === 'supprime') return toutEn(ancien ?? '', '-')
    if (genre === 'ajoute') return toutEn(nouveau ?? '', '+')
    if (ancien === null || ancien === undefined) return toutEn(nouveau ?? '', ' ')
    return comparerTextes(ancien, nouveau ?? '')
  })
  const autreCote = $derived(sens === 'publier' ? 'en_ligne' : 'ici')
</script>

{#if type === 'modele'}
  <Modele
    chemin={asset.chemin}
    connus={asset.changements}
    apercu={vue}
    cotes={lisibles.length === 2
      ? lisibles.map(({ titre, apercu }) => ({ titre, fichiers: apercu.modele?.fichiers ?? [] }))
      : null}
    retire={genre === 'supprime'}
    texte={genre === 'supprime'
      ? retrait
      : t(genre === 'ajoute' ? 'apercu.modele_nouveau' : 'apercu.modele_modifie')}
  />
{:else if montre.vue === 'lecture' || (vue?.genre === 'image' && cotes.some((x) => x.lecteur.vue === 'lecture'))}
  <EnLecture />
{:else if vue?.genre === 'image' && couches.some(({ apercu }) => apercu.url)}
  <Toile {couches} />
{:else if vue?.genre === 'image'}
  <Fichier
    {type}
    chemin={asset.chemin}
    texte={t('apercu.sans_image')}
    note={genre === 'supprime' ? retrait : null}
    format={vue.format}
  />
{:else if vue?.genre === 'texte'}
  <Texte
    {lignes}
    chemin={asset.chemin}
    cotes={genre === 'modifie' && !manque
      ? {
          moins: cotes[sens === 'publier' ? 0 : 1]!.titre,
          plus: cotes[sens === 'publier' ? 1 : 0]!.titre,
        }
      : null}
    note={couches[0]}
  />
{:else if vue?.genre === 'son'}
  <Sons pistes={couches} />
{:else}
  <Fichier
    {type}
    chemin={asset.chemin}
    texte={montre.vue === 'erreur'
      ? t(genre === 'supprime' && sens === 'publier' ? 'apercu.pas_sur_ce_pc' : 'apercu.illisible')
      : t(`signe.${genre}`)}
    note={genre === 'supprime' ? retrait : null}
  />
{/if}
<Infos
  {c}
  infos={[
    infoDuNom(asset.chemin),
    ...infoDuContenu(vue, genre === 'modifie' ? avant.lu : null, autreCote),
    infoDeLaTaille(asset, autreCote),
  ]}
/>
