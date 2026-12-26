param([string]$Version=(Get-Content "$PSScriptRoot/version.h").Split('"')[1])
$ErrorActionPreference='Stop'
Push-Location (Split-Path $PSScriptRoot)
try {
    if($Version -notmatch '^[0-9a-z.-]+$'){throw 'Invalid version'}
    $kit="release/NTRFramework-Authors-$Version"
    $story="release/Letters-from-Whiterun-$Version"
    $beacon="release/Two-Lights-$Version"
    $inn="release/Inn-Night-$Version"
    $meeting="release/Visitor-at-the-Door-$Version"
    $resident="release/Keeper-of-the-Old-Bridge-$Version"
    $drill="release/Three-at-Practice-$Version"
    $crossroads="release/Crossroads-$Version"
    $payday="release/Night-Wages-$Version"
    $rally="release/Rally-at-the-Pass-$Version"
    $ferry="release/Ferry-Message-$Version"
    $collection="release/NTRFramework-Quests-$Version"
    $examples=@($story,$beacon,$inn,$meeting,$resident,$drill,$crossroads,$payday,$rally,$ferry)
    foreach($out in @($kit,$collection)+$examples){
        if((Test-Path $out) -or (Test-Path "$out.zip")){throw "Already exists: $out"}
    }
    cargo +stable-x86_64-pc-windows-msvc build --locked --offline --release --example packcheck -p framework-core --target x86_64-pc-windows-msvc
    if($LASTEXITCODE){throw 'packcheck build failed'}
    $exe='target/x86_64-pc-windows-msvc/release/examples/packcheck.exe'
    foreach($dir in 'docs/author/samples','stories','packs'){
        & $exe $dir --json
        if($LASTEXITCODE){throw "Validation failed: $dir"}
    }
    Copy-Item 'docs/author' $kit -Recurse
    Copy-Item LICENSE $kit
    Copy-Item 'crates/framework-api/src' "$kit/rust-api" -Recurse
    Copy-Item $exe $kit
    Copy-Item stories "$kit/stories" -Recurse
    Copy-Item packs/ntr.inn.night "$kit/stories" -Recurse
    Copy-Item tools/quest-editor "$kit/quest-editor" -Recurse
    $target="$story/SKSE/Plugins/NTRFrameworkPacks"
    New-Item -ItemType Directory $target -Force | Out-Null
    Copy-Item stories/demo.letters $target -Recurse
    $target="$beacon/SKSE/Plugins/NTRFrameworkPacks"
    New-Item -ItemType Directory $target -Force | Out-Null
    Copy-Item stories/demo.beacon $target -Recurse
    $target="$inn/SKSE/Plugins/NTRFrameworkPacks"
    New-Item -ItemType Directory $target -Force | Out-Null
    Copy-Item packs/ntr.inn.night $target -Recurse
    foreach($dir in "$kit/stories",$target){
        & $exe $dir --json
        if($LASTEXITCODE){throw "Validation failed: $dir"}
    }
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $projects=@{meeting=$meeting;resident=$resident;drill=$drill;crossroads=$crossroads;payday=$payday;rally=$rally;'ferry-finished'=$ferry}
    foreach($project in $projects.GetEnumerator()){
        $out=$project.Value
        $source=if($out -eq $ferry){'Editor-Tutorial/projects'}else{"$kit/quest-editor"}
        node native/export-project.cjs "$source/$($project.Key).quest.json" "$out.zip"
        if($LASTEXITCODE){throw 'Editor export failed'}
        [IO.Compression.ZipFile]::ExtractToDirectory("$PWD/$out.zip","$PWD/$out")
        & $exe "$out/SKSE/Plugins/NTRFrameworkPacks" --json
        if($LASTEXITCODE){throw 'Editor sample validation failed'}
        Get-FileHash "$out.zip"
    }
    # Only collect the ten exports above. Never scan release/ for other ZIPs.
    $target="$collection/SKSE/Plugins/NTRFrameworkPacks"
    New-Item -ItemType Directory $target -Force | Out-Null
    foreach($example in $examples){
        $dirs=@(Get-ChildItem "$example/SKSE/Plugins/NTRFrameworkPacks" -Directory)
        if($dirs.Count -ne 1){throw "Expected one quest in $example"}
        $dir=$dirs[0]
        $manifest=Get-Content -Raw -Encoding UTF8 "$($dir.FullName)/manifest.json" | ConvertFrom-Json
        if($manifest.id -cne $dir.Name -or (Test-Path "$target/$($dir.Name)")){
            throw "Mismatched or duplicate quest ID: $($dir.Name)"
        }
        Copy-Item -LiteralPath $dir.FullName -Destination $target -Recurse
    }
    $result=& $exe $target --json
    if($LASTEXITCODE){throw "Quest collection validation failed: $result"}
    $report=$result | ConvertFrom-Json
    if(!$report.ok -or $report.packs.Count -ne $examples.Count -or $report.diagnostics.Count){
        throw "Incomplete quest collection or diagnostics: $result"
    }
    Copy-Item 'docs/quest-examples.txt' "$collection/introduce.txt"
    foreach($out in $kit,$story,$beacon,$inn,$collection){
        [IO.Compression.ZipFile]::CreateFromDirectory((Resolve-Path $out).Path,"$((Resolve-Path $out).Path).zip")
        Get-FileHash "$out.zip"
    }
} finally {Pop-Location}
