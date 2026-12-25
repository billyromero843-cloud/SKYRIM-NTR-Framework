param([switch]$Build)
$ErrorActionPreference='Stop'
function Check([string]$step) { if ($LASTEXITCODE -ne 0) { throw "$step failed: $LASTEXITCODE" } }
Push-Location (Split-Path $PSScriptRoot)
try {
    $name='NTRFramework-'+(Get-Content "$PSScriptRoot/version.h").Split('"')[1]
    if ($Build) {
        $vs="${env:ProgramFiles(x86)}\Microsoft Visual Studio\18\BuildTools\Common7\Tools\VsDevCmd.bat"
        if (-not (Test-Path $vs)) {throw 'MSVC 18 Build Tools required'}
        # Some localized MSVC /showIncludes outputs are not parsed by Ninja.
        # All three translation units use the shared diagnostics header.
        Get-ChildItem "$PSScriptRoot/src/*.cpp" | ForEach-Object { $_.LastWriteTime=Get-Date }
        cmd /c "call `"$vs`" -arch=x64 -no_logo && cmake --build target/native-msvc --target NTRFramework --parallel 8"
        Check 'DLL'
        python -c "import pathlib; assert b'$name'.replace(b'Framework-',b'Framework ') in pathlib.Path('target/native-msvc/NTRFramework.dll').read_bytes()"
        Check 'DLL version'
        & "$PSScriptRoot/package.ps1"
        python -c "import pathlib,zipfile;z=zipfile.ZipFile('release/$name.zip');assert z.testzip() is None;d=z.read('SKSE/Plugins/NTRFramework.dll');assert d==pathlib.Path('target/native-msvc/NTRFramework.dll').read_bytes() and b'$name'.replace(b'Framework-',b'Framework ') in d; print('Verified ZIP:',len(z.namelist()),'files')"
        Check 'ZIP'
    }
    if ($Build -or (!$env:NTR_VERIFY_PACKAGE -and (Test-Path "release/$name"))) {
        $env:NTR_VERIFY_PACKAGE=(Resolve-Path "release/$name").Path
    }
    if ($env:NTR_VERIFY_PACKAGE) { Write-Host "Package sandbox: $env:NTR_VERIFY_PACKAGE" }
    else { Write-Host 'SKIP package sandbox: no local release directory' }
    $env:Path="D:\MSYS64\ucrt64\bin;$env:Path"
    cargo fmt --all -- --check
    Check 'fmt'
    cargo clippy --workspace --offline --locked --all-targets -- -D warnings
    Check 'clippy'
    cargo test --workspace --offline --locked --quiet -- --skip hundred_days_with_64_actors_and_daily_responses
    Check 'Rust'
    if(Test-Path target/replay-39-alpha4.json){
        $env:NTR_REPLAY_JSON=(Resolve-Path target/replay-39-alpha4.json).Path
        Write-Host 'Save39: offline replay'
        cargo test --offline --locked -p framework-core visitor_walks_before_dialogue_and_leaves_before_cleanup --quiet
        Check 'replay'
    } else { Write-Host 'SKIP Save39: local replay fixture missing' }
    node --test tests/*.test.cjs
    Check 'Node'
    $fixture="target/editor-$([guid]::NewGuid())"
    New-Item -ItemType Directory $fixture | Out-Null
    try {
        foreach($project in 'meeting','resident','drill','crossroads','payday','rally','ferry-finished'){
            $source=if($project -eq 'ferry-finished'){'Editor-Tutorial/projects'}else{'tools/quest-editor'}
            node native/export-project.cjs "$source/$project.quest.json" "$fixture/$project.zip"
            Check 'Editor ZIP'
            python -m zipfile -e "$fixture/$project.zip" $fixture
            Check 'Editor extraction'
        }
        $env:NTR_EDITOR_FIXTURE=(Resolve-Path "$fixture/SKSE/Plugins/NTRFrameworkPacks").Path
        cargo test --offline --locked -p framework-core --lib editor_export_ --quiet -- --ignored
        Check 'Editor scene routes'
    } finally {
        Remove-Item Env:NTR_EDITOR_FIXTURE -ErrorAction SilentlyContinue
        Remove-Item $fixture -Recurse -Force
    }
    foreach($test in 'entrance','route_progress','snapshot'){
        g++ -std=c++23 "native/tests/$test.cpp" -o "target/$test.exe"
        Check $test
        & "target/$test.exe"
        Check $test
    }
    g++ -std=c++23 native/tests/diagnostics.cpp -o target/diagnostics.exe
    Check 'diagnostics build'
    & 'target/diagnostics.exe' "target/logging-$([guid]::NewGuid()).jsonl" --gating
    Check 'logging gate'
    git -c core.safecrlf=false diff --check
    Check 'diff'
} finally { Pop-Location }
