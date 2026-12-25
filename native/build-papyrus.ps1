param([Parameter(Mandatory)][string]$Compiler,[Parameter(Mandatory)][string]$Sources,[string]$Extra)
$ErrorActionPreference='Stop'
$out=Join-Path $PSScriptRoot '../target/native-msvc/papyrus-current'
New-Item -ItemType Directory -Force $out | Out-Null
$out=(Resolve-Path $out).Path
$flags=Join-Path $Sources 'TESV_Papyrus_Flags.flg'
$hashes=@{}
foreach($name in 'NTRSexLabBridge','NTRTravelBridge','NTRCombatBridge'){
    $src="$PSScriptRoot/papyrus/$name.psc"
    $hashes["$name.psc"]=(Get-FileHash $src).Hash
    & $Compiler $src "-i=$PSScriptRoot\papyrus;$Sources\Source;$Sources;$Extra" "-o=$out" "-f=$flags"
    if ($LASTEXITCODE) {throw "Papyrus compilation failed: $name"}
    $hashes["$name.pex"]=(Get-FileHash "$out/$name.pex").Hash
}
$hashes['NTRFramework.esp']=(Get-FileHash "$PSScriptRoot/../NTRFramework.esp").Hash
$hashes | ConvertTo-Json | Set-Content "$out/build.json"
