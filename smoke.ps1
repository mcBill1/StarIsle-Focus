param([string]$Program = "$PSScriptRoot\target\release\starisle.exe")
$ErrorActionPreference='Stop'
if (Get-Process starisle -ErrorAction SilentlyContinue) {throw 'Close StarIsle before the smoke test.'}
Add-Type @"
using System;
using System.Runtime.InteropServices;
public class StarTest {
 [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr value);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string cls,string title);
 [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr w);
 [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr w,int m,int a,int b);
 [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr w,out Rect r);
 [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr w,IntPtr dc,int flags);
 public struct Rect{public int l,t,r,b;}
}
"@
Add-Type -AssemblyName System.Drawing
[void][StarTest]::SetThreadDpiAwarenessContext([IntPtr](-4))
$folder=Join-Path $env:TEMP ('StarIsleTest-'+[guid]::NewGuid().ToString('N'))
New-Item -Type Directory -Path $folder | Out-Null
$previous=$env:LOCALAPPDATA
try{
 $env:LOCALAPPDATA=$folder
 $clock=[System.Diagnostics.Stopwatch]::StartNew()
 $p=Start-Process $Program -PassThru -WindowStyle Hidden
}finally{$env:LOCALAPPDATA=$previous}
try{
 do{
 Start-Sleep -Milliseconds 15
 $p.Refresh()
 $w=$p.MainWindowHandle
 }until([StarTest]::IsWindowVisible($w) -or $p.HasExited -or $clock.ElapsedMilliseconds -gt 5000)
 if(![StarTest]::IsWindowVisible($w)){throw "No window $($p.ExitCode)"}
 Write-Output "Window ready $($clock.ElapsedMilliseconds) ms"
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
 Invoke-AppClick 815 50
 Get-AppView overview
 Invoke-AppClick 76 169
 Get-AppView apps
 Invoke-AppClick 73 544
 Get-AppView settings
 Invoke-AppClick 815 50
 $p.Refresh()
 Write-Output "UI working set $($p.WorkingSet64) bytes"
 [void][StarTest]::PostMessage($w,16,0,0)
 Start-Sleep -Milliseconds 450
 if([StarTest]::IsWindowVisible($w) -or $p.HasExited){throw "Tray failed"}
 $p.Refresh()
 $cpu=$p.TotalProcessorTime.TotalMilliseconds
 $start=$clock.ElapsedMilliseconds
 Start-Sleep -Seconds 7
 $p.Refresh()
 $load=($p.TotalProcessorTime.TotalMilliseconds-$cpu)*100/($clock.ElapsedMilliseconds-$start)/[Environment]::ProcessorCount
 Write-Output "Tray working set $($p.WorkingSet64) bytes, private $($p.PrivateMemorySize64), CPU $load %"
}finally{
 if($w){[void][StarTest]::PostMessage($w,32771,0,0)}
 if(!$p.WaitForExit(5000)){throw "Exit timeout"}
}
Write-Output "Exit $($p.ExitCode) $folder"

