$ErrorActionPreference='Stop'
$fx="$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319"
Push-Location $PSScriptRoot
try {
& "$fx\csc.exe" /nologo /target:winexe /win32icon:assets/Arcis.ico /platform:x64 /optimize+ '/out:Arcis Studio.exe' "/reference:$fx\WPF\PresentationFramework.dll" "/reference:$fx\WPF\PresentationCore.dll" "/reference:$fx\WPF\WindowsBase.dll" "/reference:$fx\System.Xaml.dll" "/reference:$fx\Microsoft.CSharp.dll" /r:System.Drawing.dll /r:System.Windows.Forms.dll Studio.cs
if ($LASTEXITCODE) { throw "Studio build failed" }
} finally { Pop-Location }
