<script lang="ts">
  import Bouton from '../composants/Bouton.svelte'
  import { app } from '../lib/application.svelte'
  import type { Ligne } from '../lib/lignes'
  import { lisible } from '../lib/lisible'
  import { nombre, t, taille } from '../lib/textes'
  import ApercuDoublon from './ApercuDoublon.svelte'
  import Panneau from './Panneau.svelte'

  let { c }: { c: Ligne } = $props()

  const recherche = $derived(app.doublons.de(c.id))
  const resultat = $derived(recherche.resultat)
  const titre = $derived.by(() => {
    if (recherche.bilan || recherche.lignes.length || !resultat)
      return t('doublons.bilan.collection')
    if (resultat.compares) return t('doublons.bilan.aucun')
    return t(resultat.aTelecharger.length ? 'doublons.rien_compare' : 'doublons.bilan.vides')
  })
</script>

{#if recherche.demande}
  <Panneau titre={t('doublons.comment.titre')}>
    {#each ['copier', 'comparer', 'choisir'] as const as etape, i (etape)}
      <li>
        <span class="rond">{nombre(i + 1)}</span>
        <span class="phrase">{t(`doublons.comment.${etape}`)}</span>
      </li>
    {/each}
  </Panneau>
{:else if recherche.ouvert}
  <ApercuDoublon {c} asset={recherche.ouvert} />
{:else if recherche.fait && !recherche.bilan}
  <Panneau
    titre={t('doublons.fait.titre', { n: recherche.fait.n })}
    texte={t('doublons.fait.texte')}
  >
    <li>
      <span>{t('doublons.gardes', { jours: app.reglages.joursSauvegarde })}</span>
      <Bouton onclick={() => app.faire(app.moteur.ouvrirSauvegardes())}>
        {t('agir.voir_anciens')}
      </Bouton>
    </li>
  </Panneau>
{:else if resultat?.collection}
  <Panneau {titre}>
    <li>
      <span>{t('doublons.bilan.compares')}</span><span class="doux">
        {nombre(resultat.compares)}
      </span>
    </li>
    {#if resultat.aTelecharger.length}
      <li>
        <span>{t('groupe.loin')}</span>
        <span class="doux">{nombre(resultat.aTelecharger.length)}</span>
      </li>
    {/if}
    {#if resultat.illisibles.length}
      <li>
        <span>{t('doublons.bilan.illisibles')}</span>
        <span class="doux">{nombre(resultat.illisibles.length)}</span>
      </li>
    {/if}
    {#snippet suite()}
      {#if resultat.illisibles.length}
        <h3>{t('doublons.bilan.illisibles')}</h3>
        <p class="doux">{t('doublons.bilan.pourquoi')}</p>
        <ul class="noms">
          {#each resultat.illisibles as x (x.item)}
            {#if x.titre}
              <li data-nom>{lisible(x.titre)}</li>
            {:else}
              <li>{t('doublons.bilan.numero', { item: x.item })}</li>
            {/if}
          {/each}
        </ul>
      {/if}
      {#if resultat.aTelecharger.length}
        <h3>{t('groupe.loin')}</h3>
        <ul class="noms">
          {#each resultat.aTelecharger as x (x.item)}
            <li>
              <span data-nom>{lisible(x.titre)}</span><span class="doux">{taille(x.taille)}</span>
            </li>
          {/each}
        </ul>
      {/if}
    {/snippet}
  </Panneau>
{/if}

<style>
  h3 {
    margin-block-start: 22px;
  }
  .noms {
    margin-block-start: 6px;
  }
  .noms li {
    display: flex;
    gap: 16px;
    justify-content: space-between;
    padding: 5px 0;
    overflow-wrap: anywhere;
  }
  .noms .doux {
    flex: none;
  }
  .phrase {
    flex: 1;
  }
  .rond {
    display: grid;
    flex: none;
    place-items: center;
    width: 24px;
    height: 24px;
    border-radius: 50%;
    background: var(--choisi);
    font-size: 13px;
    font-weight: 600;
  }
</style>
