param([switch]$SmokeTest)
$ErrorActionPreference = 'Stop'
$root = $PSScriptRoot
$buildRoot = Join-Path ([IO.Path]::GetPathRoot($root)) 'xcord-build'
$exe = Join-Path $buildRoot 'release\x-cord.exe'
if (!(Test-Path -LiteralPath $exe)) { throw 'Run ./build-windows.ps1 -Release first.' }
$compiler = Join-Path $root '.build-tools\nsis\makensis.exe'
if (!(Test-Path -LiteralPath $compiler)) { $compiler = (Get-Command makensis.exe -ErrorAction Stop).Source }
$framework = Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319'
$csc = Join-Path $framework 'csc.exe'
if (!(Test-Path -LiteralPath $csc)) { throw '.NET Framework 4.8 developer runtime is required.' }
$version = [regex]::Match((Get-Content (Join-Path $root 'apps/desktop/Cargo.toml') -Raw), '(?m)^version\s*=\s*"([^"]+)"').Groups[1].Value
if (!$version -or $version -notmatch '^[A-Za-z0-9.+-]+$') { throw 'Invalid project version.' }
$name = if ($SmokeTest) { 'X-Cord-Test-' + [guid]::NewGuid().ToString('N') } else { 'X-Cord' }
$reg = "Software\Microsoft\Windows\CurrentVersion\Uninstall\$name"
$dist = Join-Path $root 'dist'
New-Item -ItemType Directory -Force -Path $dist | Out-Null
$work = Join-Path $dist ('build-' + [guid]::NewGuid().ToString('N'))
$payload = Join-Path $work 'payload'
New-Item -ItemType Directory -Path $payload -Force | Out-Null
$source = Join-Path $root 'packaging\windows\installer'
$icon = Join-Path $root 'packaging\windows\xcord.ico'
$setupIcon = Join-Path $root 'packaging\windows\setup.ico'
$logo = Join-Path $root 'assets\xcord\icon.png'
$backend = Join-Path $work 'backend.exe'
$output = Join-Path $dist $(if ($SmokeTest) { "$name.exe" } else { 'X-Cord-Installer.exe' })
$setup = Join-Path $work 'frontend.exe'
$info = Join-Path $work 'BuildInfo.cs'
$utf8 = New-Object System.Text.UTF8Encoding($false)
try {
    Copy-Item -LiteralPath $exe -Destination (Join-Path $payload 'x-cord.exe')
    Copy-Item -LiteralPath (Join-Path $root 'assets\lucide\LICENSE') -Destination (Join-Path $payload 'Lucide-LICENSE.txt')
    Copy-Item -LiteralPath (Join-Path $root 'assets\bootstrap\LICENSE') -Destination (Join-Path $payload 'Bootstrap-Icons-LICENSE.txt')
    $bytes = (Get-Item -LiteralPath $exe).Length + 8MB
    $references = @(
        "/reference:$(Join-Path $framework 'System.Xaml.dll')",
        "/reference:$(Join-Path $framework 'WPF\WindowsBase.dll')",
        "/reference:$(Join-Path $framework 'WPF\PresentationCore.dll')",
        "/reference:$(Join-Path $framework 'WPF\PresentationFramework.dll')"
    )
    $common = @('/nologo','/target:winexe','/optimize+','/codepage:65001',
        "/resource:$(Join-Path $source 'Installer.xaml'),Xcord.Installer.xaml",
        "/resource:$logo,Xcord.Icon.png") + $references
    $sources = @((Join-Path $source 'Setup.cs'), (Join-Path $source 'FolderPicker.cs'), $info)
    function Write-BuildInfo([string]$remove) {
        $description = if ($remove -eq 'true') { 'X-Cord Uninstaller' } else { 'X-Cord Installer' }
        $content = '[assembly: System.Reflection.AssemblyTitle("' + $description + '")]' +
            '[assembly: System.Reflection.AssemblyDescription("' + $description + '")]' +
            '[assembly: System.Reflection.AssemblyProduct("X-Cord")]' +
            '[assembly: System.Reflection.AssemblyInformationalVersion("' + $version + '")]' +
            '[assembly: System.Reflection.AssemblyFileVersion("' + ($version -split '[-+]')[0] + '.0")]' +
            'internal static class BuildInfo {' +
            'internal static readonly bool Remove = ' + $remove + ';' +
            'internal const string Version = "' + $version + '";' +
            'internal const string RegistryPath = @"' + $reg + '";' +
            'internal const long PayloadBytes = ' + $bytes + 'L;}'
        [IO.File]::WriteAllText($info, $content, $utf8)
    }
    Write-BuildInfo 'true'
    & $csc @common "/win32icon:$icon" "/out:$(Join-Path $payload 'X-Cord-Remove.exe')" @sources
    if ($LASTEXITCODE -ne 0) { throw 'Uninstaller UI compilation failed.' }
    & $compiler "/DPAYLOAD=$payload" "/DOUTPUT=$backend" "/DREGKEY=$reg" "/DSHORTCUT_NAME=$name" "/DAPPVERSION=$version" (Join-Path $root 'packaging\windows\xcord.nsi')
    if ($LASTEXITCODE -ne 0) { throw 'Installation backend compilation failed.' }
    Write-BuildInfo 'false'
    & $csc @common "/win32icon:$setupIcon" "/resource:$backend,Xcord.Backend.exe" "/out:$setup" @sources
    if ($LASTEXITCODE -ne 0) { throw 'Installer UI compilation failed.' }
    Move-Item -LiteralPath $setup -Destination $output -Force
    if ($SmokeTest) {
        try {
            & (Join-Path $root 'test-windows-installer.ps1') -SetupPath $output -RegistryName $name -ShortcutName $name
        } finally { Remove-Item -LiteralPath $output -Force }
    } else { Write-Host "Created $output" }
} finally {
    $resolved = (Resolve-Path -LiteralPath $work).Path
    if ([IO.Path]::GetDirectoryName($resolved) -eq (Resolve-Path -LiteralPath $dist).Path) {
        Remove-Item -LiteralPath $resolved -Recurse -Force
    }
}
