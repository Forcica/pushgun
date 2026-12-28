<script lang="ts">
  import { app } from '../../lib/application.svelte'
  import { quiDure } from '../../lib/attente'
  import { t } from '../../lib/textes'
</script>

<p>
  {t('agir.anciens_gardes', { jours: app.reglages.joursSauvegarde })}
  <button
    type="button"
    class="lien"
    onclick={quiDure(() => app.faire(app.moteur.ouvrirSauvegardes()))}
  >
    {t('agir.voir_anciens')}
  </button>
</p>
