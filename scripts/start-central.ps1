param([switch]$Demo)
$ErrorActionPreference = 'Stop'
$sigesRoot = Split-Path -Parent $PSScriptRoot
$sigesServer = Join-Path $sigesRoot 'vpn-server.exe'
$sigesClient = Join-Path $sigesRoot 'SIGES.exe'
$sigesMode = if ($Demo) { 'Demo' } else { 'Servidor' }
$sigesData = Join-Path $env:LOCALAPPDATA "SIGES\$sigesMode"
$sigesPidFile = Join-Path $sigesData 'server.pid'
New-Item -ItemType Directory -Path $sigesData -Force | Out-Null
try {
    $sigesHealth = $null
    try { $sigesHealth = Invoke-RestMethod 'http://127.0.0.1:8787/api/health' -TimeoutSec 2 } catch {}
    if ($sigesHealth) {
        if ($sigesHealth.service -ne 'siges' -or $sigesHealth.demo -ne [bool]$Demo -or !(Test-Path -LiteralPath $sigesPidFile)) { throw 'El puerto local 8787 ya esta en uso. Cierre el otro servidor antes de iniciar este modo.' }
        $sigesProcess = Get-Process -Id ([int](Get-Content -LiteralPath $sigesPidFile)) -ErrorAction Stop
        if ($sigesProcess.Path -ne $sigesServer) { throw 'El proceso existente corresponde a otra instalacion. Use su lanzador o cierre ese servidor.' }
    } else {
        $env:VPN_DB = Join-Path $sigesData 'central.sqlite'
        $env:VPN_PORT = '8787'
        if (!$Demo -and !(Test-Path -LiteralPath (Join-Path $sigesData 'initialized'))) {
            $sigesPassword = Read-Host 'Contrasena inicial de admin (minimo 12 caracteres)' -AsSecureString
            $env:VPN_ADMIN_PASSWORD = [System.Net.NetworkCredential]::new('', $sigesPassword).Password
            if ($env:VPN_ADMIN_PASSWORD.Length -lt 12) { throw 'La contrasena debe tener al menos 12 caracteres.' }
        }
        $sigesArguments = if ($Demo) { @('--demo') } else { @() }
        $sigesStart = @{ FilePath=$sigesServer; WorkingDirectory=$sigesRoot; WindowStyle='Hidden'; PassThru=$true; RedirectStandardOutput=(Join-Path $sigesData 'server-out.log'); RedirectStandardError=(Join-Path $sigesData 'server-error.log') }
        if ($sigesArguments.Count) { $sigesStart.ArgumentList=$sigesArguments }
        $sigesProcess = Start-Process @sigesStart
        Remove-Item Env:VPN_ADMIN_PASSWORD -ErrorAction SilentlyContinue
        for ($sigesAttempt=0; $sigesAttempt -lt 30; $sigesAttempt++) {
            Start-Sleep -Milliseconds 500
            $sigesProcess.Refresh()
            if ($sigesProcess.HasExited) { throw "El servicio no inicio. Revise $sigesData\server-error.log" }
            try { $sigesHealth=Invoke-RestMethod 'http://127.0.0.1:8787/api/health' -TimeoutSec 2; break } catch {}
        }
        if (!$sigesHealth -or $sigesHealth.service -ne 'siges' -or $sigesHealth.demo -ne [bool]$Demo) { Stop-Process -Id $sigesProcess.Id -ErrorAction SilentlyContinue; throw 'El servicio no respondio correctamente.' }
        $sigesProcess.Id | Set-Content -LiteralPath $sigesPidFile
        'SIGES' | Set-Content -LiteralPath (Join-Path $sigesData 'initialized')
    }
    $env:VPN_API_URL = 'http://127.0.0.1:8787'
    $env:SIGES_CONFIG_PATH = Join-Path $sigesData 'control-connection.json'
    Start-Process -FilePath $sigesClient -WorkingDirectory $sigesRoot -WindowStyle Hidden
    Write-Host "SIGES $sigesMode iniciado. Datos: $sigesData"
    Write-Host 'El servidor permanece activo al cerrar la aplicacion. Use Detener-Servidor.cmd para detenerlo.'
    if ($Demo) { Write-Host 'Datos ficticios. Usuario: admin / Contrasena: Demo-Vpn-2026!' }
} catch {
    Write-Error $_ -ErrorAction Continue
    Read-Host 'Pulse Entrar para cerrar' | Out-Null
    exit 1
} finally {
    Remove-Item Env:VPN_ADMIN_PASSWORD,Env:VPN_DB,Env:VPN_PORT,Env:VPN_API_URL,Env:SIGES_CONFIG_PATH -ErrorAction SilentlyContinue
    if ($sigesPassword) { $sigesPassword.Dispose() }
}
