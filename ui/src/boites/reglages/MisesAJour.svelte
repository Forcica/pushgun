<script lang="ts">
  import Bouton from '../../composants/Bouton.svelte'
  import LienNouveautes from '../../composants/LienNouveautes.svelte'
  import MarcheMiseAJour from '../../composants/MarcheMiseAJour.svelte'
  import PhraseErreur from '../../composants/PhraseErreur.svelte'
  import { app } from '../../lib/application.svelte'
  import { Essai } from '../../lib/essai.svelte'
  import { dateRelative, t } from '../../lib/textes'
  import CaseDeReglage from './CaseDeReglage.svelte'

  const maj = $derived(app.miseAJour)
  const essai = new Essai()
  const erreur = $derived(maj.avance ? null : (essai.erreur ?? maj.erreur))
  const chercher = () => essai.faire(() => maj.chercher())
  function installer() {
    essai.erreur = null
    return maj.installer()
  }
</script>

{#if maj.etat}
  {const { phase, verifieLe } = $derived(maj.etat)}
  <div class="etiquette">
    <span>{t('maj.titre', { outil: app.nom })}</span>
    <div class="rang">
      <div class="texte" role="status">
        <p>
          {t(phase === 'a_jour' ? 'maj.derniere' : 'reglages.version', { version: app.version })}
        </p>
        <p class="doux petit">
          {verifieLe === null
            ? t('maj.jamais')
            : t('maj.verifie', { date: dateRelative(verifieLe, app.maintenant) })}
        </p>
      </div>
      <Bouton desactive={maj.avance} occupe={phase === 'recherche'} onclick={chercher}>
        {t('maj.chercher')}
      </Bouton>
    </div>
    {#if maj.avance}
      <MarcheMiseAJour />
    {:else if maj.trouvee}
      <div class="rang trouvee">
        <p class="texte" role="status">
          {t('maj.disponible', { outil: app.nom, version: maj.trouvee })}
          <LienNouveautes />
        </p>
        <Bouton
          nouveau
          bulle={t('maj.fermeture', { outil: app.nom })}
          occupe={phase === 'recherche'}
          onclick={installer}
        >
          {t('maj.installer')}
        </Bouton>
      </div>
    {/if}
    {#if erreur}<PhraseErreur {erreur} />{/if}
    <CaseDeReglage cle="chercheMaj">{t('maj.a_l_ouverture')}</CaseDeReglage>
  </div>
{/if}

<style>
  .rang {
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .rang > .texte {
    flex: 1;
  }
  .trouvee {
    margin-block-start: 4px;
    padding: 6px 6px 6px 12px;
    border-radius: 9px;
    background: var(--haut);
  }
  .trouvee > :global(.bouton) {
    background: var(--fort);
  }
</style>
