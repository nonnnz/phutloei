# Installs the built package with install.ps1, starts it, checks the bundled engine, and uninstalls it.
$ErrorActionPreference = "Stop"
$setup = Get-ChildItem apps/desktop/src-tauri/target/release/bundle/nsis/*.exe | Select-Object -First 1
$site = Join-Path $env:RUNNER_TEMP "site"
New-Item -ItemType Directory $site -Force | Out-Null
$name = "Phutloei-windows-x64-setup.exe"
Copy-Item $setup.FullName (Join-Path $site $name)
$server = Start-Process python -ArgumentList "-m", "http.server", "4598", "--bind", "127.0.0.1", "-d", $site -PassThru
Start-Sleep 3
$env:PHUTLOEI_DOWNLOAD_BASE = "http://127.0.0.1:4598"
$env:PHUTLOEI_NO_START = "1"
$sums = Join-Path $site "SHA256SUMS.txt"
# Windows PowerShell 5.1 is what people have, so test with that. A wrong checksum must stop it.
"$("0" * 64)  $name" | Set-Content $sums
powershell -NoProfile -ExecutionPolicy Bypass -Command "Get-Content -Raw install.ps1 | iex"
if (Test-Path (Join-Path $env:LOCALAPPDATA "Phutloei/phutloei.exe")) { throw "a wrong checksum was accepted" }
"$((Get-FileHash $setup.FullName).Hash.ToLower())  $name" | Set-Content $sums
powershell -NoProfile -ExecutionPolicy Bypass -Command "Get-Content -Raw install.ps1 | iex"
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
# Updating with the same command must work while the app is running.
& "$env:SystemRoot\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -ExecutionPolicy Bypass -Command "Get-Content -Raw install.ps1 | iex"
if ($LASTEXITCODE -ne 0) { throw "updating a running app failed" }
Stop-Process -Id $server.Id
$app = Start-Process $exe -PassThru
Start-Sleep 10
if ($app.HasExited -or -not (Get-Process phutloei-worker -ErrorAction SilentlyContinue)) { throw "the updated app did not start" }
Stop-Process -Id $app.Id
Start-Sleep 3
if (Get-Process phutloei-worker -ErrorAction SilentlyContinue) { throw "the engine outlived the app" }
Start-Process (Join-Path $dir "uninstall.exe") -ArgumentList "/S" -Wait
Start-Sleep 5
if (Test-Path $exe) { throw "uninstall left the app behind" }
Write-Host "install, start, engine, exit and uninstall succeeded"
exit 0
