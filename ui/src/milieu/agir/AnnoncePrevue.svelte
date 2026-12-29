<script lang="ts">
  import { app } from '../../lib/application.svelte'
  import type { Ligne } from '../../lib/lignes'
  import { t } from '../../lib/textes'
  import type { Destination } from '../../lib/types'

  let { c }: { c: Ligne } = $props()

  const demande = $derived({
    id: c.id,
    version: c.versionEnLigne,
    reglages: app.reglages,
    regle: app.boite === null,
  })
  let prevue = $state.raw<Destination | null>(null)
  $effect(() => {
    let attendue = true
    app.moteur.annoncePrevue(demande.id).then(
      (lue) => {
        if (attendue) prevue = lue
      },
      () => {},
    )
    return () => {
      attendue = false
    }
  })
</script>

{#if prevue?.de}
  <p class="doux petit">{t('agir.annonce_de', { nom: prevue.de })}</p>
{:else if prevue?.nom}
  <p class="doux petit">{t('agir.annonce_salon', { nom: prevue.nom })}</p>
{:else if prevue}
  <p class="doux petit">{t('agir.annonce')}</p>
{/if}
