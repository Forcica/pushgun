<script lang="ts">
  import Bouton from '../../composants/Bouton.svelte'
  import PhraseErreur from '../../composants/PhraseErreur.svelte'
  import { app } from '../../lib/application.svelte'
  import type { Ligne } from '../../lib/lignes'
  import type { Probleme } from '../../lib/probleme.svelte'
  import { t } from '../../lib/textes'

  let { c, probleme }: { c: Ligne; probleme: Probleme } = $props()

  const { erreur, autreBouton, autreBoutonDAbord } = $derived(probleme)
  const tache = $derived(app.taches.de(c.id))

  function reessayer(): unknown {
    app.taches.refus.delete(c.id)
    if (tache) void app.envois.recommencer(tache)
    else return app.faire(app.moteur.verifier([c.id]))
  }
</script>

{#if erreur}<PhraseErreur {erreur} />{/if}
{#if autreBouton}
  <Bouton
    plein={autreBoutonDAbord}
    principal={autreBoutonDAbord}
    large
    onclick={() => app.agir(erreur!, c.id)}
  >
    {autreBouton}
  </Bouton>
{/if}
{#if !autreBoutonDAbord}
  <Bouton
    plein
    large
    principal
    ecrit={tache !== undefined && tache.sens !== 'comparer'}
    desactive={!app.steam.connecte}
    onclick={reessayer}
  >
    {t('agir.reessayer')}
  </Bouton>
{/if}
