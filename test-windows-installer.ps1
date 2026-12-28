param(
    [string]$SetupPath = (Join-Path $PSScriptRoot 'dist\X-Cord-Installer.exe'),
    [string]$RegistryName = 'X-Cord',
    [string]$ShortcutName = 'X-Cord'
)
$ErrorActionPreference = 'Stop'
$setup = $SetupPath
$key = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$RegistryName"
$shortcut = Join-Path ([Environment]::GetFolderPath('Programs')) "$ShortcutName.lnk"
if ((Test-Path -LiteralPath $key) -or (Test-Path -LiteralPath $shortcut)) {
    throw 'An X-Cord installation or shortcut already exists. The isolated test was skipped.'
}
$testDir = Join-Path $env:LOCALAPPDATA ('Temp\XcordSetupTest-' + [guid]::NewGuid().ToString('N'))
if ($testDir -match '\s') { throw 'NSIS /D requires a test path without spaces.' }
$install = Start-Process -FilePath $setup -ArgumentList @('/S', "/D=$testDir") -WindowStyle Hidden -Wait -PassThru
if ($install.ExitCode -ne 0) { throw "Installer exit code $($install.ExitCode)" }
try {
    foreach ($name in @('x-cord.exe','uninstall.exe')) {
        if (!(Test-Path -LiteralPath (Join-Path $testDir $name))) { throw "Missing installed file $name" }
    }
    $marker = Join-Path $testDir 'settings.test'
    try {
        Set-Content -LiteralPath $marker -Value 'preserve'
        $version = (Get-ItemProperty -LiteralPath $key).DisplayVersion
        Set-ItemProperty -LiteralPath $key -Name DisplayVersion -Value '0.1.0'
        $update = Start-Process -FilePath $setup -ArgumentList '/S' -WindowStyle Hidden -Wait -PassThru
        if ($update.ExitCode -ne 0 -or (Get-ItemProperty -LiteralPath $key).DisplayVersion -ne $version -or
            (Get-Content -LiteralPath $marker) -ne 'preserve') { throw 'In-place upgrade failed.' }
    } finally { Remove-Item -LiteralPath $marker -ErrorAction SilentlyContinue }
    if (!(Test-Path -LiteralPath $shortcut)) { throw 'Start Menu shortcut was not created.' }
    $registered = (Get-ItemProperty -LiteralPath $key).InstallLocation
    if ($registered -ne $testDir) { throw 'Unexpected installation registry path.' }
} finally {
    $uninstaller = Join-Path $testDir 'uninstall.exe'
    if ((Test-Path -LiteralPath $uninstaller) -and (Test-Path -LiteralPath $key) -and
        (Get-ItemProperty -LiteralPath $key).InstallLocation -eq $testDir) {
        Start-Process -FilePath $uninstaller -ArgumentList '/S' -WindowStyle Hidden -Wait | Out-Null
    }
}
for ($i = 0; $i -lt 30 -and (Test-Path -LiteralPath $key); $i++) { Start-Sleep -Seconds 1 }
if ((Test-Path -LiteralPath $key) -or (Test-Path -LiteralPath $shortcut) -or (Test-Path -LiteralPath $testDir)) {
    throw "Uninstall did not finish cleanly. Inspect $testDir."
}
Write-Host 'X-Cord installation and uninstall verified.'
