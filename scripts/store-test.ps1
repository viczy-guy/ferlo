# For machines nobody is looking at (CI): installs the Microsoft Store's package
# (#340) as someone who used the copy from GitHub would, and looks from outside
# it, where the agents are, at what it does.
#
#   scripts/store-test.ps1 -Package <a .msix signed by a certificate trusted here>
#
# It writes in the user's Ferlo folders and in the machine's Edge policies: only
# for a throwaway machine.
param([Parameter(Mandatory)][string]$Package)
$ErrorActionPreference = 'Stop'
$failed = $false
function Check([bool]$ok, [string]$what) { if ($ok) { "ok    $what" } else { "::error::$what"; $script:failed = $true } }

$github = "$env:LOCALAPPDATA\Cortex"
$store = "$env:USERPROFILE\.ferlo"
$relay = "$store\bin\cortex-hook.exe"
if ((Test-Path $github) -or (Test-Path $store)) { throw 'Ferlo was used on this machine: this test writes over it' }

# What the copy from GitHub left. The rule answers through the relay only if it came along.
New-Item -ItemType Directory -Force "$github\bin" | Out-Null
$utf8 = New-Object Text.UTF8Encoding $false
[IO.File]::WriteAllText("$github\prefs.json", '{"version":1,"launch_at_login":true,"last_version":"0.15.0","updates":false}', $utf8)
[IO.File]::WriteAllText("$github\rules.json", '{"version":1,"rules":[{"tool_name":"Bash","pattern":"cargo"}]}', $utf8)
[IO.File]::WriteAllText("$github\bin\cortex-hook.exe", 'the other relay', $utf8)
$before = (Get-FileHash "$github\prefs.json", "$github\rules.json").Hash

# The island's page answers scripts/store-page.mjs on this port.
$policy = 'HKLM:\SOFTWARE\Policies\Microsoft\Edge\WebView2\AdditionalBrowserArguments'
New-Item -Force $policy | Out-Null
Set-ItemProperty $policy 'cortex-app.exe' '--remote-debugging-port=9222'

Add-AppxPackage $Package
$app = Get-AppxPackage | Where-Object InstallLocation -like '*Ferlo*'
Start-Process "shell:AppsFolder\$($app.PackageFamilyName)!Ferlo"

$request = '{"hook_event_name":"PermissionRequest","session_id":"store","tool_name":"Bash","tool_input":{"command":"cargo test"}}'
$answer = ''
foreach ($i in 1..40) {
  if (Test-Path $relay) {
    $answer = "$($request | & $relay)"
    if ($answer) { break }
  }
  Start-Sleep 1
}
Check (Test-Path $relay) "the relay is where the agents, outside the package, find it: $relay"
Check ($answer -like '*"behavior":"allow"*') "the app answers the relay, by a rule that came along: '$answer'"
Check (((Get-FileHash "$github\prefs.json", "$github\rules.json").Hash -join) -eq ($before -join)) 'the other copy''s settings stay as they were'
Check ((Get-Content "$github\bin\cortex-hook.exe" -Raw) -eq 'the other relay') 'and so does its relay'

# A security note only this copy has: the relay holds it by itself, from its own folder.
[IO.File]::WriteAllText("$store\ferlo-protection.json", '{"version":1,"notes":[{"id":"base","name":"Base","why":"","rules":{"history":"block"},"files":[],"commands":[],"write":[],"instructions":"","applies":["todos"]}],"offered":true,"language":"en"}', $utf8)
$held = "$('{"hook_event_name":"PreToolUse","session_id":"store","tool_name":"Bash","tool_input":{"command":"git push --force"}}' | & $relay)"
Check ($held -like '*"permissionDecision":"deny"*') "the relay reads the security notes of this copy: '$held'"

node scripts/store-page.mjs
Check ($LASTEXITCODE -eq 0) 'the island''s page: open at login, and updates by the Store'

$run = Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -ErrorAction SilentlyContinue
Check (-not $run.Cortex -and -not $run.Ferlo) 'the Run key has nothing of Ferlo'
Check ([bool](Get-Process cortex-app -ErrorAction SilentlyContinue)) 'the app is still running'

./scripts/close-app.ps1
Remove-AppxPackage $app.PackageFullName
Check (-not (Get-AppxPackage $app.Name)) 'uninstalled, the app is gone'
Check (Test-Path "$store\prefs.json") 'and what it saved is still there'
if ($failed) { exit 1 }
