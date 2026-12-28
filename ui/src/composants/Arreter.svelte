<script lang="ts">
  import { quiDure } from '../lib/attente'
  import { infobulle } from '../lib/infobulle'
  import { retenir } from '../lib/retenue.svelte'
  import { t } from '../lib/textes'
  import Icone from './Icone.svelte'

  let { onclick }: { onclick: () => unknown } = $props()

  const retenue = retenir(true)

  const DELAI = 2000
  const arreter = quiDure(async () => {
    await onclick()
    await new Promise((suite) => setTimeout(suite, DELAI))
  })
</script>

<button
  type="button"
  class="icone"
  aria-label={t('agir.annuler')}
  disabled={retenue.eteint}
  onclick={arreter}
  {@attach infobulle(t('agir.annuler'))}
>
  <Icone nom="croix" />
</button>
