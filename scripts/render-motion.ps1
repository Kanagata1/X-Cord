# Rebuild the silent 30 fps preview directly from synthetic demo framebuffers.
param([string]$FFmpeg = 'ffmpeg.exe')
$ErrorActionPreference = 'Stop'
$project = Split-Path -Parent $PSScriptRoot
$root = Join-Path ([IO.Path]::GetPathRoot($project)) 'xcord-build'
$ff = (Get-Command $FFmpeg -CommandType Application -ErrorAction Stop).Source
$manifest = Get-Content -LiteralPath (Join-Path $project 'apps\desktop\Cargo.toml') -Raw
$version = [regex]::Match($manifest, '(?m)^version\s*=\s*"([0-9]+\.[0-9]+\.[0-9]+)"').Groups[1].Value
if (!$version) { throw 'Missing version' }
$dist = Join-Path $project 'dist'
New-Item -ItemType Directory -Force -Path $dist | Out-Null
$out = Join-Path $dist ($version.Replace('.', '') + '-motion.mp4')
$work = Join-Path $root ('capture-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $work | Out-Null
try {
    $scenes=@('--deck=1 --collection=13 --fx-shot','--deck=3 --collection=15 --tour-tabs','--deck=2 --collection=12 --mio --gesture')
    $index=0
    foreach($style in $scenes){
        $folder="$work\part$index"
        $flags="--demo --page=dm-intro --nova --busy-chat --width=1440 --height=860 --workspace=3 $style --animations --motion-frames --output=$folder"
        $process=Start-Process -FilePath "$root\release\examples\profile_preview.exe" -ArgumentList $flags -WorkingDirectory $project -WindowStyle Hidden -PassThru -Wait
        if ($process.ExitCode -ne 0 -or (Get-ChildItem $folder -Filter "*.png").Count -ne 120) {throw "Frame capture failed $index ($($process.ExitCode))"}
        $index++
    }
    & $ff -hide_banner -loglevel error -y -framerate 30 -i "$work\part0\%03d.png" -framerate 30 -i "$work\part1\%03d.png" -framerate 30 -i "$work\part2\%03d.png" -filter_complex "[0:v][1:v][2:v]concat=n=3:v=1:a=0,pad=ceil(iw/2)*2:ceil(ih/2)*2[v]" -map '[v]' -an -c:v libx264 -pix_fmt yuv420p -crf 16 -preset veryfast -threads 3 -movflags +faststart "$work\motion.mp4"
    if($LASTEXITCODE){throw "ffmpeg failed"}
    Copy-Item -LiteralPath "$work\motion.mp4" -Destination $out
    Write-Host "Created $out"
} finally {
    $target = (Resolve-Path -LiteralPath $work).Path
    if ([IO.Path]::GetDirectoryName($target) -eq (Resolve-Path -LiteralPath $root).Path -and
        [IO.Path]::GetFileName($target) -match '^capture-[0-9a-f]{32}$') {
        Remove-Item -LiteralPath $target -Recurse -Force
    }
}
