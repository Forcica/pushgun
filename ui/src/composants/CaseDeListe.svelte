<script lang="ts">
  let { etat, desactive = false }: { etat: boolean | 'mixed'; desactive?: boolean } = $props()
</script>

<span data-coche>
  <input
    type="checkbox"
    tabindex="-1"
    aria-hidden="true"
    disabled={desactive}
    checked={etat === true}
    indeterminate={etat === 'mixed'}
  />
</span>

<style>
  span {
    flex: none;
    margin: -10px;
    padding: 10px;
  }
  span input {
    pointer-events: none;
  }
</style>
