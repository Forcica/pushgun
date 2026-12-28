<script lang="ts">
  let { texte }: { texte: string } = $props()
</script>

<p class="doux" role="status"><i class="fleche-qui-passe"></i>{texte}</p>

<style>
  p {
    display: flex;
    gap: 10px;
    align-items: center;
    animation: paraitre 1ms 0.15s backwards;
  }
  i {
    flex: none;
  }
</style>
