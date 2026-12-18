param(
    [Parameter(Mandatory = $true)][string]$Tag,
    [Parameter(Mandatory = $true)][string]$Target,
    [Parameter(Mandatory = $true)][string]$BinName
)

$ErrorActionPreference = "Stop"

$name = "nsp-unpacker-$Tag-$Target"
$dest = "dist/$name"

if (Test-Path $dest) {
    Remove-Item -Recurse -Force $dest
}

New-Item -ItemType Directory -Force -Path "$dest/licenses" | Out-Null
Copy-Item "target/release/$BinName" "$dest/"
Copy-Item "LICENSE" "$dest/"
Copy-Item "licenses/*" "$dest/licenses/"
Compress-Archive -Force -Path $dest -DestinationPath "dist/$name.zip"
