@echo off
chcp 65001 >nul
set "MOI=%~f0"
powershell -NoProfile -ExecutionPolicy Bypass -Command "$t=[IO.File]::ReadAllText($env:MOI,[Text.Encoding]::UTF8); Invoke-Expression ($t.Substring($t.LastIndexOf('<DEBUT>')+7))"
set "CODE=%ERRORLEVEL%"
if not defined ESSAI_DE_LA_CLE pause
exit /b %CODE%
<DEBUT>
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
try { [Console]::OutputEncoding = [Text.Encoding]::UTF8 } catch {}
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

$depot = 'Forcica/pushgun'
$essai = [bool]$env:ESSAI_DE_LA_CLE
$atelier = Join-Path $env:TEMP ([Guid]::NewGuid().ToString())

function Choisir-Le-Dossier {
  if ($essai) { return $env:ESSAI_DE_LA_CLE }
  $propose = Join-Path $env:USERPROFILE 'signature'
  Write-Host "Où ranger la clé ? Ce dossier contiendra des secrets."
  Write-Host "Tape le chemin d'un dossier, ou glisse-le dans cette fenêtre, puis Entrée."
  $choisi = (Read-Host "Entrée seule : $propose").Trim().Trim('"').Trim()
  if (-not $choisi) { return $propose }
  if ($choisi -notmatch '^([A-Za-z]:\\|\\\\)') { throw "Il faut un chemin entier, par exemple $propose. Rien n'a été créé." }
  return $choisi
}

function Verifier-La-Premiere {
  $reglages = Join-Path (Split-Path -Parent $env:MOI) '..\tauri.conf.json'
  if (-not (Test-Path -LiteralPath $reglages)) { return }
  $connue = ([IO.File]::ReadAllText($reglages) | ConvertFrom-Json).plugins.updater.pubkey
  if (-not $connue) { return }
  Write-Host "Cet outil a déjà une clé, et elle n'est pas dans ce dossier."
  Write-Host "Avec une autre, chacun devra télécharger la version suivante à la main."
  if ((Read-Host "En fabriquer une autre quand même ? Tape O puis Entrée") -notmatch '^[oOyY]') { throw "Rien n'a été créé." }
}

function Trouver-Node {
  $connu = Get-Command node -ErrorAction SilentlyContinue
  if ($connu) { return $connu.Source }
  $pose = Join-Path $env:ProgramFiles 'nodejs\node.exe'
  if (Test-Path -LiteralPath $pose) { return $pose }
  return $null
}

function Prendre([string]$Nom, [string]$Fichier, [string]$Empreinte) {
  $cible = Join-Path $atelier $Fichier
  Invoke-WebRequest -Uri "https://registry.npmjs.org/$Nom/-/$Fichier" -OutFile $cible -UseBasicParsing
  $somme = [Security.Cryptography.SHA512]::Create().ComputeHash([IO.File]::ReadAllBytes($cible))
  if ([Convert]::ToBase64String($somme) -ne $Empreinte) { throw "$Fichier n'est pas le fichier attendu. Rien n'a été créé." }
  $ou = Join-Path $atelier ('node_modules\' + $Nom.Replace('/', '\'))
  New-Item -ItemType Directory -Force -Path $ou | Out-Null
  & "$env:SystemRoot\System32\tar.exe" -xzf $cible -C $ou --strip-components=1
  if ($LASTEXITCODE -ne 0) { throw "$Fichier n'a pas pu être ouvert." }
}

function Creer-La-Cle {
  $node = Trouver-Node
  if (-not $node) {
    Write-Host "Il manque Node.js, un programme gratuit qui sert à fabriquer la clé."
    if ((Read-Host "L'installer maintenant avec Windows ? Tape O puis Entrée") -notmatch '^[oOyY]') { throw "Rien n'a été créé." }
    winget install --id OpenJS.NodeJS.LTS --exact
    $node = Trouver-Node
    if (-not $node) { throw "Node.js n'est pas installé. Installe-le depuis nodejs.org, puis relance ce fichier." }
  }
  New-Item -ItemType Directory -Force -Path $atelier, $dossier | Out-Null
  Write-Host "Préparation..."
  Prendre '@tauri-apps/cli' 'cli-2.13.1.tgz' 'vWZwWKQonYVj82KWxLXXfY4v6wao53t+yFaDvwe+widsox7UJ2yJlzM/RKPFRyjNABkg9RTG6m7QprmZuyHk7g=='
  Prendre '@tauri-apps/cli-win32-x64-msvc' 'cli-win32-x64-msvc-2.13.1.tgz' 'FR5e6ti5NKQxoq8fZ3CIYHg+vXIToeLqoZrWmxFvL4RexfKSzdXvm/1ZBtjSYL6EEZoXqYGn/iLzxUT6CrHJFQ=='
  $outil = Join-Path $atelier 'node_modules\@tauri-apps\cli\tauri.js'

  $octets = New-Object byte[] 24
  [Security.Cryptography.RandomNumberGenerator]::Create().GetBytes($octets)
  $mot = [BitConverter]::ToString($octets).Replace('-', '')
  $neuve = Join-Path $atelier 'cle'
  & $node $outil signer generate --ci -p $mot -w $neuve | Out-Null
  if ($LASTEXITCODE -ne 0) { throw "La clé n'a pas pu être créée." }

  $temoin = Join-Path $atelier 'temoin.txt'
  [IO.File]::WriteAllText($temoin, 'temoin')
  & $node $outil signer sign -f $neuve -p $mot --app-version 0.0.0 $temoin | Out-Null
  if ($LASTEXITCODE -ne 0 -or -not (Test-Path -LiteralPath "$temoin.sig")) { throw "La clé ne sait pas signer. Rien n'a été gardé." }

  [IO.File]::WriteAllText($secret, $mot)
  Copy-Item -LiteralPath "$neuve.pub" -Destination $publique
  Copy-Item -LiteralPath $neuve -Destination $privee
}

function Copier([string]$Texte) {
  Add-Type -AssemblyName System.Windows.Forms
  $objet = New-Object Windows.Forms.DataObject
  $objet.SetText($Texte)
  foreach ($nom in 'ExcludeClipboardContentFromMonitorProcessing', 'CanIncludeInClipboardHistory', 'CanUploadToCloudClipboard') {
    $objet.SetData($nom, $false, (New-Object IO.MemoryStream(, [byte[]](0, 0, 0, 0))))
  }
  [Windows.Forms.Clipboard]::SetDataObject($objet, $true)
}

function Donner-A-GitHub([string]$Nom, [string]$Fichier) {
  $page = "https://github.com/$depot/settings/secrets/actions/new"
  Start-Process $page
  Copier $Nom
  Write-Host ""
  Write-Host "GitHub s'ouvre dans ton navigateur. Clique dans la case « Name », puis Ctrl+V."
  Read-Host "Reviens ici et appuie sur Entrée" | Out-Null
  Copier ([IO.File]::ReadAllText($Fichier).Trim())
  Write-Host "Clique dans la case « Secret », Ctrl+V, puis sur « Add secret »."
  Read-Host "Reviens ici et appuie sur Entrée" | Out-Null
}

$code = 0
try {
  $dossier = Choisir-Le-Dossier
  $privee = Join-Path $dossier 'cle-privee.txt'
  $secret = Join-Path $dossier 'mot-de-passe.txt'
  $publique = Join-Path $dossier 'cle-publique.txt'
  if (Test-Path -LiteralPath $privee) {
    Write-Host "Ta clé existe déjà dans $dossier. Elle ne change pas."
  } else {
    if (-not $essai) { Verifier-La-Premiere }
    Creer-La-Cle
    Write-Host "Ta clé est créée dans $dossier."
  }
  if (-not $essai) {
    Donner-A-GitHub 'TAURI_SIGNING_PRIVATE_KEY' $privee
    Donner-A-GitHub 'TAURI_SIGNING_PRIVATE_KEY_PASSWORD' $secret
    [Windows.Forms.Clipboard]::Clear()
    Write-Host ""
    Write-Host "C'est fini. Il reste deux choses :"
    Write-Host "  1. Mets une copie de « $dossier » en lieu sûr, hors de ce PC, puis efface-le d'ici."
    Write-Host "     Qui a ce dossier peut signer à ta place. Ne l'envoie à personne."
    Write-Host "  2. Donne seulement le fichier cle-publique.txt pour terminer le réglage."
    Invoke-Item -LiteralPath $dossier
  }
} catch {
  Write-Host ""
  Write-Host $_.Exception.Message
  $code = 1
} finally {
  if (Test-Path -LiteralPath $atelier) { Remove-Item -LiteralPath $atelier -Recurse -Force }
}
exit $code
