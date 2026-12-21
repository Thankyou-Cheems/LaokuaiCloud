param([Parameter(Mandatory)][string]$File)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Drawing
$images=@{}
foreach($size in 16,24,32,48,64,128,256){
    $bitmap=[Drawing.Bitmap]::new($size,$size)
    $g=[Drawing.Graphics]::FromImage($bitmap)
    $yellow=[Drawing.SolidBrush]::new([Drawing.Color]::FromArgb(255,204,3))
    $dark=[Drawing.SolidBrush]::new([Drawing.Color]::FromArgb(32,39,31))
    $stream=[IO.MemoryStream]::new()
    try {
        $g.SmoothingMode=[Drawing.Drawing2D.SmoothingMode]::AntiAlias
        $g.ScaleTransform($size/48.0,$size/48.0)
        $polygon=[Drawing.Point[]]@([Drawing.Point]::new(1,1),[Drawing.Point]::new(47,1),[Drawing.Point]::new(47,36),[Drawing.Point]::new(36,47),[Drawing.Point]::new(1,47))
        $g.FillPolygon($yellow,$polygon)
        $heights=10,22,32,16,8
        for($i=0;$i -lt 5;$i++){$h=$heights[$i];$g.FillRectangle($dark,[int](8+7*$i),[int](24-$h/2),4,[int]$h)}
        $bitmap.Save($stream,[Drawing.Imaging.ImageFormat]::Png)
        $images[$size]=$stream.ToArray()
    } finally {
        $stream.Dispose();$dark.Dispose();$yellow.Dispose();$g.Dispose();$bitmap.Dispose()
    }
}
$writer=[IO.BinaryWriter]::new([IO.File]::Create($File))
try {
    $writer.Write([uint16]0);$writer.Write([uint16]1);$writer.Write([uint16]$images.Count)
    $offset=6+16*$images.Count
    foreach($size in ($images.Keys|Sort-Object)){
        $writer.Write([byte]($size%256));$writer.Write([byte]($size%256))
        $writer.Write([uint16]0);$writer.Write([uint16]1);$writer.Write([uint16]32)
        $writer.Write([int]$images[$size].Length);$writer.Write([int]$offset)
        $offset+=$images[$size].Length
    }
    foreach($size in ($images.Keys|Sort-Object)){$writer.Write([byte[]]$images[$size])}
}finally{$writer.Dispose()}
