$ErrorActionPreference = 'Stop'
$sigesServer = Join-Path (Split-Path -Parent $PSScriptRoot) 'vpn-server.exe'
foreach ($sigesMode in @('Demo','Servidor')) {
    $sigesPidFile=Join-Path $env:LOCALAPPDATA "SIGES\$sigesMode\server.pid"
    if (Test-Path -LiteralPath $sigesPidFile) {
        $sigesProcess=Get-Process -Id ([int](Get-Content -LiteralPath $sigesPidFile)) -ErrorAction SilentlyContinue
        if ($sigesProcess -and $sigesProcess.Path -eq $sigesServer) { Stop-Process -Id $sigesProcess.Id; Write-Host "Servidor $sigesMode detenido." }
    }
}
