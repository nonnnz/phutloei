# Installs the built package silently, starts it, checks the bundled engine, and uninstalls it.
$ErrorActionPreference = "Stop"
$setup = Get-ChildItem apps/desktop/src-tauri/target/release/bundle/nsis/*.exe | Select-Object -First 1
Start-Process $setup.FullName -ArgumentList "/S" -Wait
$dir = Join-Path $env:LOCALAPPDATA "Phutloei"
$exe = Join-Path $dir "phutloei.exe"
if (-not (Test-Path $exe)) { throw "not installed: $exe" }
# The installed app must not depend on developer tools.
$env:PATH = "$env:SystemRoot\System32;$env:SystemRoot"
$app = Start-Process $exe -PassThru
$engine = $null
foreach ($i in 1..60) {
  Start-Sleep -Milliseconds 500
  $engine = Get-Process phutloei-worker -ErrorAction SilentlyContinue
  if ($engine) { break }
}
if (-not $engine) { throw "the engine did not start" }
Start-Sleep 5
if ($app.HasExited) { throw "the app exited with $($app.ExitCode)" }
if (-not (Get-Process phutloei-worker -ErrorAction SilentlyContinue)) { throw "the engine exited" }
Stop-Process -Id $app.Id
Start-Sleep 3
if (Get-Process phutloei-worker -ErrorAction SilentlyContinue) { throw "the engine outlived the app" }
Start-Process (Join-Path $dir "uninstall.exe") -ArgumentList "/S" -Wait
Start-Sleep 5
if (Test-Path $exe) { throw "uninstall left the app behind" }
Write-Host "install, start, engine, exit and uninstall succeeded"
