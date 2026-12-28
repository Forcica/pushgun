<script lang="ts">
  import Chemin from '../composants/Chemin.svelte'
  import { app } from '../lib/application.svelte'
  import type { Ligne } from '../lib/lignes'
  import type { ListeDuContent } from '../lib/liste.svelte'
  import { t } from '../lib/textes'
  import ApercuAsset from './ApercuAsset.svelte'
  import ApercuChoix from './ApercuChoix.svelte'
  import DossierInconnu from './DossierInconnu.svelte'
  import DroiteDoublons from './DroiteDoublons.svelte'
  import Infos from './Infos.svelte'
  import PageWorkshop from './PageWorkshop.svelte'
  import Panneau from './Panneau.svelte'
  import Repos from './Repos.svelte'
  import UneVersion from './UneVersion.svelte'

  let { c, liste }: { c: Ligne; liste: ListeDuContent } = $props()

  const vue = $derived(app.contents.vue(c.id))
  const rapport = $derived(app.lectures.rapports.get(c.id))
  const remarque = $derived.by(() => {
    if (!vue.remarque || !rapport) return null
    return vue.remarque === 'interdits'
      ? { titre: t('apercu.interdits'), chemins: rapport.interdits.map((x) => x.chemin) }
      : { titre: t('apercu.hors_liste'), chemins: rapport.horsListe }
  })
  const versions = $derived(app.lectures.versions.get(c.id))
  const version = $derived(versions?.find((v) => v.version === vue.version) ?? versions?.[0])
  const { ouvert } = $derived(liste)

  const montreUnFichier = $derived(
    vue.onglet === 'doublons'
      ? !app.doublons.de(c.id).demande && app.doublons.de(c.id).ouvert !== null
      : vue.onglet === 'changements' && !c.lien && !remarque && ouvert !== null,
  )
</script>

<section class="droite">
  {#if c.lien}
    <DossierInconnu {c} lien={c.lien} />
  {:else if vue.onglet === 'doublons'}
    <DroiteDoublons {c} />
  {:else if vue.onglet === 'fiche'}
    <PageWorkshop {c} />
  {:else if vue.onglet === 'historique'}
    {#if version}
      <UneVersion {c} {version} />
    {/if}
  {:else if remarque}
    <Panneau titre={remarque.titre} texte={t('apercu.type_refuse')}>
      {#each remarque.chemins.slice(0, 500) as chemin (chemin)}
        <li><Chemin {chemin} /></li>
      {/each}
    </Panneau>
  {:else if ouvert}
    {#if ouvert.difference}
      <ApercuChoix {c} difference={ouvert.difference} />
    {:else}
      <ApercuAsset {c} asset={ouvert} sens={liste.sens === 'publier' ? 'publier' : 'telecharger'} />
    {/if}
  {:else if liste.repos}
    <Repos {c} />
  {:else if !liste.enLecture}
    <PageWorkshop {c} />
  {/if}
  {#if !montreUnFichier}<Infos {c} />{/if}
</section>

<style>
  .droite {
    display: flex;
    flex-direction: column;
    min-height: 0;
    background: var(--toile);
  }
</style>
