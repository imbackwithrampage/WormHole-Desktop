# A quick test copy of WormHole, beside the installed one: no installer, nothing replaced.
# It has its own settings and sign-in in %LOCALAPPDATA%\WormHole-Try.
Set-Location -LiteralPath $PSScriptRoot
$run = Join-Path $PSScriptRoot 'target\try-run'
$exe = Join-Path $run 'wormhole.exe'

Write-Host 'Building a test copy of WormHole...'
cargo build --profile quick --offline -j 6
if ($LASTEXITCODE) {
    Write-Host 'The build failed; the messages above say why.'
    Read-Host 'Press Enter to close'
    exit 1
}

# Only the previous test copy is closed. The installed WormHole is left alone.
Get-Process wormhole -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe } | ForEach-Object {
    Stop-Process -Id $_.Id -Force
    $_.WaitForExit(5000) | Out-Null
}
New-Item -ItemType Directory -Force $run | Out-Null
Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'target\quick\wormhole.exe') -Destination $exe -Force

$env:YTM_DATA_DIR = Join-Path $env:LOCALAPPDATA 'WormHole-Try'
# Notes the frame rate reached in wormhole.log, every 5 seconds.
$env:YTM_FPS_LOG = '1'
Start-Process -FilePath $exe
Write-Host 'Test copy started.'
