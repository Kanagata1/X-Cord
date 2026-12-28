param([string]$OutputPath = (Join-Path $PSScriptRoot '..\packaging\windows\setup.ico'))
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

function New-RoundedPath([single]$x, [single]$y, [single]$width, [single]$height, [single]$radius) {
    $path = New-Object System.Drawing.Drawing2D.GraphicsPath
    $diameter = $radius * 2
    $path.AddArc($x, $y, $diameter, $diameter, 180, 90)
    $path.AddArc(($x + $width - $diameter), $y, $diameter, $diameter, 270, 90)
    $path.AddArc(($x + $width - $diameter), ($y + $height - $diameter), $diameter, $diameter, 0, 90)
    $path.AddArc($x, ($y + $height - $diameter), $diameter, $diameter, 90, 90)
    $path.CloseFigure()
    return $path
}
function New-Color([string]$hex) { return [System.Drawing.ColorTranslator]::FromHtml($hex) }
function New-Polygon([single[]]$coordinates) {
    $points = for ($i = 0; $i -lt $coordinates.Length; $i += 2) {
        New-Object System.Drawing.PointF($coordinates[$i], $coordinates[($i + 1)])
    }
    $path = New-Object System.Drawing.Drawing2D.GraphicsPath
    $path.AddPolygon([System.Drawing.PointF[]]$points)
    return $path
}

$master = New-Object System.Drawing.Bitmap(1024, 1024, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
$graphics = [System.Drawing.Graphics]::FromImage($master)
$graphics.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
$graphics.Clear([System.Drawing.Color]::Transparent)
$plate = New-RoundedPath 46 46 920 920 242
$plateBrush = New-Object System.Drawing.Drawing2D.LinearGradientBrush([System.Drawing.Rectangle]::new(46,46,920,920), (New-Color '#494181'), (New-Color '#181735'), 55)
$graphics.FillPath($plateBrush, $plate)
$edge = New-Object System.Drawing.Pen((New-Color '#A9A1FF'), 7)
$graphics.DrawPath($edge, $plate)
$down = New-Polygon @(190,255,286,166,835,755,740,850)
$up = New-Polygon @(740,166,835,255,286,850,190,755)
$blue = New-Object System.Drawing.Drawing2D.LinearGradientBrush([System.Drawing.Rectangle]::new(190,166,645,684), (New-Color '#B5D9FF'), (New-Color '#6262F5'), 65)
$violet = New-Object System.Drawing.Drawing2D.LinearGradientBrush([System.Drawing.Rectangle]::new(190,166,645,684), (New-Color '#E3CBFF'), (New-Color '#7768FF'), 75)
$graphics.FillPath($blue, $down)
$graphics.FillPath($violet, $up)
# A small download badge identifies the setup executable in Explorer.
$badge = New-Object System.Drawing.SolidBrush((New-Color '#262244'))
$badgeEdge = New-Object System.Drawing.Pen((New-Color '#B8A7FF'), 9)
$graphics.FillEllipse($badge, 676, 676, 302, 302)
$graphics.DrawEllipse($badgeEdge, 676, 676, 302, 302)
$arrow = New-Polygon @(804,737,850,737,850,818,894,818,827,888,760,818,804,818)
$arrowBrush = New-Object System.Drawing.SolidBrush((New-Color '#E4D9FF'))
$graphics.FillPath($arrowBrush, $arrow)
$line = New-Object System.Drawing.Pen((New-Color '#E4D9FF'), 14)
$line.StartCap = $line.EndCap = [System.Drawing.Drawing2D.LineCap]::Round
$graphics.DrawLine($line, 770, 909, 884, 909)
$graphics.Dispose()

$frames = foreach ($size in @(16, 24, 32, 48, 64, 128, 256)) {
    $frame = New-Object System.Drawing.Bitmap($size, $size, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($frame)
    $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
    $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $g.DrawImage($master, 0, 0, $size, $size)
    $g.Dispose()
    $stream = New-Object System.IO.MemoryStream
    $frame.Save($stream, [System.Drawing.Imaging.ImageFormat]::Png)
    $frame.Dispose()
    ,$stream.ToArray()
    $stream.Dispose()
}
$file = [System.IO.File]::Create([System.IO.Path]::GetFullPath($OutputPath))
$writer = New-Object System.IO.BinaryWriter($file)
try {
    $writer.Write([uint16]0); $writer.Write([uint16]1); $writer.Write([uint16]$frames.Count)
    $offset = 6 + 16 * $frames.Count
    $sizes = @(16, 24, 32, 48, 64, 128, 256)
    for ($i = 0; $i -lt $frames.Count; $i++) {
        $dimension = [byte]($sizes[$i] % 256)
        $writer.Write($dimension); $writer.Write($dimension); $writer.Write([byte]0); $writer.Write([byte]0)
        $writer.Write([uint16]1); $writer.Write([uint16]32)
        $writer.Write([uint32]$frames[$i].Length); $writer.Write([uint32]$offset)
        $offset += $frames[$i].Length
    }
    foreach ($frame in $frames) { $writer.Write([byte[]]$frame) }
} finally {
    $writer.Dispose(); $master.Dispose()
    foreach ($resource in @($plate,$plateBrush,$edge,$down,$up,$blue,$violet,$badge,$badgeEdge,$arrow,$arrowBrush,$line)) { $resource.Dispose() }
}
