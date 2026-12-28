<script lang="ts">
  import { untrack } from 'svelte'
  import Bouton from '../composants/Bouton.svelte'
  import ImageDuContent from '../composants/ImageDuContent.svelte'
  import LectureDossiers from '../composants/LectureDossiers.svelte'
  import PhraseErreur from '../composants/PhraseErreur.svelte'
  import { app } from '../lib/application.svelte'
  import { estDans, nomDuDossier, titrePermis } from '../lib/chemins'
  import { Essai } from '../lib/essai.svelte'
  import { ImageDessinee } from '../lib/image-dessinee.svelte'
  import { cheminLisible, lisible } from '../lib/lisible'
  import { liste, t, taille } from '../lib/textes'
  import type { Creation, LienPropose } from '../lib/types'
  import Boite from './Boite.svelte'

  let { dossier: depart }: { dossier: string | null } = $props()

  let dossier = $state(untrack(() => depart ?? ''))
  let lignes = $state.raw<LienPropose[]>([])
  let lu = $state('')
  let titre = $state('')
  let visibilite = $state<Creation['visibilite']>('non_liste')
  let image = $state.raw<{ chemin: string; url: string | null } | null>(null)
  let occupe = $state<'lecture' | 'creation' | null>(null)
  const essai = new Essai()

  const seul = $derived(lignes.length === 1 && !lignes[0]!.id ? lignes[0]! : null)
  const neufs = $derived.by(() => {
    if (seul) return []
    const connus = new Set(app.contents.lignes.map((c) => c.dossier))
    return lignes.filter((l) => !connus.has(l.dossier))
  })
  const dessinee = new ImageDessinee(() => (seul ? titre : null))
  const enLigne = $derived(neufs.filter((l) => l.id).length)
  const fichiers = $derived(seul?.fichiers ?? 0)
  const contenu = $derived.by(() => {
    if (!seul?.types.length) return null
    return t('ajouter.contenu', {
      taille: taille(seul.taille ?? 0),
      detail: liste(seul.types.map((x) => t(`types.nombre.${x.type}`, { n: x.nombre }))),
    })
  })

  async function lire() {
    const voulu = dossier.trim()
    if (!voulu || voulu === lu) return
    lu = voulu
    lignes = []
    occupe = 'lecture'
    await essai.faire(async () => {
      const trouvees = await app.dossiers.proposer([voulu]).catch((cause) => {
        if (lu === voulu) throw cause
        return []
      })
      if (lu !== voulu) return
      lignes = trouvees.filter((l) => l.dossier && estDans(voulu, l.dossier))
      if (seul) titre = titrePermis(lisible(seul.nom || nomDuDossier(voulu)))
    })
    if (lu === voulu) occupe = null
  }
  untrack(() => void lire())

  async function parcourir() {
    const choisi = await app.fenetre.choisirDossier(
      t('ajouter.boite_dossier'),
      dossier || app.dossiers.deDepart(),
    )
    if (!choisi) return
    dossier = choisi
    await lire()
  }
  const choisirImage = () =>
    essai.faire(async () => {
      image = (await app.choisirImage()) ?? image
    })

  async function creerPuisFermer(creer: () => Promise<unknown>) {
    occupe = 'creation'
    if (await essai.faire(creer)) app.boite = null
    else occupe = null
  }
  async function publier() {
    const dossier = seul?.dossier
    if (!dossier) return
    await creerPuisFermer(async () => {
      const imageDessinee = image ? null : await dessinee.choisie()
      await app.envois.creer(
        {
          dossier,
          titre: titre.trim(),
          visibilite,
          image: image?.chemin ?? null,
          imageDessinee,
          note: t('ajouter.premiere_note'),
        },
        fichiers,
      )
    })
  }
  const suivre = () =>
    creerPuisFermer(async () => {
      const suivis = neufs.map((l) => ({ ...l, ignore: false }))
      await app.dossiers.remettre(neufs.filter((l) => l.ignore))
      await app.dossiers.suivre([lu], suivis)
    })
</script>

<Boite titre={t('ajouter.titre')}>
  <div class="etiquette">
    <label for="dossier">{t('ajouter.dossier')}</label>
    <div class="rang">
      <input
        id="dossier"
        class="champ"
        spellcheck="false"
        placeholder={t('ajouter.dossier_vide')}
        disabled={occupe === 'creation'}
        bind:value={dossier}
        onchange={lire}
      />
      <Bouton desactive={occupe !== null} onclick={parcourir}>{t('commun.parcourir')}</Bouton>
    </div>
  </div>

  {#if occupe === 'lecture' || (occupe === 'creation' && !seul)}
    <LectureDossiers />
  {:else if neufs.length}
    <p>
      {enLigne
        ? t('ajouter.trouves_en_ligne', { n: neufs.length, enLigne })
        : t('ajouter.trouves', { n: neufs.length })}
    </p>
  {:else if lignes.length && !seul}
    <p>{t('ajouter.deja_la')}</p>
  {/if}

  {#if seul}
    {#if contenu}<p class="doux">{contenu}</p>{/if}
    <label class="etiquette">
      {t('ajouter.titre_du_content')}
      <input
        class="champ"
        spellcheck="false"
        disabled={occupe !== null}
        bind:value={() => titre, (texte) => (titre = titrePermis(texte))}
      />
    </label>
    <div class="etiquette">
      <span>{t('ajouter.image')}</span>
      <ImageDuContent
        {dessinee}
        choisie={image && {
          nom: cheminLisible(nomDuDossier(image.chemin)),
          url: image.url,
          retirer: () => (image = null),
        }}
        desactive={occupe !== null}
      >
        <div class="rang">
          <Bouton desactive={occupe !== null} onclick={choisirImage}>
            {t('ajouter.choisir_image')}
          </Bouton>
          <span class="doux petit">{t('ajouter.aide_image')}</span>
        </div>
      </ImageDuContent>
    </div>
    <label class="etiquette">
      {t('ajouter.qui_voit')}
      <select class="champ" disabled={occupe !== null} bind:value={visibilite}>
        {#each ['non_liste', 'moi', 'public'] as const as v (v)}
          <option value={v}>{t(`visibilite.${v}`)}</option>
        {/each}
      </select>
    </label>
    <p class="doux">
      {t('ajouter.deja_en_ligne')}
      <button
        type="button"
        class="lien"
        onclick={() => (app.boite = { nom: 'quel', dossier: seul.dossier!, ancien: null })}
      >
        {t('ajouter.dans_ma_liste')}
      </button>
    </p>
  {/if}
  {#if essai.erreur}<PhraseErreur erreur={essai.erreur} />{/if}

  {#snippet bas()}
    {#if occupe === 'creation' && seul}
      <span class="doux" role="status">{t('ajouter.creation')}</span>
    {/if}
    <Bouton onclick={() => (app.boite = null)}>{t('commun.annuler')}</Bouton>
    {#if neufs.length}
      <Bouton plein nouveau onclick={suivre}>
        {t('ajouter.ajouter', { n: neufs.length })}
      </Bouton>
    {:else}
      <Bouton
        plein
        ecrit
        desactive={!seul || !titre.trim() || !app.steam.connecte}
        onclick={publier}
      >
        {t('ajouter.publier')}
      </Bouton>
    {/if}
  {/snippet}
</Boite>

<style>
  .rang {
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .rang > :global(.bouton) {
    flex: none;
  }
  span[role] {
    margin-inline-end: auto;
  }
</style>
