<script lang="ts">
  import { app } from '../lib/application.svelte'
  import { t, taille } from '../lib/textes'
  import Marche from './Marche.svelte'

  const { phase, fait, total } = $derived(app.miseAJour.etat!)
  const recoit = $derived(phase === 'telechargement' && fait > 0)
</script>

<Marche
  petite
  texte={t(phase === 'installation' ? 'maj.installe' : 'maj.telechargement')}
  part={recoit && total ? fait / total : null}
  poids={!recoit
    ? null
    : total
      ? t('maj.poids', { fait: taille(fait), total: taille(total) })
      : taille(fait)}
/>
