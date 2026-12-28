<script lang="ts">
  import Bouton from '../composants/Bouton.svelte'
  import Icone from '../composants/Icone.svelte'
  import LienNouveautes from '../composants/LienNouveautes.svelte'
  import MarcheMiseAJour from '../composants/MarcheMiseAJour.svelte'
  import { app } from '../lib/application.svelte'
  import { quiDure } from '../lib/attente'
  import { phrasesDErreur, t } from '../lib/textes'

  const maj = $derived(app.miseAJour)
  const { bande } = $derived(maj)
  $effect(() => maj.suivre(app.taches.actives.length > 0, app.assistant.attend))

  const refus = $derived.by(() => {
    if (!maj.erreur) return null
    const { titre, detail } = phrasesDErreur(maj.erreur)
    return t('bande.erreur', { titre, detail })
  })
  const phrase = $derived.by(() => {
    const outil = app.nom
    switch (bande) {
      case 'avance':
        return t(maj.etat?.phase === 'installation' ? 'maj.installation' : 'maj.fermeture', {
          outil,
        })
      case 'echec':
        return refus
      case 'proposee':
        return t('maj.disponible', { outil, version: maj.trouvee! })
      case 'faite':
        return t('maj.faite', { outil, version: maj.etat!.faite! })
    }
  })
</script>

{#if bande}
  <div class="bande" data-maj={bande}>
    <span class="texte">
      <span role="status">{phrase}</span>
      {#if bande === 'echec'}
        <button
          type="button"
          class="lien"
          onclick={quiDure(() => app.faire(app.moteur.ouvrirPageMiseAJour()))}
        >
          {t('maj.page')}
        </button>
      {:else if bande !== 'avance'}
        <LienNouveautes />
      {/if}
      <span class="attend doux petit" role="status">
        {bande === 'proposee' && maj.attend ? refus : ''}
      </span>
    </span>
    {#if bande === 'avance'}
      <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
      <div class="avance" tabindex="0"><MarcheMiseAJour /></div>
    {:else if bande === 'faite'}
      <button
        type="button"
        class="icone nue"
        aria-label={t('commun.fermer')}
        onclick={() => maj.plusTard()}
      >
        <Icone nom="croix" />
      </button>
    {:else}
      <Bouton nouveau onclick={() => maj.plusTard()}>{t('maj.plus_tard')}</Bouton>
      {#if bande === 'proposee'}
        <Bouton
          nouveau
          occupe={maj.etat?.phase === 'recherche'}
          bulle={t('maj.fermeture', { outil: app.nom })}
          onclick={() => maj.installer()}
        >
          {t('maj.installer')}
        </Bouton>
      {:else if maj.erreur?.action === 'reessayer'}
        <Bouton nouveau occupe={maj.etat?.phase === 'recherche'} onclick={() => maj.installer()}>
          {t('agir.reessayer')}
        </Bouton>
      {/if}
    {/if}
  </div>
{/if}

<style>
  .attend {
    display: block;
  }
  .avance {
    flex: 0 0 clamp(300px, 42%, 440px);
    border-radius: 9px;
  }
  .avance :global(.marche) {
    background: var(--fort);
  }
</style>
