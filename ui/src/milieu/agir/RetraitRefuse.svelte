<script lang="ts">
  import Bouton from '../../composants/Bouton.svelte'
  import PhraseErreur from '../../composants/PhraseErreur.svelte'
  import { app } from '../../lib/application.svelte'
  import { estActive } from '../../lib/taches'
  import { t } from '../../lib/textes'
  import type { Erreur, Id } from '../../lib/types'
  import Remettre from './Remettre.svelte'

  let { id, erreur }: { id: Id; erreur: Erreur } = $props()

  const { connecte } = $derived(app.steam)
  const cherche = $derived.by(() => {
    const recherche = app.taches.rechercheDe(id)
    return recherche !== undefined && estActive(recherche)
  })
</script>

<PhraseErreur {erreur} />
<Bouton large ecrit desactive={!connecte} onclick={() => app.envois.publierQuandMeme(id)}>
  {t('agir.publier_quand_meme')}
</Bouton>
{#if erreur.code === 'retrait_inconnu'}
  <Remettre {id} />
  <Bouton
    plein
    large
    principal
    desactive={!connecte || cherche}
    onclick={() => app.doublons.chercher(id, true)}
  >
    {cherche ? t('avancement.doublons') : t('doublons.chercher')}
  </Bouton>
{:else}
  <Remettre {id} plein />
{/if}
