param([switch]$NoClient,[switch]$Stop)
$ErrorActionPreference='Stop'
$sigesRoot=Split-Path -Parent $PSScriptRoot
$sigesServer=Join-Path $sigesRoot 'vpn-server.exe'
$sigesClient=Join-Path $sigesRoot 'SIGES.exe'
$sigesData=if ($env:SIGES_V01_DATA_DIR) { [System.IO.Path]::GetFullPath($env:SIGES_V01_DATA_DIR) } else { Join-Path $env:LOCALAPPDATA 'SIGES\Prototipo-v01' }
$sigesRecord=Join-Path $sigesData 'server.json'
$sigesPort=18787
$sigesBase="http://127.0.0.1:$sigesPort"
try {
    if ($Stop) {
        if (Test-Path -LiteralPath $sigesRecord) {
            $sigesSaved=Get-Content -LiteralPath $sigesRecord -Raw | ConvertFrom-Json
            $sigesProcess=Get-Process -Id $sigesSaved.pid -ErrorAction SilentlyContinue
            if ($sigesProcess -and $sigesProcess.Path -eq $sigesServer -and $sigesProcess.StartTime.ToUniversalTime().ToString('o') -eq $sigesSaved.started_at) {
                Stop-Process -Id $sigesProcess.Id
                $sigesProcess.WaitForExit(5000) | Out-Null
                Write-Host 'Servidor del prototipo v0.1 detenido. Los datos se conservan.'
            }
        }
        exit 0
    }
    New-Item -ItemType Directory -Path $sigesData -Force | Out-Null
    $sigesHealth=$null
    try {$sigesHealth=Invoke-RestMethod "$sigesBase/api/health" -TimeoutSec 2} catch {}
    if ($sigesHealth) {
        if (!(Test-Path -LiteralPath $sigesRecord)) { throw "El puerto $sigesPort esta ocupado por otro servicio." }
        $sigesSaved=Get-Content -LiteralPath $sigesRecord -Raw | ConvertFrom-Json
        $sigesProcess=Get-Process -Id $sigesSaved.pid -ErrorAction Stop
        if ($sigesProcess.Path -ne $sigesServer -or $sigesProcess.StartTime.ToUniversalTime().ToString('o') -ne $sigesSaved.started_at -or $sigesHealth.instance_id -ne $sigesSaved.instance_id -or $sigesHealth.service -ne 'siges' -or $sigesHealth.demo -ne $true) { throw 'Ya existe otra instancia en ese puerto. No se cambiara su conexion.' }
    } else {
        $sigesDb=Join-Path $sigesData 'demo.sqlite'
        $sigesSeed=Join-Path $sigesRoot 'datos-iniciales\demo.sqlite'
        if (!(Test-Path -LiteralPath $sigesDb) -and (Test-Path -LiteralPath $sigesSeed)) { Copy-Item -LiteralPath $sigesSeed -Destination $sigesDb }
        $env:VPN_DB=$sigesDb
        $env:VPN_PORT=[string]$sigesPort
        $sigesProcess=Start-Process -FilePath $sigesServer -ArgumentList '--demo' -WorkingDirectory $sigesRoot -WindowStyle Hidden -PassThru -RedirectStandardOutput (Join-Path $sigesData 'server-out.log') -RedirectStandardError (Join-Path $sigesData 'server-error.log')
        for ($sigesAttempt=0;$sigesAttempt -lt 30;$sigesAttempt++) {
            Start-Sleep -Milliseconds 400
            $sigesProcess.Refresh()
            if ($sigesProcess.HasExited) { throw "No se pudo iniciar SIGES. Revise $sigesData\server-error.log" }
            try { $sigesHealth=Invoke-RestMethod "$sigesBase/api/health" -TimeoutSec 2; break } catch {}
        }
        if (!$sigesHealth -or $sigesHealth.service -ne 'siges' -or $sigesHealth.demo -ne $true) { Stop-Process -Id $sigesProcess.Id -ErrorAction SilentlyContinue; throw 'El servicio no respondio correctamente.' }
        @{pid=$sigesProcess.Id;started_at=$sigesProcess.StartTime.ToUniversalTime().ToString('o');instance_id=$sigesHealth.instance_id} | ConvertTo-Json | Set-Content -LiteralPath $sigesRecord -Encoding UTF8
    }
    if (!$NoClient) {
        $env:VPN_API_URL=$sigesBase
        $env:SIGES_CONFIG_PATH=Join-Path $sigesData 'connection.json'
        Start-Process -FilePath $sigesClient -WorkingDirectory $sigesRoot -WindowStyle Normal
    }
    Write-Host "SIGES prototipo v0.1 listo. Base persistente: $sigesData\demo.sqlite"
    Write-Host 'Datos sinteticos. Usuarios: analista, tecnico, supervisor, admin.'
    Write-Host 'Contrasena de demostracion: Demo-Vpn-2026!'
} catch {
    Write-Error $_ -ErrorAction Continue
    if (!$NoClient) { Read-Host 'Pulse Entrar para cerrar' | Out-Null }
    exit 1
} finally {
    Remove-Item Env:VPN_DB,Env:VPN_PORT,Env:VPN_API_URL,Env:SIGES_CONFIG_PATH -ErrorAction SilentlyContinue
}
