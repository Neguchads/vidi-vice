param(
    [string]$SetupExe = (Join-Path $PSScriptRoot '..\..\LARP-SpotifyRadio\release\SpotifyRadioSetup.exe'),
    [string]$ExpectedHashFile = ($SetupExe + '.sha256'),
    [string]$OutputDirectory = (Join-Path $PSScriptRoot '..\target\spotify-radio-v2.0.1-ready')
)

$ErrorActionPreference = 'Stop'
$SetupExe = (Resolve-Path -LiteralPath $SetupExe).Path
$ExpectedHashFile = (Resolve-Path -LiteralPath $ExpectedHashFile).Path
$actual = (Get-FileHash -LiteralPath $SetupExe -Algorithm SHA256).Hash.ToLowerInvariant()
$expected = ((Get-Content -LiteralPath $ExpectedHashFile -Raw).Trim() -split '\s+')[0].ToLowerInvariant()
if ($actual -ne $expected) { throw "Spotify Radio setup hash mismatch: $actual" }

$outputInput = if ([IO.Path]::IsPathRooted($OutputDirectory)) { $OutputDirectory } else { Join-Path $PSScriptRoot $OutputDirectory }
$output = [IO.Path]::GetFullPath($outputInput)
$projectRoot = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
if (!$output.StartsWith($projectRoot + [IO.Path]::DirectorySeparatorChar, [StringComparison]::OrdinalIgnoreCase)) {
    throw 'OutputDirectory must stay inside this project.'
}
if (Test-Path -LiteralPath $output) { throw "Output already exists; inspect it before replacing: $output" }

$assembly = [Reflection.Assembly]::LoadFrom($SetupExe)
$payload = $assembly.GetManifestResourceStream('SpotifyRadio.Payload')
if (!$payload) { throw 'The verified setup has no SpotifyRadio.Payload resource.' }
Add-Type -AssemblyName System.IO.Compression
$archive = [IO.Compression.ZipArchive]::new($payload, [IO.Compression.ZipArchiveMode]::Read, $false)

$files = @{
    'engine/mods/SpotifyRadioVise.asi' = 'SpotifyRadioVise.asi'
    'engine/mods/SpotifySpatialAudio.exe' = 'SpotifySpatialAudio.exe'
    'engine/mods/SpotifyRadioMetadata.exe' = 'SpotifyRadioMetadata.exe'
    'engine/mods/SpotifyRadio.ini' = 'SpotifyRadio.ini'
    'engine/assets/SpotifyRadio.rgb' = 'assets/SpotifyRadio.rgb'
    'engine/assets/YTMusicRadio.rgb' = 'assets/YTMusicRadio.rgb'
    'engine/assets/LocalMusicRadio.rgb' = 'assets/LocalMusicRadio.rgb'
    'engine/CREDITS.md' = 'CREDITS.md'
    'engine/LICENSE' = 'LICENSE'
    'VISE-LICENSE.txt' = 'VISE-LICENSE.txt'
}
New-Item -ItemType Directory -Path $output | Out-Null
foreach ($source in $files.Keys) {
    $entry = $archive.GetEntry($source)
    if (!$entry) { throw "Required release component is missing: $source" }
    $relative = $files[$source]
    $destination = Join-Path $output $relative
    $parent = Split-Path -Parent $destination
    if (!(Test-Path -LiteralPath $parent)) { New-Item -ItemType Directory -Path $parent | Out-Null }
    $input = $entry.Open()
    $file = [IO.File]::Open($destination, [IO.FileMode]::CreateNew, [IO.FileAccess]::Write, [IO.FileShare]::None)
    try { $input.CopyTo($file) } finally { $file.Dispose(); $input.Dispose() }
}
$archive.Dispose()
$payload.Dispose()

@'
Spotify Radio v2.0.1 — prepared for Vidi Vice

This folder is a local staging payload. It has not been installed into a runner or game folder.
The Vidi Vice host loads SpotifyRadioVise.asi from mods\worldsmith\spotify-radio and provides
the narrow VISE 1.1 callbacks used by that adapter; VISE and ViceHook are not bundled.

SpotifyRadio.ini defaults to Spotify desktop. SpotifySpatialAudio.exe and
SpotifyRadioMetadata.exe must stay beside the adapter. The assets folder is retained for the
later game-resource installation step. Do not copy these assets into a game archive by hand.

Source: LARP-SpotifyRadio release v2.0.1. Keep CREDITS.md, LICENSE, and VISE-LICENSE.txt with
any redistributed copy. See the project install guide before installing this payload.
'@ | Set-Content -LiteralPath (Join-Path $output 'README.txt') -Encoding UTF8

Get-ChildItem -LiteralPath $output -File -Recurse |
    ForEach-Object { '{0}  {1}' -f (Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash.ToLowerInvariant(), $_.FullName.Substring($output.Length + 1) } |
    Set-Content -LiteralPath (Join-Path $output 'SHA256SUMS.txt') -Encoding ASCII

Write-Output "Prepared verified Spotify Radio payload: $output"
