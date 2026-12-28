<script lang="ts">
  import Bouton from '../composants/Bouton.svelte'
  import { app } from '../lib/application.svelte'
  import type { Ligne } from '../lib/lignes'
  import { lisible } from '../lib/lisible'
  import { dateRelative, nombre, t } from '../lib/textes'
  import Panneau from './Panneau.svelte'

  let { c }: { c: Ligne } = $props()

  const fiche = $derived(app.lectures.fiches.get(c.id) ?? null)
  const enLecture = $derived(!fiche && app.lectures.etatsDesFiches.get(c.id) === 'lecture')
  const date = (secondes: number | null) => dateRelative(secondes, app.maintenant, true)

  let copie = $state<string | null>(null)
  function copier() {
    const { id } = c
    app.faire(
      app.fenetre
        .copier(`https://steamcommunity.com/sharedfiles/filedetails/?id=${id}`)
        .then(() => {
          copie = id
          setTimeout(() => copie === id && (copie = null), 2000)
        }),
    )
  }
</script>

{#snippet attente()}
  <span class="doux" role="img" aria-label={t('fiche.lecture')}>
    <i class="fleche-qui-passe attente"></i>
  </span>
{/snippet}

<Panneau titre={lisible(c.titreWorkshop) || c.nom} nom texte={t('page.titre')}>
  <li>
    <span>{t('page.abonnes')}</span>
    {#if enLecture}
      {@render attente()}
    {:else if fiche}
      <span class="doux">
        {#if fiche.abonnes === null}{t('page.inconnu')}{:else}{nombre(fiche.abonnes)}{/if}
      </span>
    {/if}
  </li>
  <li>
    <span>{t('page.cree')}</span>
    {#if enLecture}
      {@render attente()}
    {:else if fiche}
      <span class="doux">{date(fiche.creeLe)}</span>
    {/if}
  </li>
  <li>
    <span>{t('page.mis_a_jour')}</span><span class="doux">{date(fiche?.majLe ?? c.date)}</span>
  </li>
  <li>
    <span>{t('page.partager')}</span>
    <Bouton onclick={copier}>{t(copie === c.id ? 'page.lien_copie' : 'page.copier_lien')}</Bouton>
  </li>
</Panneau>

<style>
  .attente {
    display: block;
  }
</style>
