param([string]$Program = $(if($env:CARGO_TARGET_DIR){"$env:CARGO_TARGET_DIR\release\starisle.exe"}else{"$PSScriptRoot\target\release\starisle.exe"}))
$ErrorActionPreference='Stop'
if (Get-Process starisle -ErrorAction SilentlyContinue) {throw 'Close StarIsle before the smoke test.'}
Add-Type @'
using System;
using System.Runtime.InteropServices;
public class StarTest {
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowEx(IntPtr w,IntPtr last,string cls,IntPtr name);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern IntPtr SendMessage(IntPtr w,int msg,IntPtr unused,string value);
 public static void SetWindowText(IntPtr w,string value){SendMessage(w,12,IntPtr.Zero,value);}
 [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr w,int show);
 [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr value);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string cls,string title);
 [DllImport("user32.dll")] public static extern IntPtr GetLastActivePopup(IntPtr w);
 [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr w);
 [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr w,int m,int a,int b);
 [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr w,out Rect r);
 [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr w,IntPtr dc,int flags);
 [DllImport("winsqlite3.dll", CallingConvention=CallingConvention.Cdecl)] static extern int sqlite3_open([MarshalAs(UnmanagedType.LPUTF8Str)] string path,out IntPtr db);
 [DllImport("winsqlite3.dll", CallingConvention=CallingConvention.Cdecl)] static extern int sqlite3_exec(IntPtr db,string sql,IntPtr cb,IntPtr param,IntPtr err);
 [DllImport("winsqlite3.dll", CallingConvention=CallingConvention.Cdecl)] static extern int sqlite3_close(IntPtr db);
 public static void Seed(string path) {
   IntPtr db;
   if(sqlite3_open(path,out db)!=0) throw new Exception("Open fixture failed");
   try{
    var sql=@"CREATE TABLE apps(name TEXT PRIMARY KEY,category INTEGER,kind INTEGER);
      INSERT INTO apps VALUES('code.exe',1,1),('notepad.exe',6,0),('spotify.exe',3,2),('wechat.exe',2,0);
      CREATE TABLE usage(day TEXT,h INTEGER,name TEXT,sec INTEGER,PRIMARY KEY(day,h,name));
      INSERT INTO usage SELECT '$day',column1,column2,column3 FROM (VALUES
        (9,'',2700),(9,'code.exe',2700),(10,'',2490),(10,'code.exe',2200),(10,'notepad.exe',30),
        (10,'wechat.exe',260),(12,'',1420),(12,'spotify.exe',1420),(14,'',700),(14,'wechat.exe',700));";
    sql=sql.Replace("$day",DateTime.Now.ToString("yyyy-MM-dd",System.Globalization.CultureInfo.InvariantCulture));
    if(sqlite3_exec(db,sql,IntPtr.Zero,IntPtr.Zero,IntPtr.Zero)!=0) throw new Exception("Seed fixture failed");
   }finally{sqlite3_close(db);}
 }
 public struct Rect{public int l,t,r,b;}
}
'@
Add-Type -AssemblyName System.Drawing
[void][StarTest]::SetThreadDpiAwarenessContext([IntPtr](-4))
$folder=Join-Path $env:TEMP ('StarIsleTest-'+[guid]::NewGuid().ToString('N'))
New-Item -Type Directory -Path $folder | Out-Null
New-Item -Type Directory -Path "$folder\StarIsle" | Out-Null
[StarTest]::Seed("$folder\StarIsle\local.db")
function Start-TestApp {
$previous=$env:LOCALAPPDATA
try{
 $env:LOCALAPPDATA=$folder
 Start-Process $Program -PassThru -WindowStyle Hidden
}finally{$env:LOCALAPPDATA=$previous}
}
function Get-TestWindow {
 $clock.Restart()
 do{
 Start-Sleep -Milliseconds 15
 $p.Refresh()
 $w=$p.MainWindowHandle
 }until([StarTest]::IsWindowVisible($w) -or $p.HasExited -or $clock.ElapsedMilliseconds -gt 5000)
 if(![StarTest]::IsWindowVisible($w)){throw "No window $($p.ExitCode)"}
 Write-Host "Window ready $($clock.ElapsedMilliseconds) ms"
 return $w
}
$clock=[System.Diagnostics.Stopwatch]::StartNew()
$p=Start-TestApp
try{
 $w=Get-TestWindow
 $r=New-Object StarTest+Rect
 [void][StarTest]::GetClientRect($w,[ref]$r)
 $scale=[math]::Min($r.r/920,$r.b/640)
 function Invoke-AppClick([int]$x,[int]$y){
 [void][StarTest]::PostMessage($w,514,0,([int]($x*$scale) + 65536*[int]($y*$scale)))
 Start-Sleep -Milliseconds 300
 }
 function Get-AppView([string]$view){
 $bmp=New-Object Drawing.Bitmap $r.r,$r.b
 $g=[Drawing.Graphics]::FromImage($bmp)
 $dc=$g.GetHdc()
 [void][StarTest]::PrintWindow($w,$dc,3)
 $g.ReleaseHdc($dc)
 $small=$bmp.GetThumbnailImage(920,[int]($r.b*920/$r.r),$null,[IntPtr]::Zero)
 $small.Save("$folder\$view-small.png",[Drawing.Imaging.ImageFormat]::Png)
 $small.Dispose()
 $bmp.Save("$folder\$view.png",[Drawing.Imaging.ImageFormat]::Png)
 $g.Dispose()
 $bmp.Dispose()
 }
 Start-Sleep -Milliseconds 500
 Get-AppView overview
 Invoke-AppClick 76 169
 Get-AppView apps
 Invoke-AppClick 75 222
 Invoke-AppClick 798 202
 $dialog=[StarTest]::GetLastActivePopup($w)
 if($dialog -eq $w -or $dialog -eq [IntPtr]::Zero){throw 'Missing task prompt'}
 $field=[StarTest]::FindWindowEx($dialog,[IntPtr]::Zero,"Edit",[IntPtr]::Zero)
 if($field -eq [IntPtr]::Zero){throw 'No task field'}
 [StarTest]::SetWindowText($field,'Reading')
 [void][StarTest]::PostMessage($dialog,273,1,0)
 Start-Sleep -Milliseconds 350
 Invoke-AppClick 461 119
 Invoke-AppClick 282 393
 Get-AppView focus
 Invoke-AppClick 282 393
 Invoke-AppClick 75 269
 Get-AppView stars
 Invoke-AppClick 75 319
 Get-AppView report
 Invoke-AppClick 812 164
 Get-AppView calendar
 Invoke-AppClick 75 370
 Get-AppView services
 Invoke-AppClick 73 544
 Get-AppView settings
 Invoke-AppClick 630 134
 Invoke-AppClick 76 121
 Get-AppView light
 Invoke-AppClick 73 544
 Invoke-AppClick 748 134
 function Get-EditField([IntPtr]$last=[IntPtr]::Zero){
   [StarTest]::FindWindowEx($w,$last,"Edit",[IntPtr]::Zero)
 }
 Invoke-AppClick 503 279
 $first=Get-EditField
 $second=Get-EditField $first
 if($first -eq [IntPtr]::Zero -or $second -eq [IntPtr]::Zero){throw "Missing password setup"}
 $pass=[guid]::NewGuid().ToString()
 [void][StarTest]::SetWindowText($first,$pass)
 [void][StarTest]::SetWindowText($second,$pass)
 Invoke-AppClick 447 449
 if((Get-EditField) -ne [IntPtr]::Zero){Get-AppView verify;throw "Could not save test password $folder"}
 Invoke-AppClick 75 491
 Get-AppView locked
 if((Get-EditField) -eq [IntPtr]::Zero){throw "Lock failed"}
 [void][StarTest]::SetWindowText((Get-EditField),"invalid")
 Invoke-AppClick 441 380
 if((Get-EditField) -eq [IntPtr]::Zero){throw "Incorrect password accepted"}
 [void][StarTest]::SetWindowText((Get-EditField),$pass)
 Invoke-AppClick 441 380
 if((Get-EditField) -ne [IntPtr]::Zero){throw "Unlock failed"}
 [void][StarTest]::ShowWindow($w,6)
 Start-Sleep -Milliseconds 350
 [void][StarTest]::ShowWindow($w,9)
 Start-Sleep -Milliseconds 350
 $edit=Get-EditField
 $bounds=New-Object StarTest+Rect
 if(![StarTest]::GetClientRect($edit,[ref]$bounds) -or $bounds.r -lt 100){throw "Minimize lock failed"}
 [StarTest]::SetWindowText($edit,$pass)
 Invoke-AppClick 441 380
 if((Get-EditField) -ne [IntPtr]::Zero){throw "Restore unlock failed"}
 $p.Refresh()
 Write-Output "UI working set $($p.WorkingSet64) bytes"
 [void][StarTest]::PostMessage($w,16,0,0)
 Start-Sleep -Milliseconds 450
 if((Get-EditField) -eq [IntPtr]::Zero){throw "Missing lock at tray"}
 if([StarTest]::IsWindowVisible($w) -or $p.HasExited){throw "Tray failed"}
 $p.Refresh()
 $cpu=$p.TotalProcessorTime.TotalMilliseconds
 $start=$clock.ElapsedMilliseconds
 Start-Sleep -Seconds 7
 $p.Refresh()
 $load=($p.TotalProcessorTime.TotalMilliseconds-$cpu)*100/($clock.ElapsedMilliseconds-$start)/[Environment]::ProcessorCount
 Write-Output "Tray working set $($p.WorkingSet64) bytes, private $($p.PrivateMemorySize64), CPU $load %"
 [void][StarTest]::PostMessage($w,32771,0,0)
 if(!$p.WaitForExit(5000) -or $p.ExitCode -ne 0){throw "First exit failed"}
 $w=[IntPtr]::Zero
 $p=Start-TestApp
 $w=Get-TestWindow
 $edit=Get-EditField
 if($edit -eq [IntPtr]::Zero){throw "Missing lock after restart"}
 [StarTest]::SetWindowText($edit,$pass)
 [void][StarTest]::PostMessage($edit,256,13,0)
 Start-Sleep -Milliseconds 650
 if((Get-EditField) -ne [IntPtr]::Zero){throw "Keyboard unlock after restart failed"}
 Invoke-AppClick 73 544
 Invoke-AppClick 503 279
 if((Get-EditField) -eq [IntPtr]::Zero){throw "Missing password removal prompt"}
 [StarTest]::SetWindowText((Get-EditField),$pass)
 Invoke-AppClick 441 380
 if((Get-EditField) -ne [IntPtr]::Zero){throw "Remove password failed"}
}finally{
 if($w -ne [IntPtr]::Zero){[void][StarTest]::PostMessage($w,32771,0,0)}
 if(!$p.WaitForExit(5000)){throw "Exit timeout"}
}
Write-Output "Exit $($p.ExitCode) $folder"

