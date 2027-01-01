$ErrorActionPreference='Stop'
Set-Location $PSScriptRoot
$folder=if($env:CARGO_TARGET_DIR){$env:CARGO_TARGET_DIR}else{"$PSScriptRoot\target"}
$exe=(Get-Item (Join-Path $folder 'release\starisle.exe')).FullName
$compiler=@(
    (Get-Command ISCC.exe -ErrorAction SilentlyContinue).Source
    "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe"
    "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe"
    "$env:ProgramFiles\Inno Setup 6\ISCC.exe"
) | Where-Object {$_ -and (Test-Path -LiteralPath $_)} | Select-Object -First 1
if(!$compiler){throw "Inno Setup 6 not found"}
& $compiler "/DProgram=$exe" "$PSScriptRoot\setup.iss"
if($LASTEXITCODE){throw "ISCC failed with $LASTEXITCODE"}

