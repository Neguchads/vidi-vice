# worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later); see NOTICE.md.
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location -LiteralPath $root

$required = @(
    'docs\PROJECT_SYSTEM.md', 'docs\BRANCH_AND_PR.md', 'docs\INDEX.md', 'specs\INDEX.md', 'specs\TEMPLATE.md',
    'specs\SPEC-001-menu-input.md', 'specs\SPEC-002-player-world.md',
    'specs\SPEC-003-character-people.md', 'specs\SPEC-004-vehicles.md',
    'specs\SPEC-005-extension-spotify.md', 'specs\SPEC-006-build-install.md'
)
foreach ($path in $required) {
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { throw "Required project-system file missing: $path" }
}

$index = Get-Content -LiteralPath 'specs\INDEX.md' -Raw
$indexedSpecs = [regex]::Matches($index, '\]\((SPEC-\d{3}-[a-z0-9-]+\.md)\)') |
    ForEach-Object { $_.Groups[1].Value }
$specFiles = Get-ChildItem -LiteralPath 'specs' -File -Filter 'SPEC-*.md' | Sort-Object Name
if ($indexedSpecs.Count -ne $specFiles.Count) {
    throw "Spec index links $($indexedSpecs.Count) specs but directory has $($specFiles.Count)."
}
if (($indexedSpecs | Sort-Object -Unique).Count -ne $indexedSpecs.Count) { throw 'Duplicate spec links in specs/INDEX.md.' }

$ids = @()
$criterionIds = @()
foreach ($file in $specFiles) {
    if ($file.Name -notin $indexedSpecs) { throw "Spec is not linked from index: $($file.Name)" }
    $content = Get-Content -LiteralPath $file.FullName -Raw
    foreach ($heading in @('## Metadata', '## Goal', '## Scope and non-goals', '## Acceptance criteria', '## Failure and recovery behavior', '## Dependencies and references')) {
        if ($content -notmatch [regex]::Escape($heading)) { throw "$($file.Name) is missing '$heading'." }
    }
    $idMatch = [regex]::Match($content, '(?m)^# (VV-SPEC-\d{3})\b')
    if (-not $idMatch.Success) { throw "$($file.Name) has no canonical VV-SPEC-NNN title." }
    $ids += $idMatch.Groups[1].Value
    if ($index -notmatch [regex]::Escape('`' + $idMatch.Groups[1].Value + '`')) { throw "$($file.Name) ID is not listed in specs/INDEX.md." }
    $criteria = [regex]::Matches($content, '(?m)^### AC-\d{3} — .+$')
    if ($criteria.Count -eq 0) { throw "$($file.Name) has no stable acceptance criterion." }
    foreach ($criterion in $criteria) {
        $criterionIds += [regex]::Match($criterion.Value, 'AC-\d{3}').Value
        $segmentEnd = [regex]::Match($content.Substring($criterion.Index + $criterion.Length), '(?m)^### |^## ')
        $segment = if ($segmentEnd.Success) { $content.Substring($criterion.Index, $criterion.Length + $segmentEnd.Index) } else { $content.Substring($criterion.Index) }
        foreach ($field in @('Given:', 'When:', 'Then:', 'Proof:', 'Status:')) {
            if ($segment -notmatch [regex]::Escape($field)) { throw "$($file.Name) criterion '$($criterion.Value)' is missing $field" }
        }
    }
}
if (($ids | Sort-Object -Unique).Count -ne $ids.Count) { throw 'Duplicate canonical spec IDs.' }
if (($criterionIds | Sort-Object -Unique).Count -ne $criterionIds.Count) { throw 'Duplicate acceptance-criterion IDs.' }

foreach ($path in @('docs\INDEX.md', 'docs\PROJECT_SYSTEM.md', 'docs\BRANCH_AND_PR.md', 'specs\INDEX.md', 'README.md', 'README.pt-BR.md')) {
    $base = Split-Path -Parent $path
    if (-not $base) { $base = '.' }
    $text = Get-Content -LiteralPath $path -Raw
    foreach ($link in [regex]::Matches($text, '\]\(([^)#]+\.md)(?:#[^)]*)?\)')) {
        $target = $link.Groups[1].Value
        if ($target -match '^https?://') { continue }
        if (-not (Test-Path -LiteralPath (Join-Path $base $target) -PathType Leaf)) {
            throw "$path contains a broken Markdown link: $target"
        }
    }
}

$skillDirs = Get-ChildItem -LiteralPath '.agents\skills' -Directory | Sort-Object Name
if ($skillDirs.Count -lt 3) { throw 'Expected project-local skills are missing.' }
foreach ($dir in $skillDirs) {
    $path = Join-Path $dir.FullName 'SKILL.md'
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { throw "Skill entry missing: $path" }
    $content = Get-Content -LiteralPath $path -Raw
    $frontmatter = [regex]::Match($content, '(?s)\A---\r?\n(.*?)\r?\n---')
    if (-not $frontmatter.Success) { throw "$path has invalid/missing YAML frontmatter." }
    $name = [regex]::Match($frontmatter.Groups[1].Value, '(?m)^name:\s*(\S+)')
    $description = [regex]::Match($frontmatter.Groups[1].Value, '(?m)^description:\s*\S')
    if (-not $name.Success -or $name.Groups[1].Value -ne $dir.Name) { throw "$path name must match folder '$($dir.Name)'." }
    if (-not $description.Success) { throw "$path needs a non-empty description." }
    if ($content -notmatch 'AGENTS\.md' -or $content -notmatch 'specs/INDEX\.md|specs/`') { throw "$path must defer to repo rules and specs." }
}

Write-Output "Project system validation passed: $($specFiles.Count) specs, $($ids.Count) spec IDs, $($criterionIds.Count) acceptance IDs, $($skillDirs.Count) skills, checked links."
