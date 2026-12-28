<script lang="ts">
  import Bouton from '../../composants/Bouton.svelte'
  import { app } from '../../lib/application.svelte'
  import { t } from '../../lib/textes'
  import type { Id } from '../../lib/types'

  let { id, plein = false }: { id: Id; plein?: boolean } = $props()
</script>

<Bouton
  {plein}
  principal={plein}
  large
  ecrit
  desactive={app.doublons.de(id).occupe !== null}
  onclick={() => app.doublons.remettre(id)}
>
  {t('agir.remettre')}
</Bouton>
