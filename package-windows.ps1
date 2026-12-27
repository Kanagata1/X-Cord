param([switch]$SmokeTest)
$ErrorActionPreference = 'Stop'
$root = $PSScriptRoot
$buildRoot = Join-Path ([IO.Path]::GetPathRoot($root)) 'xcord-build'
$exe = Join-Path $buildRoot 'release\x-cord.exe'
if (!(Test-Path -LiteralPath $exe)) { throw 'Run ./build-windows.ps1 -Release first.' }
$compiler = Join-Path $root '.build-tools\nsis\makensis.exe'
if (!(Test-Path -LiteralPath $compiler)) { $compiler = (Get-Command makensis.exe -ErrorAction Stop).Source }
$dist = Join-Path $root 'dist'
New-Item -ItemType Directory -Force -Path $dist | Out-Null
$payload = Join-Path $dist ('payload-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $payload | Out-Null
try {
    Copy-Item -LiteralPath $exe -Destination (Join-Path $payload 'x-cord.exe')
    $output = Join-Path $dist 'X-Cord-Setup.exe'
    $defines = @()
    if ($SmokeTest) {
        $testName = 'X-Cord-Test-' + [guid]::NewGuid().ToString('N')
        $output = Join-Path $dist "$testName.exe"
        $defines = @("/DREGKEY=Software\Microsoft\Windows\CurrentVersion\Uninstall\$testName", "/DSHORTCUT_NAME=$testName")
    }
    & $compiler "/DPAYLOAD=$payload" "/DOUTPUT=$output" @defines (Join-Path $root 'packaging\windows\xcord.nsi')
    if ($LASTEXITCODE -ne 0) { throw 'NSIS compilation failed.' }
    if ($SmokeTest) {
        try {
            & (Join-Path $root 'test-windows-installer.ps1') -SetupPath $output -RegistryName $testName -ShortcutName $testName
        } finally {
            Remove-Item -LiteralPath $output -Force
        }
    } else {
        Write-Host "Created $output"
    }
} finally {
    $resolved = (Resolve-Path -LiteralPath $payload).Path
    if ([IO.Path]::GetDirectoryName($resolved) -eq (Resolve-Path -LiteralPath $dist).Path) {
        Remove-Item -LiteralPath $resolved -Recurse -Force
    }
}
