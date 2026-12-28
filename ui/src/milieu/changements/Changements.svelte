<script lang="ts">
  import Attente from '../../composants/Attente.svelte'
  import CaseDeListe from '../../composants/CaseDeListe.svelte'
  import ListeVirtuelle from '../../composants/ListeVirtuelle.svelte'
  import MenuTri from '../../composants/MenuTri.svelte'
  import { app } from '../../lib/application.svelte'
  import { estCoche, etatCase, type LigneDAssets } from '../../lib/assets'
  import type { Ligne } from '../../lib/lignes'
  import type { ListeDuContent } from '../../lib/liste.svelte'
  import { choixVoulu } from '../../lib/retenue.svelte'
  import { nombre, t, taille } from '../../lib/textes'
  import { TRIS_DE_FICHIERS } from '../../lib/tri'
  import type { Changement } from '../../lib/types'
  import { doubleDe, etatDe, pourquoiVide } from './lecture'
  import LigneDeFichier from './LigneDeFichier.svelte'

  let { c, liste }: { c: Ligne; liste: ListeDuContent } = $props()

  const vue = $derived(app.contents.vue(c.id))
  const publie = $derived(liste.sens === 'publier')
  const changementsDe = (l: LigneDAssets) =>
    l.sorte === 'type' ? l.groupe.elements.flatMap((e) => e.changements) : l.element.changements
  function caseDe(l: LigneDAssets): boolean | 'mixed' {
    void app.lectures.tour
    return etatCase(changementsDe(l), estCoche)
  }
  function cocher(changements: Changement[]) {
    if (!liste.cases) return
    choixVoulu()
    app.lectures.cocher(
      c.id,
      changements.map((x) => x.chemin),
      etatCase(changements, estCoche) !== true,
    )
  }
  function choisir(l: LigneDAssets, source: string) {
    if (l.sorte === 'type') {
      if (source !== 'fleche') cocher(changementsDe(l))
      return
    }
    if (l.cle !== liste.ouvert?.cle) choixVoulu()
    vue.asset = l.cle
    vue.remarque = null
  }

  function nomLu(l: LigneDAssets): string {
    if (l.sorte === 'type')
      return t('milieu.ligne_type', {
        type: t(`types.titre.${l.groupe.type}`),
        n: l.groupe.fichiers,
        taille: taille(l.groupe.taille),
      })
    const enDouble = doubleDe(c, l.element)
    const valeurs = {
      nom: l.element.nom,
      signe: t(`signe.${etatDe(c, l.element)}`),
      taille: taille(l.element.taille),
    }
    return enDouble
      ? t('milieu.ligne_double', { ...valeurs, double: enDouble })
      : t('milieu.ligne', valeurs)
  }
</script>

{#if liste.lignes.length}
  {const total = $derived(
    t('milieu.total', {
      n: liste.changements.length,
      taille: taille(liste.taille),
    }),
  )}
  <div class="haut">
    {#if publie}
      <label>
        <input
          type="checkbox"
          aria-label={t('milieu.tout_cocher')}
          disabled={!liste.cases}
          checked={liste.tout === true}
          indeterminate={liste.tout === 'mixed'}
          onclick={(e) => {
            e.preventDefault()
            cocher(liste.changements)
          }}
        />
        {total}
      </label>
    {:else}
      <span>{total}</span>
    {/if}
    <MenuTri
      tris={TRIS_DE_FICHIERS}
      tri={app.contents.triDeFichiers}
      onchoisir={(tri) => app.contents.trierFichiers(tri)}
    />
  </div>
{/if}
<div class="fichiers">
  {#if liste.enLecture}
    <div class="seul"><Attente texte={t('milieu.lecture')} /></div>
  {:else if !liste.lignes.length}
    <p class="seul doux">{pourquoiVide(c)}</p>
  {:else}
    <ListeVirtuelle
      elements={liste.lignes}
      cleDe={(l) => l.cle}
      hauteurDe={(l) => (l.sorte === 'type' ? 38 : 52)}
      nom={t('milieu.changements')}
      {nomLu}
      choisi={vue.remarque ? null : (liste.ouvert?.cle ?? null)}
      atteignable={(l) => l.sorte === 'asset' || liste.cases}
      cochee={publie ? caseDe : undefined}
      onchoisir={choisir}
      oncocher={(l) => cocher(changementsDe(l))}
    >
      {#snippet ligne(l: LigneDAssets, choisi: boolean)}
        {#if l.sorte === 'type'}
          <div class="type">
            {#if publie}<CaseDeListe etat={caseDe(l)} desactive={!liste.cases} />{/if}
            <b>{t(`types.titre.${l.groupe.type}`)}</b>
            <span class="doux">{nombre(l.groupe.fichiers)}</span>
          </div>
        {:else}
          <LigneDeFichier {c} e={l.element} {liste} coche={publie ? caseDe(l) : null} {choisi} />
        {/if}
      {/snippet}
    </ListeVirtuelle>
  {/if}
</div>

<style>
  .haut {
    display: flex;
    flex: none;
    gap: 10px;
    align-items: center;
    justify-content: space-between;
    min-height: 32px;
    padding: 0 18px 2px 24px;
    color: var(--doux);
    font-size: 12.5px;
  }
  label {
    display: flex;
    gap: 12px;
    align-items: center;
  }
  .fichiers {
    flex: 1;
    min-height: 0;
    padding-inline: 12px;
  }
  .seul {
    padding: 14px 12px;
  }
  .type {
    display: flex;
    gap: 8px;
    align-items: center;
    height: 38px;
    padding: 8px 12px 0;
    font-size: 12.5px;
  }
  .type > :global([data-coche]) {
    margin-inline-end: -6px;
  }
  b {
    font-weight: 600;
  }
</style>
