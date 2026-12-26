# Builds dist\Hamseda.exe, and dist\Hamseda-Setup.exe when NSIS is installed.
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
foreach ($t in 'cargo', 'cmake', 'git') { if (-not (Get-Command $t -ErrorAction SilentlyContinue)) { throw "$t is missing. See README.md" } }
$env:CMAKE_POLICY_VERSION_MINIMUM = '3.5'   # the bundled Opus is older than CMake 4
cargo build --release -p hamseda
if ($LASTEXITCODE) { throw 'build failed' }
New-Item -ItemType Directory -Force dist | Out-Null
Copy-Item target\release\hamseda.exe dist\Hamseda.exe -Force
$nsis = @("${env:ProgramFiles(x86)}\NSIS\makensis.exe", "$env:ProgramFiles\NSIS\makensis.exe") | Where-Object { Test-Path $_ } | Select-Object -First 1
if ($nsis) { Push-Location installer; & $nsis /V2 hamseda.nsi; $c = $LASTEXITCODE; Pop-Location; if ($c) { throw 'installer failed' } }
Get-ChildItem dist
