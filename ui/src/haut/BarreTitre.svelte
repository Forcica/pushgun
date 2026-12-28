<script lang="ts">
  import { onMount } from 'svelte'
  import Icone from '../composants/Icone.svelte'
  import { app } from '../lib/application.svelte'
  import { t } from '../lib/textes'
  import logo from '../marque/logo.svg'

  let agrandie = $state(false)

  onMount(() => {
    const lire = async () => (agrandie = await app.fenetre.estAgrandie())
    void lire()
    const arret = app.fenetre.surTaille(() => void lire())
    return () => void arret.then((arreter) => arreter())
  })

  function saisir(evenement: MouseEvent) {
    if (evenement.button !== 0 || (evenement.target as Element).closest('button')) return
    evenement.preventDefault()
    if (evenement.detail === 2) void app.fenetre.basculerTaille()
    else if (evenement.detail === 1) void app.fenetre.deplacer()
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<header onmousedown={saisir}>
  <img src={logo} alt={app.nom} height="13" draggable="false" data-nom />
  <button
    type="button"
    tabindex="-1"
    aria-label={t('commun.reduire')}
    onclick={() => app.fenetre.reduire()}
  >
    <Icone nom="fenetreReduire" />
  </button>
  <button
    type="button"
    tabindex="-1"
    aria-label={agrandie ? t('commun.restaurer') : t('commun.agrandir')}
    onclick={() => app.fenetre.basculerTaille()}
  >
    <Icone nom={agrandie ? 'fenetreRestaurer' : 'fenetreAgrandir'} />
  </button>
  <button
    type="button"
    tabindex="-1"
    class="fermer"
    aria-label={t('commun.fermer')}
    onclick={() => app.demanderFermeture()}
  >
    <Icone nom="croix" />
  </button>
</header>

<style>
  header {
    display: flex;
    flex: none;
    align-items: stretch;
    height: 44px;
    color: var(--doux);
  }
  img {
    align-self: center;
    margin-inline: 18px auto;
  }
  button {
    display: grid;
    place-items: center;
    width: 42px;
  }
  button:hover {
    background: var(--survol);
    color: var(--texte);
  }
  .fermer {
    width: 52px;
  }
  .fermer:hover {
    background: #c42b1c;
    color: #fff;
  }
</style>
