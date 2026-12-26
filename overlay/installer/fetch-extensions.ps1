param(
    [Parameter(Mandatory)] [string] $Version,
    [Parameter(Mandatory)] [string] $Destination
)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'

$dir = Join-Path $Destination "$Version\windows_amd64"
New-Item -ItemType Directory -Force $dir | Out-Null

foreach ($name in 'icu', 'json') {
    $file = Join-Path $dir "$name.duckdb_extension"
    if (Test-Path $file) { continue }
    $gz = "$file.gz"
    Invoke-WebRequest -UseBasicParsing "https://extensions.duckdb.org/$Version/windows_amd64/$name.duckdb_extension.gz" -OutFile $gz
    $source = [IO.File]::OpenRead($gz)
    $unzip = New-Object IO.Compression.GZipStream($source, [IO.Compression.CompressionMode]::Decompress)
    $target = [IO.File]::Create("$file.part")
    try { $unzip.CopyTo($target) } finally { $target.Dispose(); $unzip.Dispose(); $source.Dispose() }
    Move-Item "$file.part" $file
    Remove-Item $gz
}
Write-Output "DuckDB $Version extensions in $dir"
