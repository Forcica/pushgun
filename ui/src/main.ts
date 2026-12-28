import { mount } from 'svelte'
import App from './App.svelte'
import { app } from './lib/application.svelte'
import { choisirPlateforme } from './lib/moteur'
import { choixVoulu } from './lib/retenue.svelte'
import './styles/couleurs.css'
import './styles/base.css'
import './styles/controles.css'
import './styles/blocs.css'
import './styles/attente.css'

window.addEventListener('contextmenu', (evenement) => {
  if (!(evenement.target as Element).closest('input, textarea, .copiable'))
    evenement.preventDefault()
})
for (const nom of ['dragover', 'drop'] as const)
  window.addEventListener(nom, (evenement) => evenement.preventDefault())

const cible = document.getElementById('app')!
const depart = app.demarrer(await choisirPlateforme())
await app.affichable
choixVoulu()
cible.replaceChildren()
mount(App, { target: cible })
await depart
