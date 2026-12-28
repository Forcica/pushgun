<script lang="ts">
  import Attente from '../composants/Attente.svelte'
  import { t } from '../lib/textes'
</script>

<div><Attente texte={t('apercu.lecture')} /></div>

<style>
  div {
    display: grid;
    flex: 1;
    place-items: center;
    min-height: 0;
    padding: 20px;
  }
</style>
