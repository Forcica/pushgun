param([Parameter(Mandatory)][string]$Dossier)
$ErrorActionPreference = 'Stop'

$conf = Get-Content (Join-Path $PSScriptRoot '../tauri.conf.json') -Raw | ConvertFrom-Json
$nom = $conf.productName
$setup = (Resolve-Path (Join-Path $Dossier "${nom}_$($conf.version)_x64-setup.exe")).Path
$pose = Join-Path $env:LOCALAPPDATA $nom
$donnees = Join-Path $env:LOCALAPPDATA $conf.identifier
$relais = Join-Path $donnees 'assistant'
$cle = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$nom"

function Exiger([bool]$Vrai, [string]$Quoi) {
  if (-not $Vrai) { throw "Raté : $Quoi" }
  Write-Host "Bon : $Quoi"
}

function Lancer([string]$Programme, [string[]]$Suite) {
  $rendu = Start-Process -FilePath $Programme -ArgumentList $Suite -PassThru -Wait
  return $rendu.ExitCode
}

function Ouvrir-Assistant([string]$Programme) {
  $infos = [Diagnostics.ProcessStartInfo]::new($Programme, '--mcp')
  $infos.UseShellExecute = $false
  $infos.RedirectStandardInput = $true
  $infos.RedirectStandardOutput = $true
  $infos.WorkingDirectory = $env:TEMP
  $ouvert = [Diagnostics.Process]::Start($infos)
  Start-Sleep -Seconds 2
  return $ouvert
}

Exiger ((Lancer $setup @('/S')) -eq 0) 'installation'
Exiger (Test-Path (Join-Path $pose "$nom.exe")) 'le programme est posé'
Exiger ((Get-ItemProperty $cle).DisplayVersion -eq $conf.version) 'Windows connaît la version'
Exiger ((Lancer (Join-Path $pose "$nom.exe") @('--verifier-le-depart')) -eq 0) 'il se lance'

$direct = Ouvrir-Assistant (Join-Path $pose "$nom.exe")
Exiger (-not $direct.HasExited) 'un assistant se sert du programme installé'
Exiger ((Lancer $setup @('/S')) -eq 0) 'installation par-dessus, assistant ouvert'
Exiger (-not $direct.HasExited) "l'assistant est toujours là"

New-Item -ItemType Directory -Force $relais | Out-Null
Copy-Item (Join-Path $pose '*.exe'), (Join-Path $pose '*.dll') $relais
$copie = Ouvrir-Assistant (Join-Path $relais "$nom.exe")
Exiger (-not $copie.HasExited) 'un assistant se sert de la copie'
'essai' | Set-Content (Join-Path $donnees 'journal.txt')

Exiger ((Lancer (Join-Path $pose 'uninstall.exe') @('/S', "_?=$pose")) -eq 0) 'désinstallation'
Exiger ($direct.WaitForExit(5000) -and $copie.WaitForExit(5000)) 'les assistants sont arrêtés'
Exiger (-not (Test-Path (Join-Path $pose "$nom.exe"))) 'le programme est parti'
Exiger (-not (Test-Path $relais)) 'la copie est partie'
Exiger (Test-Path (Join-Path $donnees 'journal.txt')) 'les réglages restent'
Exiger (-not (Test-Path $cle)) "Windows ne le connaît plus"
Remove-Item -Recurse -Force $pose, $donnees -ErrorAction SilentlyContinue
