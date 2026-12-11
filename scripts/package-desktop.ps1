$ErrorActionPreference='Stop'
$sigesRoot=Split-Path -Parent $PSScriptRoot
$sigesPackage=Join-Path $sigesRoot 'dist-desktop\SIGES'
New-Item -ItemType Directory -Force -Path (Join-Path $sigesPackage 'scripts') | Out-Null
Copy-Item -LiteralPath (Join-Path $sigesRoot 'target\release\gestion-vpn.exe') -Destination (Join-Path $sigesPackage 'SIGES.exe')
Copy-Item -LiteralPath (Join-Path $sigesRoot 'target\release\vpn-server.exe') -Destination (Join-Path $sigesPackage 'vpn-server.exe')
foreach ($sigesScript in @('start-central.ps1','stop-central.ps1','configure-firewall.ps1')) { Copy-Item -LiteralPath (Join-Path $PSScriptRoot $sigesScript) -Destination (Join-Path $sigesPackage 'scripts') }
@'
@echo off
setlocal
set VPN_API_URL=
set SIGES_CONFIG_PATH=
start "" "%~dp0SIGES.exe"
'@ | Set-Content -LiteralPath (Join-Path $sigesPackage 'Iniciar-Cliente.cmd') -Encoding ASCII
foreach ($sigesMode in @('Demo','Real')) {
    $sigesArgument=if ($sigesMode -eq 'Demo') { ' -Demo' } else { '' }
    ('@echo off' + [Environment]::NewLine + 'powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\start-central.ps1"' + $sigesArgument) | Set-Content -LiteralPath (Join-Path $sigesPackage "Iniciar-Servidor-$sigesMode.cmd") -Encoding ASCII
}
('@echo off' + [Environment]::NewLine + 'powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\stop-central.ps1"') | Set-Content -LiteralPath (Join-Path $sigesPackage 'Detener-Servidor.cmd') -Encoding ASCII
Copy-Item -LiteralPath (Join-Path $sigesRoot 'docs\RED-LOCAL.md') -Destination (Join-Path $sigesPackage 'LEEME.md')
Get-FileHash -Algorithm SHA256 -LiteralPath (Join-Path $sigesPackage 'SIGES.exe'),(Join-Path $sigesPackage 'vpn-server.exe') | Select-Object Hash,@{Name='File';Expression={Split-Path -Leaf $_.Path}} | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $sigesPackage 'SHA256.json') -Encoding UTF8
Write-Host "Paquete preparado en $sigesPackage"
