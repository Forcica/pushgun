<script lang="ts" generics="T extends Tri | TriDeFichiers">
  import { t } from '../lib/textes'
  import type { Tri, TriDeFichiers } from '../lib/tri'
  import Icone from './Icone.svelte'
  import Menu from './Menu.svelte'

  interface Props {
    tris: readonly T[]
    tri: T
    onchoisir: (tri: T) => void
  }
  let { tris, tri, onchoisir }: Props = $props()
</script>

<Menu
  nom={t('tri.trier', { tri: t(`tri.${tri}`) })}
  entrees={tris.map((cle) => ({ cle, texte: t(`tri.${cle}`), faire: () => onchoisir(cle) }))}
  choisie={tri}
  classe="tri"
>
  <span>{t(`tri.court.${tri}`)}</span>
  <Icone nom="chevron" taille={14} />
</Menu>

<style>
  :global(.tri) {
    display: flex;
    flex: none;
    gap: 5px;
    align-items: center;
    padding: 3px 6px 3px 8px;
    border-radius: 6px;
    color: #d5d6da;
    font-size: 12.5px;
    font-weight: 600;
  }
  :global(.tri:hover, .tri[aria-expanded='true']) {
    background: var(--survol);
  }
</style>
