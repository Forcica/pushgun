<script lang="ts">
  import Attente from '../composants/Attente.svelte'
  import Bouton from '../composants/Bouton.svelte'
  import Icone from '../composants/Icone.svelte'
  import PhraseErreur from '../composants/PhraseErreur.svelte'
  import Vignette from '../composants/Vignette.svelte'
  import { app } from '../lib/application.svelte'
  import { GENRES, genreDe } from '../lib/brouillon.svelte'
  import { nomDuDossier, titrePermis } from '../lib/chemins'
  import { enErreur } from '../lib/erreur'
  import type { Ligne } from '../lib/lignes'
  import { cheminLisible, lisible } from '../lib/lisible'
  import { t } from '../lib/textes'
  import type { Visibilite } from '../lib/types'

  let { c }: { c: Ligne } = $props()

  const VISIBILITES: Visibilite[] = ['non_liste', 'moi', 'amis', 'public']

  const { id } = $derived(c)
  const fiche = $derived(app.lectures.fiches.get(id) ?? null)
  const lecture = $derived(fiche ? undefined : app.lectures.etatsDesFiches.get(id))
  const brouillon = $derived(app.lectures.brouillons.de(id))
  const { saisie, etat, erreur, change } = $derived(brouillon)

  const titre = $derived(saisie.titre ?? (fiche ? lisible(fiche.titre) : lisible(c.titreWorkshop)))
  const genre = $derived(saisie.genre ?? (fiche ? genreDe(fiche.etiquettes) : ''))
  const visibilite = $derived(saisie.visibilite ?? fiche?.visibilite ?? 'non_liste')

  async function choisirImage() {
    const ici = brouillon
    try {
      const image = await app.choisirImage()
      if (image) ici.ecrire({ image })
    } catch (cause) {
      ici.etat = enErreur(cause)
    }
  }
</script>

<div class="fiche">
  <div class="image">
    <Vignette nom={c.nom} image={saisie.image?.url ?? c.image} cote={84} />
    <div>
      <Bouton ecrit desactive={!fiche} onclick={choisirImage}>{t('fiche.changer_image')}</Bouton>
      {#if saisie.image}
        <p class="petit coupe" data-nom>{cheminLisible(nomDuDossier(saisie.image.chemin))}</p>
      {:else}
        <p class="doux petit">{t('fiche.aide_image')}</p>
      {/if}
    </div>
  </div>
  <label class="etiquette">
    {t('fiche.titre')}
    <input
      class="champ"
      spellcheck="false"
      disabled={!fiche}
      bind:value={() => titre, (texte) => brouillon.ecrire({ titre: titrePermis(texte) })}
    />
  </label>
  <label class="etiquette">
    {t('fiche.etiquettes')}
    <select
      class="champ"
      disabled={!fiche}
      bind:value={() => genre, (genre) => brouillon.ecrire({ genre })}
    >
      {#if !fiche || !genreDe(fiche.etiquettes)}
        <option value="">{t('fiche.sans_etiquette')}</option>
      {/if}
      {#each GENRES as g (g)}<option value={g}>{t(`etiquette.${g}`)}</option>{/each}
    </select>
  </label>
  <label class="etiquette">
    {t('fiche.qui_voit')}
    <select
      class="champ"
      disabled={!fiche}
      bind:value={() => visibilite, (visibilite) => brouillon.ecrire({ visibilite })}
    >
      {#each VISIBILITES as v (v)}
        {#if v !== 'amis' || fiche?.visibilite === 'amis'}
          <option value={v}>{t(`visibilite.${v}`)}</option>
        {/if}
      {/each}
    </select>
  </label>
</div>
<div class="agir">
  {#if lecture === 'lecture'}
    <Attente texte={t('fiche.lecture')} />
  {:else if lecture}
    <PhraseErreur erreur={lecture} />
  {:else if erreur}
    <PhraseErreur {erreur} />
  {:else if !titre.trim()}
    <p class="doux">{t('fiche.titre_vide')}</p>
  {:else if change}
    <p>{t('fiche.pas_enregistre')}</p>
  {:else if etat === 'fait'}
    <p class="fait" role="status"><Icone nom="oui" />{t('fiche.enregistree')}</p>
  {/if}
  <Bouton
    plein
    large
    principal
    ecrit
    desactive={!change || !titre.trim() || !app.steam.connecte}
    occupe={etat === 'envoi'}
    onclick={() => app.lectures.enregistrerFiche(id)}
  >
    {t('fiche.enregistrer')}
  </Bouton>
</div>

<style>
  .fiche {
    display: grid;
    flex: 1;
    gap: 18px;
    align-content: start;
    min-height: 0;
    padding: 14px 20px;
    overflow: auto;
  }
  .image {
    display: flex;
    gap: 14px;
    align-items: center;
  }
  .image p {
    margin-block-start: 6px;
  }
  .fait {
    display: flex;
    gap: 8px;
    align-items: center;
  }
</style>
