# Build a per-user MSI with Windows Installer and makecab, without an installer SDK.
$ErrorActionPreference='Stop'
Set-Location $PSScriptRoot
$target=if ($env:CARGO_TARGET_DIR){$env:CARGO_TARGET_DIR}else{"$PSScriptRoot\target"}
$exe=Get-Item (Join-Path $target 'release\starisle.exe')
$version=(cargo metadata --no-deps --format-version 1 | ConvertFrom-Json).packages[0].version
if (!$version){throw 'Missing version'}
$id=([guid]::New(([Security.Cryptography.MD5]::HashData([Text.Encoding]::UTF8.GetBytes("StarIsle.Focus.$version.x64"))))).ToString('B').ToUpper()
$out=New-Item -Force -ItemType Directory dist
$msi=Join-Path $out.FullName "StarIsle-$version-x64.msi"
Copy-Item -LiteralPath $exe.FullName -Destination $out.FullName -Force
$cab=Join-Path $out.FullName "app.cab"
Push-Location $exe.DirectoryName
try { makecab.exe /D CompressionType=MSZIP starisle.exe $cab
if ($LASTEXITCODE) { throw "makecab failed" } } finally { Pop-Location }
function Invoke-MsiMethod($obj,$name,[object[]]$values=@()){
 $obj.GetType().InvokeMember($name,'InvokeMethod',$null,$obj,$values)
}
function Set-MsiProperty($obj,$name,[object[]]$values){
 $obj.GetType().InvokeMember($name,'SetProperty',$null,$obj,$values)
}
function Invoke-Query($query,$record=$null){
 $view=Invoke-MsiMethod $db OpenView @($query)
 if($null -eq $record){ Invoke-MsiMethod $view Execute }else{Invoke-MsiMethod $view Execute @($record)}
 Invoke-MsiMethod $view Close
}
function Add-Schema($table,$schema,$pk){
 $fields=$schema -split ','
 $script:cols[$table]=($fields | ForEach-Object {'`'+($_.Trim() -split ' ')[0]+'`'}) -join ','
 $fields=$fields | ForEach-Object { $_.Trim() -replace '^(\w+) ', '`$1` ' }
 $key=(($pk -split ',')|ForEach-Object{'`'+$_+'`'}) -join ','
 Invoke-Query ('CREATE TABLE `'+$table+'` ('+($fields -join ',')+' PRIMARY KEY '+$key+')')
}
function Add-Row($table,$row){
 $vals=($row.Split('|')|ForEach-Object {if($_ -eq ''){'NULL'}elseif($_ -match '^-?\d+$' -and $table -ne 'Property'){$_}else{"'$_'"}}) -join ','
 $sql='INSERT INTO `'+$table+'` ('+$cols[$table]+') VALUES ('+$vals+')'
 try{Invoke-Query $sql}catch{throw "$sql $_"}
}
$cols=@{}
$wi=New-Object -ComObject WindowsInstaller.Installer
$db=Invoke-MsiMethod $wi OpenDatabase @([string]$msi,3)
$summary=$db.GetType().InvokeMember("SummaryInformation","GetProperty",$null,$db,@(12))
foreach($pair in @(@(2,'Installation Database'),@(3,'StarIsle'),@(4,'StarIsle'),@(7,'x64;1033'),@(9,[guid]::NewGuid().ToString('B').ToUpper()),@(14,500),@(15,10),@(18,'StarIsle'))){
 Set-MsiProperty $summary Property $pair
}
Invoke-MsiMethod $summary Persist
Add-Schema Property 'Property CHAR(72) NOT NULL,Value CHAR(0) NOT NULL LOCALIZABLE' Property
foreach($row in @("ProductCode|$id",'UpgradeCode|{68B8B13A-C016-40A7-87B4-CBABBA8025AE}','ProductLanguage|1033',"ProductVersion|$version",'SecureCustomProperties|OLDER;NEWER','Manufacturer|StarIsle','ProductName|StarIsle Focus','ARPNOMODIFY|1','ARPURLINFOABOUT|https://github.com/mcBill1/StarIsle-Focus')){
 Add-Row Property $row
}
Add-Schema Directory 'Directory CHAR(72) NOT NULL,Directory_Parent CHAR(72),DefaultDir CHAR(255) NOT NULL LOCALIZABLE' Directory
foreach($row in @('TARGETDIR||SourceDir','LocalAppDataFolder|TARGETDIR|.','APPDIR|LocalAppDataFolder|StarIsle','ProgramMenuFolder|TARGETDIR|.')){Add-Row Directory $row}
Add-Schema Component 'Component CHAR(72) NOT NULL,ComponentId CHAR(38),Directory_ CHAR(72) NOT NULL,Attributes SHORT NOT NULL,Condition CHAR(255),KeyPath CHAR(72)' Component
Add-Row Component 'App|{C205795A-DD7F-4CB3-B645-404D12285A00}|APPDIR|260||Installed'
Add-Schema Registry 'Registry CHAR(72) NOT NULL,Root SHORT NOT NULL,Key CHAR(255) NOT NULL LOCALIZABLE,Name CHAR(255) LOCALIZABLE,Value CHAR(0) LOCALIZABLE,Component_ CHAR(72) NOT NULL' Registry
Add-Row Registry 'Installed|1|Software\StarIsle|InstalledPath|[APPDIR]|App'
Add-Schema Feature 'Feature CHAR(38) NOT NULL,Feature_Parent CHAR(38),Title CHAR(64) LOCALIZABLE,Description CHAR(255) LOCALIZABLE,Display SHORT,Level SHORT NOT NULL,Directory_ CHAR(72),Attributes SHORT NOT NULL' Feature
Add-Row Feature 'Core||StarIsle||1|1|APPDIR|0'
Add-Schema FeatureComponents 'Feature_ CHAR(38) NOT NULL,Component_ CHAR(72) NOT NULL' 'Feature_,Component_'
Add-Row FeatureComponents 'Core|App'
Add-Schema File 'File CHAR(72) NOT NULL,Component_ CHAR(72) NOT NULL,FileName CHAR(255) NOT NULL LOCALIZABLE,FileSize LONG NOT NULL,Version CHAR(72),Language CHAR(20),Attributes SHORT,Sequence SHORT NOT NULL' File
Add-Row File "starisle.exe|App|starisle.exe|$($exe.Length)|||512|1"
Add-Schema Media 'DiskId SHORT NOT NULL,LastSequence SHORT NOT NULL,DiskPrompt CHAR(64) LOCALIZABLE,Cabinet CHAR(255),VolumeLabel CHAR(32),Source CHAR(72)' DiskId
Add-Row Media '1|1||#app.cab||'
Add-Schema Shortcut 'Shortcut CHAR(72) NOT NULL,Directory_ CHAR(72) NOT NULL,Name CHAR(128) NOT NULL LOCALIZABLE,Component_ CHAR(72) NOT NULL,Target CHAR(72) NOT NULL,Arguments CHAR(255),Description CHAR(255) LOCALIZABLE,Hotkey SHORT,Icon_ CHAR(72),IconIndex SHORT,ShowCmd SHORT,WkDir CHAR(72)' Shortcut
Add-Row Shortcut 'Start|ProgramMenuFolder|StarIsle|App|[#starisle.exe]||StarIsle Focus||||1|APPDIR'
Add-Schema Upgrade 'UpgradeCode CHAR(38) NOT NULL,VersionMin CHAR(20),VersionMax CHAR(20),Language CHAR(255),Attributes SHORT NOT NULL,Remove CHAR(255),ActionProperty CHAR(72) NOT NULL' 'UpgradeCode,VersionMin,VersionMax,Language,Attributes'
Add-Row Upgrade "{68B8B13A-C016-40A7-87B4-CBABBA8025AE}||$version||1||OLDER"
Add-Row Upgrade "{68B8B13A-C016-40A7-87B4-CBABBA8025AE}|$version|||2||NEWER"
Add-Schema LaunchCondition 'Condition CHAR(255) NOT NULL,Description CHAR(255) NOT NULL LOCALIZABLE' Condition
Add-Row LaunchCondition 'Installed OR NOT NEWER|A newer StarIsle version is already installed.'
Add-Schema InstallExecuteSequence 'Action CHAR(72) NOT NULL,Condition CHAR(255),Sequence SHORT' Action
$sequence=100
foreach($step in ('FindRelatedProducts LaunchConditions CostInitialize FileCost CostFinalize InstallValidate RemoveExistingProducts InstallInitialize ProcessComponents UnpublishFeatures RemoveRegistryValues RemoveShortcuts RemoveFiles InstallFiles CreateShortcuts WriteRegistryValues RegisterUser RegisterProduct PublishFeatures PublishProduct InstallFinalize' -split ' ')){
 $condition=if($step -eq 'RemoveExistingProducts'){'OLDER'}else{''}
 Add-Row InstallExecuteSequence "$step|$condition|$sequence"
 $sequence+=100
}
Add-Schema AdminExecuteSequence 'Action CHAR(72) NOT NULL,Condition CHAR(255),Sequence SHORT' Action
$sequence=100
foreach($step in ('CostInitialize FileCost CostFinalize InstallValidate InstallInitialize InstallAdminPackage InstallFiles InstallFinalize' -split ' ')){
 Add-Row AdminExecuteSequence "$step||$sequence"
 $sequence+=100
}
$record=Invoke-MsiMethod $wi CreateRecord @(1)
Invoke-MsiMethod $record SetStream @(1,[string]$cab)
Invoke-Query 'INSERT INTO `_Streams` (`Name`,`Data`) VALUES (''app.cab'',?)' $record
Invoke-MsiMethod $db Commit
Write-Output $msi

