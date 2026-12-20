$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
function Invoke-BuildTool($Tool, [string[]]$Arguments) {
    & $Tool @Arguments
    if ($LASTEXITCODE -ne 0) { throw "$Tool failed ($LASTEXITCODE)" }
}
$version = (Get-Content Cargo.toml | Select-String '^version = "([^"]+)"').Matches.Groups[1].Value
if ($version -notmatch '^\d{1,2}\.\d{1,2}\.\d{1,2}$') { throw 'Invalid version' }
$compiler = Join-Path ${env:ProgramFiles(x86)} 'NSIS\makensis.exe'
if (!(Test-Path $compiler)) { $compiler = (Get-Command makensis.exe).Source }
$originalPath = $env:PATH
try {
    $env:PATH = "$PSScriptRoot\third_party\WinDivert\x64;$originalPath"
    Invoke-BuildTool cargo @('test','--locked')
} finally {
    $env:PATH = $originalPath
}
Invoke-BuildTool cargo @('build','--release','--locked','--target','x86_64-pc-windows-msvc')
New-Item -ItemType Directory -Force build,dist | Out-Null
foreach ($bin in 'traffic_limit','TrafficLimitService') {
    Copy-Item "target\x86_64-pc-windows-msvc\release\$bin.exe" build -Force
}
Invoke-BuildTool $compiler @("/DVERSION=$version",'installer\TrafficLimit.nsi')
