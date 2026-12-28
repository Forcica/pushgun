<script lang="ts">
  import Bouton from '../../composants/Bouton.svelte'
  import { app } from '../../lib/application.svelte'
  import { LANGUES, nomDeLangue } from '../../lib/langue.svelte'
  import { t } from '../../lib/textes'
  import Boite from '../Boite.svelte'
  import CaseDeReglage from './CaseDeReglage.svelte'
  import Discord from './Discord.svelte'
  import Dossiers from './Dossiers.svelte'
  import MisesAJour from './MisesAJour.svelte'

  const JOURS = [7, 30, 90, 365]
  const { reglages } = $derived(app)
  const jours = $derived([...new Set([...JOURS, reglages.joursSauvegarde])].sort((a, b) => a - b))
</script>

<Boite titre={t('reglages.titre')}>
  <Dossiers />

  <div class="etiquette">
    <span>{t('reglages.ignorer')}</span>
    <CaseDeReglage cle="exclureInutiles">{t('reglages.dx80')}</CaseDeReglage>
    <p class="doux petit">{t('reglages.aide_ignorer')}</p>
  </div>

  <div class="etiquette">
    <label for="jours">{t('reglages.garder')}</label>
    <div class="rang">
      <select
        id="jours"
        class="champ"
        value={reglages.joursSauvegarde}
        onchange={(e) =>
          app.faire(app.ecrireReglages({ joursSauvegarde: Number(e.currentTarget.value) }))}
      >
        {#each jours as n (n)}<option value={n}>{t('reglages.jours', { n })}</option>{/each}
      </select>
      <Bouton onclick={() => app.faire(app.moteur.ouvrirSauvegardes())}>
        {t('reglages.voir_sauvegardes')}
      </Bouton>
    </div>
  </div>

  <label class="etiquette">
    {t('reglages.langue')}
    <select
      class="champ"
      value={reglages.langue ?? ''}
      onchange={(e) => app.faire(app.choisirLangue(e.currentTarget.value || null))}
    >
      <option value="">
        {t('reglages.langue_windows', { langue: nomDeLangue(app.langueSysteme) })}
      </option>
      {#each LANGUES as code (code)}
        <option value={code} lang={code} data-nom>{nomDeLangue(code)}</option>
      {/each}
    </select>
  </label>

  <Discord />

  <div class="etiquette">
    <span>{t('assistant.titre')}</span>
    <div class="rang">
      <span class="doux">{t(`assistant.niveau.${app.assistant.niveau}.nom`)}</span>
      <Bouton onclick={() => (app.boite = { nom: 'assistant' })}>{t('assistant.regler')}</Bouton>
    </div>
  </div>

  <MisesAJour />

  <p class="doux petit mentions">{t('reglages.mentions', { outil: app.nom })}</p>

  {#snippet bas()}
    <span class="doux petit version">
      {#if !app.miseAJour.etat}{t('reglages.version', { version: app.version })}{/if}
    </span>
    <Bouton onclick={() => app.faire(app.moteur.ouvrirJournal())}>{t('reglages.journal')}</Bouton>
    <Bouton plein onclick={() => (app.boite = null)}>{t('commun.fermer')}</Bouton>
  {/snippet}
</Boite>

<style>
  .rang {
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .rang > .champ {
    flex: 1;
  }
  .rang > .doux {
    margin-inline-end: 6px;
  }
  .mentions {
    user-select: text;
  }
  .version {
    margin-inline-end: auto;
  }
</style>
