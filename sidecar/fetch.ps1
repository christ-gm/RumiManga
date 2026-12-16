# Descarga Suwayomi-Server (motor de extensiones, MPL-2.0) en una versión fijada
# y verifica su SHA-256 con el Checksums.sha256 oficial del release.
param([string]$Version = "v2.4.2373")
$ErrorActionPreference = "Stop"
$bin = Join-Path $PSScriptRoot "bin"
New-Item -ItemType Directory -Force $bin | Out-Null
$name = "Suwayomi-Server-$Version.jar"
$base = "https://github.com/Suwayomi/Suwayomi-Server/releases/download/$Version"
$jar = Join-Path $bin $name

if (-not (Test-Path $jar)) {
    Write-Host "Descargando $name ..."
    Invoke-WebRequest "$base/$name" -OutFile "$jar.part"
    Move-Item -Force "$jar.part" $jar
}
$sums = (Invoke-WebRequest "$base/Checksums.sha256" -UseBasicParsing).Content
if ($sums -is [byte[]]) { $sums = [System.Text.Encoding]::UTF8.GetString($sums) }
$expected = ($sums -split "`n" | Where-Object { $_ -match [regex]::Escape($name) } | ForEach-Object { ($_ -split '\s+')[0] }) | Select-Object -First 1
$actual = (Get-FileHash $jar -Algorithm SHA256).Hash
if (-not $expected -or $actual -ne $expected.ToUpper()) {
    Remove-Item $jar
    throw "SHA-256 no coincide para $name (esperado $expected, obtenido $actual)"
}
Copy-Item -Force $jar (Join-Path $bin "suwayomi-server.jar")
Write-Host "OK: $jar"
