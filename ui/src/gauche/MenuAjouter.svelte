<script lang="ts">
  import Icone from '../composants/Icone.svelte'
  import Menu from '../composants/Menu.svelte'
  import { app } from '../lib/application.svelte'
  import { t } from '../lib/textes'

  const entrees = $derived([
    {
      cle: 'nouveau',
      texte: t('gauche.nouveau'),
      faire: () => (app.boite = { nom: 'ajouter', dossier: null }),
    },
    { cle: 'prendre', texte: t('gauche.prendre'), faire: () => (app.boite = { nom: 'prendre' }) },
  ])
</script>

<Menu nom={t('gauche.ajouter')} {entrees} classe="icone" bulle><Icone nom="plus" /></Menu>
