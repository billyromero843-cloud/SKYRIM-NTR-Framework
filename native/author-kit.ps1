param([string]$Version=(Get-Content "$PSScriptRoot/version.h").Split('"')[1])
$ErrorActionPreference='Stop'
Push-Location (Split-Path $PSScriptRoot)
try {
    if($Version -notmatch '^[0-9a-z.-]+$'){throw 'Invalid version'}
    $kit="release/NTRFramework-Authors-$Version"
    $story="release/Letters-from-Whiterun-$Version"
    foreach($out in $kit,$story){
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
    Copy-Item 'crates/framework-api/src' "$kit/rust-api" -Recurse
    Copy-Item $exe $kit
    Copy-Item stories "$kit/stories" -Recurse
    $target="$story/SKSE/Plugins/NTRFrameworkPacks"
    New-Item -ItemType Directory $target -Force | Out-Null
    Copy-Item stories/demo.letters $target -Recurse
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    foreach($out in $kit,$story){
        [IO.Compression.ZipFile]::CreateFromDirectory((Resolve-Path $out).Path,"$((Resolve-Path $out).Path).zip")
        Get-FileHash "$out.zip"
    }
} finally {Pop-Location}
