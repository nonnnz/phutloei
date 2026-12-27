# Installs the latest Phutloei on Windows, for the current user:
#   irm https://raw.githubusercontent.com/nonnnz/phutloei/main/install.ps1 | iex
& {
  $ErrorActionPreference = "Stop"
  $ProgressPreference = "SilentlyContinue"  # The progress bar makes downloads many times slower.
  [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
  if (-not [Environment]::Is64BitOperatingSystem) { throw "Phutloei needs 64-bit Windows." }

  $base = $env:PHUTLOEI_DOWNLOAD_BASE
  if (-not $base) { $base = "https://github.com/nonnnz/phutloei/releases/latest/download" }
  $name = "Phutloei-windows-x64-setup.exe"
  $folder = Join-Path ([IO.Path]::GetTempPath()) ("phutloei-" + [Guid]::NewGuid())
  New-Item -ItemType Directory $folder | Out-Null
  try {
    $setup = Join-Path $folder $name
    $sums = Join-Path $folder "SHA256SUMS.txt"
    Write-Host "Downloading Phutloei..."
    Invoke-WebRequest "$base/$name" -OutFile $setup -UseBasicParsing
    Invoke-WebRequest "$base/SHA256SUMS.txt" -OutFile $sums -UseBasicParsing
    $line = Get-Content $sums | Where-Object { $_ -match "\s\*?$([regex]::Escape($name))$" } | Select-Object -First 1
    if (-not $line) { throw "The release has no checksum for $name." }
    if ((Get-FileHash $setup -Algorithm SHA256).Hash -ne ($line -split "\s+")[0]) {
      throw "The download is damaged or was changed. Nothing was installed."
    }
    Write-Host "Checksum is correct. Installing..."
    # A running copy keeps its files locked.
    $old = Join-Path $env:LOCALAPPDATA "Phutloei"
    Get-Process phutloei, phutloei-worker -ErrorAction SilentlyContinue |
      Where-Object { $_.Path -and $_.Path.StartsWith("$old\") } |
      ForEach-Object { Stop-Process $_ -Force -ErrorAction SilentlyContinue; $_.WaitForExit(5000) | Out-Null }
    $run = Start-Process $setup -ArgumentList "/S" -Wait -PassThru
    if ($run.ExitCode -ne 0) { throw "The installer failed with code $($run.ExitCode)." }
  } finally {
    Remove-Item $folder -Recurse -Force -ErrorAction SilentlyContinue
  }
  if (-not $env:PHUTLOEI_NO_START) { Start-Process (Join-Path $env:LOCALAPPDATA "Phutloei\phutloei.exe") }
  Write-Host "Phutloei is installed. Press Ctrl + Alt + Space in any text field to dictate."
}
