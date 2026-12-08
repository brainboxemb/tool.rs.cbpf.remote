param([switch]$Ci)

$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')
$binary = if ($IsWindows) { 'target/debug/cbpf-remote.exe' } else { 'target/debug/cbpf-remote' }
New-Item -ItemType Directory -Force build-evidence | Out-Null
if ($Ci) {
  $setupTimer = [System.Diagnostics.Stopwatch]::StartNew()
  if ($IsLinux) {
    sudo apt-get install -y --no-install-recommends libxkbcommon-x11-0
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
  } elseif ($IsWindows) {
    $archive = Join-Path $env:RUNNER_TEMP 'mesa-llvmpipe.7z'
    Invoke-WebRequest -Uri 'https://github.com/mmozeiko/build-mesa/releases/download/26.3.1/mesa-llvmpipe-x64-26.3.1.7z' -OutFile $archive
    if ((Get-FileHash $archive -Algorithm SHA256).Hash -ne '08145a3717e0c1be0d97b74b53070f14eb39cb2f7de22f84fe20d1a581299c12') { throw 'Mesa archive checksum mismatch' }
    $folder = Join-Path $env:RUNNER_TEMP 'mesa-llvmpipe'
    & 7z x $archive "-o$folder" -y
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    $driver = @(Get-ChildItem $folder -Recurse -File -Filter opengl32.dll)
    if ($driver.Count -ne 1) { throw 'Expected one x64 OpenGL DLL' }
    $testFolder = Join-Path $env:RUNNER_TEMP 'gui-test'
    New-Item -ItemType Directory -Force $testFolder | Out-Null
    Copy-Item $driver[0].FullName $testFolder
    Copy-Item target/debug/cbpf-remote.exe $testFolder
    if ((Get-FileHash (Join-Path $testFolder 'cbpf-remote.exe')).Hash -ne (Get-FileHash target/debug/cbpf-remote.exe).Hash) { throw 'GUI test executable changed' }
  }
  $setupTimer.Stop()
  $seconds = $setupTimer.Elapsed.TotalSeconds.ToString('F3', [System.Globalization.CultureInfo]::InvariantCulture)
  "GUI setup: $seconds s" | Tee-Object -FilePath build-evidence/timings.txt -Append
  if ($env:GITHUB_STEP_SUMMARY) { Add-Content -Path $env:GITHUB_STEP_SUMMARY -Value "| GUI setup | $seconds | 0 |" }
}

$binary = Resolve-Path $binary
$timer = [System.Diagnostics.Stopwatch]::StartNew()
if ($Ci -and $IsLinux) {
  $env:LIBGL_ALWAYS_SOFTWARE = '1'
  $process = Start-Process -FilePath xvfb-run -ArgumentList @('-a', $binary.Path, '--gui-smoke') -PassThru -RedirectStandardOutput build-evidence/gui-out.txt -RedirectStandardError build-evidence/gui-error.txt
} elseif ($Ci -and $IsWindows) {
  $env:LIBGL_ALWAYS_SOFTWARE = '1'
  $testBinary = Join-Path $env:RUNNER_TEMP 'gui-test/cbpf-remote.exe'
  $process = Start-Process -FilePath $testBinary -ArgumentList '--gui-smoke' -PassThru -RedirectStandardOutput build-evidence/gui-out.txt -RedirectStandardError build-evidence/gui-error.txt
} else {
  $process = Start-Process -FilePath $binary.Path -ArgumentList '--gui-smoke' -PassThru -RedirectStandardOutput build-evidence/gui-out.txt -RedirectStandardError build-evidence/gui-error.txt
}
if (-not $process.WaitForExit(30000)) {
  $process.Kill($true)
  throw 'GUI check did not exit within 30 seconds'
}
$timer.Stop()
$seconds = $timer.Elapsed.TotalSeconds.ToString('F3', [System.Globalization.CultureInfo]::InvariantCulture)
Get-Content build-evidence/gui-out.txt
Get-Content build-evidence/gui-error.txt
"GUI smoke: $seconds s (exit $($process.ExitCode))" | Tee-Object -FilePath build-evidence/timings.txt -Append
if ($env:GITHUB_STEP_SUMMARY) { Add-Content -Path $env:GITHUB_STEP_SUMMARY -Value "| GUI smoke | $seconds | $($process.ExitCode) |" }
if ($process.ExitCode -ne 0 -or (Get-Content build-evidence/gui-out.txt -Raw).Trim() -cne 'GUI smoke passed') { throw 'GUI check failed' }
