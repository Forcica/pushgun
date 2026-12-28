<script lang="ts">
  import { ApercuDUnCote } from '../lib/apercu.svelte'
  import { comparerTextes, toutEn } from '../lib/diff'
  import type { AssetEnDouble } from '../lib/doublons'
  import { infoDuContenu, infoDuNom } from '../lib/infos'
  import type { Ligne } from '../lib/lignes'
  import { liste, t, taille } from '../lib/textes'
  import EnLecture from './EnLecture.svelte'
  import Fichier from './Fichier.svelte'
  import Infos from './Infos.svelte'
  import Modele from './Modele.svelte'
  import Sons from './Sons.svelte'
  import Texte from './Texte.svelte'
  import Toile from './Toile.svelte'

  let { c, asset }: { c: Ligne; asset: AssetEnDouble } = $props()

  const autre = $derived(asset.ailleurs[0] ?? null)
  const nom = $derived(autre?.titre ?? '')
  const empreinte = $derived(asset.fichiers.map((f) => f.taille).join())

  const leur = new ApercuDUnCote(() =>
    asset.modele || !autre || asset.genre !== 'different'
      ? null
      : { id: autre.item, chemin: autre.chemin, cote: 'workshop', empreinte },
  )
  const mien = new ApercuDUnCote(() =>
    asset.modele ? null : { id: c.id, chemin: asset.chemin, cote: 'dossier', empreinte },
  )

  const titres = $derived([t('doublons.dans', { nom }), t('apercu.ta_version')] as const)
  const vue = $derived(mien.lu)
  const manque = $derived(leur.vue === 'erreur')
  const couches = $derived([
    ...(leur.lu ? [{ titre: titres[0], apercu: leur.lu }] : []),
    ...(vue
      ? [
          {
            titre: titres[1],
            apercu: vue,
            ...(manque && { detail: t('doublons.pas_sur_ce_pc', { nom }) }),
          },
        ]
      : []),
  ])
  const lignes = $derived.by(() => {
    const texte = vue?.texte ?? ''
    const autreTexte = leur.lu?.texte
    return autreTexte === null || autreTexte === undefined
      ? toutEn(texte, ' ')
      : comparerTextes(autreTexte, texte)
  })
  const phrase = $derived(
    t(`doublons.dire.${asset.modele ? 'modele' : 'fichier'}.${asset.genre}`, {
      nom,
      ...(asset.genre === 'copie' && { chemin: autre?.chemin ?? '' }),
    }),
  )
</script>

{#if asset.modele}
  <Modele
    chemin={asset.chemin}
    connus={asset.fichiers}
    apercu={null}
    cotes={[
      { titre: titres[0], fichiers: autre?.fichiers ?? [] },
      { titre: titres[1], fichiers: asset.fichiers },
    ]}
    retire={false}
    texte={t(`doublons.genre.${asset.genre}`)}
  />
{:else if mien.vue === 'lecture' || leur.vue === 'lecture'}
  <EnLecture />
{:else if vue?.genre === 'image'}
  <Toile {couches} />
{:else if vue?.genre === 'texte'}
  <Texte
    {lignes}
    chemin={asset.chemin}
    cotes={leur.lu ? { moins: titres[0], plus: titres[1] } : null}
    note={couches.at(-1)}
  />
{:else if vue?.genre === 'son'}
  <Sons pistes={couches} />
{:else}
  <Fichier
    type={asset.type}
    chemin={asset.chemin}
    texte={vue ? t(`doublons.genre.${asset.genre}`) : t('apercu.illisible')}
  />
{/if}
<div class="dire">
  <p>{phrase}</p>
  {#if asset.ailleurs.length > 1}
    <p class="doux">
      {t('doublons.aussi_dans', { noms: liste(asset.ailleurs.slice(1).map((a) => a.titre)) })}
    </p>
  {/if}
</div>
<Infos
  {c}
  infos={[
    infoDuNom(asset.chemin),
    ...infoDuContenu(vue, null, 'ici'),
    { valeur: taille(asset.taille), legende: t('info.taille') },
  ]}
/>

<style>
  .dire {
    flex: none;
    padding: 16px 24px 4px;
    background: var(--fond);
    overflow-wrap: anywhere;
  }
</style>
