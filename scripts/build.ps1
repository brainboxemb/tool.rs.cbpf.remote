$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')
$binary = if ($IsWindows) { 'target/debug/cbpf-remote.exe' } else { 'target/debug/cbpf-remote' }
function Invoke-CargoMeasured([string]$Label, [string[]]$CargoArgs) {
  $timer = [System.Diagnostics.Stopwatch]::StartNew()
  & cargo @CargoArgs
  $result = $LASTEXITCODE
  $timer.Stop()
  $seconds = $timer.Elapsed.TotalSeconds.ToString('F3', [System.Globalization.CultureInfo]::InvariantCulture)
  "$Label`: $seconds s (exit $result)" | Tee-Object -FilePath build-evidence/timings.txt -Append
  if ($env:GITHUB_STEP_SUMMARY) { Add-Content -Path $env:GITHUB_STEP_SUMMARY -Value "| $Label | $seconds | $result |" }
  if ($result -ne 0) { throw "Cargo failed: $Label" }
}
New-Item -ItemType Directory -Force build-evidence | Out-Null
if ($env:GITHUB_STEP_SUMMARY) { Add-Content -Path $env:GITHUB_STEP_SUMMARY -Value '| Command | Seconds | Exit |' }
if ($env:GITHUB_STEP_SUMMARY) { Add-Content -Path $env:GITHUB_STEP_SUMMARY -Value '| --- | ---: | ---: |' }
Invoke-CargoMeasured 'Cold build' @('build', '--locked', '--timings')
Copy-Item target/cargo-timings/cargo-timing.html build-evidence/cargo-timing.html
Invoke-CargoMeasured 'Warm unchanged build' @('build', '--locked')
$source = (Resolve-Path src/main.rs).Path
$original = [System.IO.File]::ReadAllBytes($source)
try {
  [System.IO.File]::AppendAllText($source, "`n// Measure a source edit.`n")
  Invoke-CargoMeasured 'Source-edit build' @('build', '--locked')
} finally {
  [System.IO.File]::WriteAllBytes($source, $original)
}
Invoke-CargoMeasured 'Restored-source build' @('build', '--locked')
Invoke-CargoMeasured 'Tests' @('test', '--locked')
$tree = @(cargo tree --locked --prefix none --format '{p}' --edges normal,build)
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
$tree | Set-Content build-evidence/cargo-tree.txt
$packages = @($tree | ForEach-Object { $_ -replace ' \(\*\)$', '' } | Sort-Object -Unique)
"Active packages including application: $($packages.Count)" | Tee-Object -FilePath build-evidence/timings.txt -Append
if ($packages -match '^(wgpu($|[- ])|rustpython|wasmtime|cranelift)') { throw 'Unexpected active dependency' }
git diff --exit-code -- Cargo.lock src/main.rs
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$binary = Resolve-Path $binary
$timer = [System.Diagnostics.Stopwatch]::StartNew()
$actual = & $binary.Path --hello
$result = $LASTEXITCODE
$timer.Stop()
$seconds = $timer.Elapsed.TotalSeconds.ToString('F3', [System.Globalization.CultureInfo]::InvariantCulture)
"Smoke: $seconds s (exit $result)" | Tee-Object -FilePath build-evidence/timings.txt -Append
if ($env:GITHUB_STEP_SUMMARY) { Add-Content -Path $env:GITHUB_STEP_SUMMARY -Value "| Executable smoke | $seconds | $result |" }
if ($result -ne 0 -or @($actual).Count -ne 1 -or $actual -cne 'Hello, world!') { throw 'Unexpected executable output' }
