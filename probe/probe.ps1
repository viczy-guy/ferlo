# Temporary (#340): packages probe.exe as the Store does, starts it, and looks from outside at what it wrote.
$ErrorActionPreference = 'Stop'
reg add 'HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\AppModelUnlock' /t REG_DWORD /f /v AllowDevelopmentWithoutDevLicense /d 1 | Out-Null
rustc -O probe\probe.rs -o probe.exe
$out = "$env:USERPROFILE\.ferlo-probe"
New-Item -ItemType Directory -Force $out, layout | Out-Null
Copy-Item probe.exe $out; Copy-Item probe.exe layout
Copy-Item src-tauri\icons\Square150x150Logo.png, src-tauri\icons\Square44x44Logo.png, src-tauri\icons\StoreLogo.png layout
@'
<?xml version="1.0" encoding="utf-8"?>
<Package xmlns="http://schemas.microsoft.com/appx/manifest/foundation/windows10" xmlns:uap="http://schemas.microsoft.com/appx/manifest/uap/windows10" xmlns:rescap="http://schemas.microsoft.com/appx/manifest/foundation/windows10/restrictedcapabilities" IgnorableNamespaces="uap rescap">
  <Identity Name="FerloProbe" Publisher="CN=FerloProbe" Version="1.0.0.0" ProcessorArchitecture="x64"/>
  <Properties><DisplayName>Probe</DisplayName><PublisherDisplayName>Probe</PublisherDisplayName><Logo>StoreLogo.png</Logo></Properties>
  <Dependencies><TargetDeviceFamily Name="Windows.Desktop" MinVersion="10.0.19041.0" MaxVersionTested="10.0.26100.0"/></Dependencies>
  <Resources><Resource Language="en-us"/></Resources>
  <Applications><Application Id="App" Executable="probe.exe" EntryPoint="Windows.FullTrustApplication">
    <uap:VisualElements DisplayName="Probe" Description="Probe" BackgroundColor="transparent" Square150x150Logo="Square150x150Logo.png" Square44x44Logo="Square44x44Logo.png"/>
  </Application></Applications>
  <Capabilities><rescap:Capability Name="runFullTrust"/></Capabilities>
</Package>
'@ | Set-Content -Encoding utf8 layout\AppxManifest.xml
Add-AppxPackage -Register layout\AppxManifest.xml
$family = (Get-AppxPackage FerloProbe).PackageFamilyName
Start-Process "shell:AppsFolder\$family!App"
foreach ($i in 1..60) { if (Test-Path "$out\done.txt") { break }; Start-Sleep 1 }
"== Windows build $([Environment]::OSVersion.Version)"
'== what each one said'
Get-Content "$out\log.txt"
'== seen from outside the package'
foreach ($who in 'app', 'child', 'grandchild', 'powershell') {
  foreach ($place in @{ local = $env:LOCALAPPDATA; roaming = $env:APPDATA; temp = [IO.Path]::GetTempPath() }.GetEnumerator()) {
    "{0,-11} {1,-8} visible={2}" -f $who, $place.Key, (Test-Path (Join-Path $place.Value "FerloProbe-$who\x.txt"))
  }
}
'== kept inside the package'
Get-ChildItem -Recurse "$env:LOCALAPPDATA\Packages\$family\LocalCache" -Filter x.txt -ErrorAction SilentlyContinue | ForEach-Object FullName
