<script lang="ts">
  import Bouton from '../composants/Bouton.svelte'
  import { app } from '../lib/application.svelte'
  import { t } from '../lib/textes'
  import Boite from './Boite.svelte'

  $effect(() => {
    if (!app.taches.envois.length) app.boite = null
  })
  function fermer() {
    app.boite = null
    app.faire(app.moteur.quitter(true))
  }
</script>

<Boite titre={t('quitter.titre', { n: Math.max(1, app.taches.envois.length) })}>
  <p>{t('quitter.texte')}</p>
  {#snippet bas()}
    <Bouton onclick={() => (app.boite = null)}>{t('quitter.rester')}</Bouton>
    <Bouton plein onclick={fermer}>{t('quitter.fermer')}</Bouton>
  {/snippet}
</Boite>
