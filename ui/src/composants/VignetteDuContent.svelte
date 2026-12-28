<script lang="ts">
  import type { Ligne } from '../lib/lignes'
  import { Miniatures } from '../lib/vignettes.svelte'
  import Vignette from './Vignette.svelte'

  let { c, cote = 40 }: { c: Ligne; cote?: number } = $props()

  const miniatures = new Miniatures(() =>
    c.vignettes
      .slice(0, cote < 30 ? 1 : 4)
      .map((chemin) => ({ id: c.id, cote: 'dossier', chemin, empreinte: String(c.modifieIci) })),
  )
  const textures = $derived(miniatures.urls.filter((url) => url !== null))
</script>

<Vignette nom={c.nom} image={c.image} {textures} {cote} />
