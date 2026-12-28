<script lang="ts">
  import type { EtatDAsset } from '../lib/assets'
  import { t } from '../lib/textes'

  let { etat }: { etat: EtatDAsset } = $props()
</script>

<span class={etat}>{t(`signe.${etat}`)}</span>

<style>
  span {
    flex: none;
    font-size: 12.5px;
    font-weight: 500;
  }
  .ajoute {
    color: var(--vert);
  }
  .modifie,
  .choix {
    color: var(--jaune);
  }
  .supprime {
    color: var(--rouge);
  }
</style>
