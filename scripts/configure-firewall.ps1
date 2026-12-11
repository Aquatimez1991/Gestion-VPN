param([int]$Port=8443)
$ErrorActionPreference='Stop'
if ($Port -lt 1024 -or $Port -gt 65535) { throw 'Puerto fuera de rango.' }
$sigesServer=(Resolve-Path (Join-Path (Split-Path -Parent $PSScriptRoot) 'vpn-server.exe')).Path
# Requires elevated Windows administrator privileges. One app, one TCP port,
# only local subnets on trusted Domain/Private profiles. Never opens the public profile.
$sigesRule='SIGES-Central-HTTPS'
if (Get-NetFirewallRule -Name $sigesRule -ErrorAction SilentlyContinue) { Remove-NetFirewallRule -Name $sigesRule }
New-NetFirewallRule -Name $sigesRule -DisplayName 'SIGES servidor central HTTPS (red local)' -Direction Inbound -Action Allow -Protocol TCP -LocalPort $Port -Program $sigesServer -RemoteAddress LocalSubnet -Profile Domain,Private | Out-Null
Write-Host "Regla creada para el puerto $Port en redes de dominio o privadas."
Write-Host 'Si la conexion actual esta clasificada como Publica, la regla no se aplica. TI debe validar el perfil de red.'
