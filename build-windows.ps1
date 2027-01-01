param([switch]$Release, [switch]$Preview)
$ErrorActionPreference = 'Stop'
$root = $PSScriptRoot
# Some hosts inject Git config with empty values. Native build scripts invoke Git
# and Windows can drop those empty variables when spawning a child process.
Get-ChildItem Env: | Where-Object Name -like 'GIT_CONFIG_*' | ForEach-Object {
    Remove-Item -LiteralPath "Env:$($_.Name)"
}
$dev = 'D:\IslandBuildTools\Common7\Tools\VsDevCmd.bat'
if (!(Test-Path -LiteralPath $dev)) {
    $vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
    $vs = & $vswhere -latest -products '*' -property installationPath
    $dev = Join-Path $vs 'Common7\Tools\VsDevCmd.bat'
}
if (!(Test-Path -LiteralPath $dev)) { throw 'Visual Studio C++ Build Tools and Windows SDK are required.' }
$variables = & cmd.exe /s /c "`"`"$dev`" -arch=x64 -host_arch=x64 >nul && set`""
foreach ($line in $variables) {
    if ($line -match '^([^=]+)=(.*)$') { [Environment]::SetEnvironmentVariable($matches[1], $matches[2], 'Process') }
}
$tools = Join-Path $root '.build-tools\Scripts'
if (Test-Path -LiteralPath $tools) { $env:PATH = "$tools;$env:PATH" }
$libclang = Join-Path $root '.build-tools\Lib\site-packages\clang\native'
if (Test-Path -LiteralPath (Join-Path $libclang 'libclang.dll')) { $env:LIBCLANG_PATH = $libclang }
$nasm = Join-Path $root '.build-tools\nasm\nasm-2.16.03'
if (Test-Path -LiteralPath $nasm) { $env:PATH = "$nasm;$env:PATH" }
# NASM's MSBuild integration mishandles include paths containing spaces.
# Keep native intermediate files in a space-free directory.
$env:CARGO_TARGET_DIR = Join-Path ([IO.Path]::GetPathRoot($root)) 'xcord-build'
$env:CMAKE_GENERATOR = 'Ninja'
$env:CARGO_BUILD_JOBS = '6'
if ($Preview) { & cargo build --locked --release --no-default-features -p x-cord --features demo --example profile_preview }
elseif ($Release) { & cargo build --locked --release --no-default-features -p x-cord } else { & cargo check -p x-cord }
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
