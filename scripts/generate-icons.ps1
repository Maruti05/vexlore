# Generates the Vexlore application icon and the Microsoft Store tile images.
#
# Usage (from the repository root):
#   powershell -ExecutionPolicy Bypass -File scripts\generate-icons.ps1
#
# Outputs:
#   crates\app\assets\icon.ico              multi-size icon embedded in vexlore.exe
#   crates\app\assets\icon.png              256 px preview
#   packaging\msix\Assets\*.png             Store / MSIX logo sizes
#
# Replace the drawing code with your own artwork whenever you have a final logo;
# keep the same output file names so the packaging scripts keep working.

Add-Type -AssemblyName System.Drawing

$root = Split-Path -Parent $PSScriptRoot
$appAssets = Join-Path $root "crates\app\assets"
$storeAssets = Join-Path $root "packaging\msix\Assets"
New-Item -ItemType Directory -Force -Path $appAssets, $storeAssets | Out-Null

function Get-Color([int]$a, [int]$r, [int]$g, [int]$b) {
    return [System.Drawing.Color]::FromArgb($a, $r, $g, $b)
}

function New-MasterIcon([int]$size) {
    $s = $size / 256.0
    $bmp = New-Object System.Drawing.Bitmap $size, $size
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $g.Clear([System.Drawing.Color]::Transparent)

    # Rounded-square background with a diagonal accent gradient.
    $radius = 56 * $s
    $d = 2 * $radius
    $w = $size
    $bg = New-Object System.Drawing.Drawing2D.GraphicsPath
    $bg.AddArc(0, 0, $d, $d, 180, 90)
    $bg.AddArc($w - $d, 0, $d, $d, 270, 90)
    $bg.AddArc($w - $d, $w - $d, $d, $d, 0, 90)
    $bg.AddArc(0, $w - $d, $d, $d, 90, 90)
    $bg.CloseFigure()
    $start = New-Object System.Drawing.PointF 0, 0
    $end = New-Object System.Drawing.PointF $w, $w
    $grad = New-Object System.Drawing.Drawing2D.LinearGradientBrush $start, $end, (Get-Color 255 124 156 255), (Get-Color 255 79 107 240)
    $g.FillPath($grad, $bg)

    # Folder body and tab.
    $white = [System.Drawing.Brushes]::White
    $g.FillRectangle($white, 44 * $s, 92 * $s, 164 * $s, 112 * $s)
    $g.FillRectangle($white, 44 * $s, 68 * $s, 84 * $s, 40 * $s)

    # Magnifying lens and handle, drawn in the deep accent colour.
    $lensFill = New-Object System.Drawing.SolidBrush (Get-Color 255 255 255 255)
    $g.FillEllipse($lensFill, 130 * $s, 122 * $s, 74 * $s, 74 * $s)
    $ring = New-Object System.Drawing.Pen (Get-Color 255 35 55 130), (14 * $s)
    $g.DrawEllipse($ring, 134 * $s, 126 * $s, 66 * $s, 66 * $s)
    $handle = New-Object System.Drawing.Pen (Get-Color 255 35 55 130), (18 * $s)
    $handle.StartCap = [System.Drawing.Drawing2D.LineCap]::Round
    $handle.EndCap = [System.Drawing.Drawing2D.LineCap]::Round
    $g.DrawLine($handle, 194 * $s, 186 * $s, 222 * $s, 214 * $s)

    $g.Dispose()
    return $bmp
}

function New-Canvas([int]$width, [int]$height, [System.Drawing.Bitmap]$master, [int]$iconSize, [System.Drawing.Color]$background) {
    $bmp = New-Object System.Drawing.Bitmap $width, $height
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
    $g.Clear($background)
    $x = [int](($width - $iconSize) / 2)
    $y = [int](($height - $iconSize) / 2)
    $g.DrawImage($master, $x, $y, $iconSize, $iconSize)
    $g.Dispose()
    return $bmp
}

function Get-PngBytes([System.Drawing.Bitmap]$bmp) {
    $ms = New-Object System.IO.MemoryStream
    $bmp.Save($ms, [System.Drawing.Imaging.ImageFormat]::Png)
    return $ms.ToArray()
}

function Save-Ico([object[]]$images, [string]$path) {
    $ms = New-Object System.IO.MemoryStream
    $bw = New-Object System.IO.BinaryWriter $ms
    $bw.Write([uint16]0)
    $bw.Write([uint16]1)
    $bw.Write([uint16]$images.Count)
    $offset = 6 + 16 * $images.Count
    foreach ($img in $images) {
        $dim = if ($img.Size -ge 256) { 0 } else { $img.Size }
        $bw.Write([byte]$dim)
        $bw.Write([byte]$dim)
        $bw.Write([byte]0)
        $bw.Write([byte]0)
        $bw.Write([uint16]1)
        $bw.Write([uint16]32)
        $bw.Write([uint32]$img.Bytes.Length)
        $bw.Write([uint32]$offset)
        $offset += $img.Bytes.Length
    }
    foreach ($img in $images) { $bw.Write([byte[]]$img.Bytes) }
    $bw.Flush()
    [System.IO.File]::WriteAllBytes($path, $ms.ToArray())
}

$master = New-MasterIcon 256

$icoImages = foreach ($size in 16, 32, 48, 256) {
    $bmp = New-MasterIcon $size
    [pscustomobject]@{ Size = $size; Bytes = (Get-PngBytes $bmp) }
    $bmp.Dispose()
}
Save-Ico $icoImages (Join-Path $appAssets "icon.ico")
[System.IO.File]::WriteAllBytes((Join-Path $appAssets "icon.png"), (Get-PngBytes $master))

$transparent = [System.Drawing.Color]::Transparent
$dark = Get-Color 255 23 25 30
$storeImages = @(
    @{ File = "StoreLogo.png"; W = 50; H = 50; Icon = 40; Bg = $transparent },
    @{ File = "Square44x44Logo.png"; W = 44; H = 44; Icon = 36; Bg = $transparent },
    @{ File = "Square150x150Logo.png"; W = 150; H = 150; Icon = 124; Bg = $transparent },
    @{ File = "Wide310x150Logo.png"; W = 310; H = 150; Icon = 124; Bg = $transparent },
    @{ File = "SplashScreen.png"; W = 620; H = 300; Icon = 180; Bg = $dark }
)
foreach ($item in $storeImages) {
    $canvas = New-Canvas $item.W $item.H $master $item.Icon $item.Bg
    $canvas.Save((Join-Path $storeAssets $item.File), [System.Drawing.Imaging.ImageFormat]::Png)
    $canvas.Dispose()
}

$master.Dispose()
Write-Host "Icons written to $appAssets and $storeAssets"
