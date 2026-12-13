$ErrorActionPreference="Stop"
$target=if($env:CARGO_TARGET_DIR){$env:CARGO_TARGET_DIR}else{"$PSScriptRoot/target"}
$exe="$target/release/Arcis.exe"
Copy-Item "$target/release/wheel.exe" $exe
if(-not ("ArcisResources" -as [type])){
Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public class ArcisResources {
 [DllImport("kernel32.dll", CharSet=CharSet.Unicode, SetLastError=true)] public static extern IntPtr BeginUpdateResource(string file,bool clear);
 [DllImport("kernel32.dll", CharSet=CharSet.Unicode, SetLastError=true)] public static extern bool UpdateResource(IntPtr h,IntPtr type,IntPtr id,ushort language,byte[] data,int size);
 [DllImport("kernel32.dll", CharSet=CharSet.Unicode, SetLastError=true)] public static extern bool EndUpdateResource(IntPtr h,bool discard);
}
"@
}
$b=[IO.File]::ReadAllBytes("$PSScriptRoot/assets/Arcis.ico")
$n=[BitConverter]::ToUInt16($b,4)
$g=[byte[]]::new(6+14*$n)
[Array]::Copy($b,$g,6)
$h=[ArcisResources]::BeginUpdateResource($exe,$false)
if(!$h){throw "Cannot open launcher for icon embedding"}
$discard=$true
try{
 for($i=0;$i -lt $n;$i++){
  $start=6+16*$i
  $dest=6+14*$i
  [Array]::Copy($b,$start,$g,$dest,12)
  $g[$dest+12]=$i+1
  $bytes=[byte[]]::new([BitConverter]::ToInt32($b,$start+8))
  [Array]::Copy($b,[BitConverter]::ToInt32($b,$start+12),$bytes,0,$bytes.Length)
  if(![ArcisResources]::UpdateResource($h,3,($i+1),0,$bytes,$bytes.Length)){throw "Icon frame failed"}
 }
 if(![ArcisResources]::UpdateResource($h,14,101,0,$g,$g.Length)){throw "Icon directory failed"}
 $discard=$false
}finally{
 if(![ArcisResources]::EndUpdateResource($h,$discard)){throw "Resource commit failed"}
}
