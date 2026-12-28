<script lang="ts">
  import { bulleSiCoupe } from '../lib/infobulle'
  import { cheminLisible } from '../lib/lisible'

  let props: { chemin: string } = $props()
  const chemin = $derived(cheminLisible(props.chemin))
  const barre = $derived(Math.max(chemin.lastIndexOf('/'), chemin.lastIndexOf('\\')) + 1)
</script>

<span class="chemin copiable" dir="ltr" data-nom {@attach bulleSiCoupe(chemin, '.dossiers')}>
  <span class="dossiers coupe">{chemin.slice(0, barre)}</span><span class="nom coupe">
    {chemin.slice(barre)}
  </span>
</span>

<style>
  .chemin {
    display: flex;
    flex: 1;
  }
  .dossiers {
    flex: 0 1 auto;
  }
  .nom {
    flex: 0 0 auto;
    max-width: 100%;
  }
</style>
