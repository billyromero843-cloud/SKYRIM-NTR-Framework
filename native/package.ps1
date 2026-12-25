param([string]$Name = ('NTRFramework-'+(Get-Content "$PSScriptRoot/version.h").Split('"')[1]))
$ErrorActionPreference = 'Stop'
if ($Name -notmatch '^[a-zA-Z0-9_.-]+$') { throw 'Invalid release name' }
$root = Split-Path $PSScriptRoot
$out = Join-Path $root "release/$Name"
$zip = "$out.zip"
if ((Test-Path $out) -or (Test-Path $zip)) { throw "Choose another -Name: $Name already exists" }
$scripts = Join-Path $root 'target/native-msvc/papyrus-current'
$dll = Join-Path $root 'target/native-msvc/NTRFramework.dll'
$esp = Join-Path $root 'NTRFramework.esp'
$build=Get-Content -Raw "$scripts/build.json" | ConvertFrom-Json
foreach($p in $esp,"$PSScriptRoot/papyrus/NTRTravelBridge.psc","$PSScriptRoot/papyrus/NTRSexLabBridge.psc","$scripts/NTRSexLabBridge.pex","$scripts/NTRTravelBridge.pex","$PSScriptRoot/papyrus/NTRCombatBridge.psc","$scripts/NTRCombatBridge.pex"){
    $key=Split-Path $p -Leaf
    if ((Get-FileHash $p).Hash -ne $build.$key){throw "Rebuild Papyrus before packaging: $key"}
}
foreach ($dir in @('SKSE/Plugins/NTRFramework','SKSE/Plugins/NTRFrameworkPacks','Magelight/NTRFramework','Scripts')) {
    New-Item -ItemType Directory -Path "$out/$dir" -Force | Out-Null
}
Copy-Item $dll "$out/SKSE/Plugins"
Copy-Item $esp $out
Copy-Item "$scripts/NTRSexLabBridge.pex","$scripts/NTRTravelBridge.pex","$scripts/NTRCombatBridge.pex" "$out/Scripts"
Copy-Item "$root/resources/actor-circle.json" "$out/SKSE/Plugins/NTRFramework"
Copy-Item "$root/docs/author/samples" "$out/SKSE/Plugins/NTRFramework/Verification" -Recurse
Copy-Item "$root/packs/ntr.relationships" "$out/SKSE/Plugins/NTRFrameworkPacks" -Recurse
Copy-Item "$root/Magelight/NTRFramework/*.html","$root/Magelight/NTRFramework/*.js" "$out/Magelight/NTRFramework"
Add-Type -AssemblyName System.IO.Compression.FileSystem
[IO.Compression.ZipFile]::CreateFromDirectory($out,$zip)
Get-FileHash $zip
