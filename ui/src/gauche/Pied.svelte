<script lang="ts">
  import Bouton from '../composants/Bouton.svelte'
  import Icone from '../composants/Icone.svelte'
  import Marche from '../composants/Marche.svelte'
  import { app } from '../lib/application.svelte'
  import { t, toutFaire } from '../lib/textes'

  const melange = $derived(
    (['publier', 'telecharger'] as const).every((x) =>
      app.contents.lancables.some((l) => l.action === x),
    ),
  )

  const PATIENCE = 800
  let dure = $state(false)
  const lente = $derived(app.verification.fond?.lente === true)
  $effect(() => {
    if (!lente) return
    const attente = setTimeout(() => (dure = true), PATIENCE)
    return () => {
      clearTimeout(attente)
      dure = false
    }
  })
  const fond = $derived(
    app.contents.lignes.length && (dure || !lente) ? app.verification.fond : null,
  )
</script>

<div class="pied">
  {#if fond}
    <Marche
      petite
      texte={t(fond.texte, { n: fond.rang, total: fond.total })}
      part={fond.part}
      onarreter={fond.arreter}
    />
  {/if}
  {#if app.contents.lancables.length > 1}
    <Bouton
      tout
      bulle={melange ? t('gauche.tout_aide') : null}
      onclick={() => (app.boite = { nom: 'tout' })}
    >
      {toutFaire(app.contents.lancables)}
    </Bouton>
  {/if}
  <button type="button" class="reglages" onclick={() => (app.boite = { nom: 'reglages' })}>
    <Icone nom="reglages" />{t('gauche.reglages')}
  </button>
</div>

<style>
  .pied {
    display: grid;
    flex: none;
    gap: 8px;
    padding: 10px;
    box-shadow: 0 -14px 18px var(--fond);
  }
  .reglages {
    display: flex;
    gap: 10px;
    align-items: center;
    height: 38px;
    padding-inline: 10px;
    border-radius: 8px;
    color: var(--clair);
  }
  .reglages:hover {
    background: var(--survol);
    color: var(--texte);
  }
</style>
