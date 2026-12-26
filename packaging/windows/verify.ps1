# Takes the published files as a player would: checks the sums, installs, plays, saves, loads, removes.
#   packaging\windows\verify.ps1 -Files DOWNLOADS -Out PICTURES
param([Parameter(Mandatory)] [string] $Files, [Parameter(Mandatory)] [string] $Out)
$ErrorActionPreference = "Stop"
New-Item -ItemType Directory -Force $Out | Out-Null
$Out = (Resolve-Path $Out).Path
$Files = (Resolve-Path $Files).Path
$Worlds = "$env:APPDATA\Mundarium"

function Say($t) { Write-Host "`n== $t" }
function Need($ok, $what) { if (-not $ok) { throw "FAILED: $what" }; Write-Host "   ok: $what" }

Add-Type -AssemblyName System.Drawing, System.Windows.Forms
# What a person in front of the screen would see, with the frame of the window and everything else on the desktop.
function Desktop($name) {
  $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  $m = New-Object System.Drawing.Bitmap $b.Width, $b.Height
  $g = [System.Drawing.Graphics]::FromImage($m)
  try { $g.CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size); $m.Save("$Out\$name.png") } catch { Write-Host "   (no picture of the desktop: $_)" } finally { $g.Dispose(); $m.Dispose() }
}

# Plays a script in the game and returns what the game said.
function Play($exe, $name, [string[]] $options, [string[]] $lines, $look = 0, $code = 0) {
  $script = "$Out\$name.script.txt"
  Set-Content $script $lines -Encoding ascii
  $p = Start-Process $exe -ArgumentList ($options + @("--script", $script, "--log", "$Out\$name.log")) -PassThru -RedirectStandardOutput "$Out\$name.out.txt" -RedirectStandardError "$Out\$name.err.txt"
  $null = $p.Handle
  if ($look) { Start-Sleep $look; Desktop "$name-desktop" }
  if (-not $p.WaitForExit(420000)) { $p.Kill(); Get-Content "$Out\$name.out.txt"; throw "FAILED: $name did not end" }
  $said = Get-Content "$Out\$name.out.txt"
  $said | ForEach-Object { Write-Host "   $_" }
  Get-Content "$Out\$name.err.txt" | ForEach-Object { Write-Host "   ! $_" }
  Need ($p.ExitCode -eq $code) "$name ended by itself, code $($p.ExitCode)"
  Need (-not ($said -match "unknown command|cannot set")) "$name understood every command"
  return $said
}
function Print($said) { return ($said | Where-Object { $_ -match "^world tick" } | Select-Object -Last 1) }

Say "Sums"
$list = @{}
foreach ($l in Get-Content "$Files\SHA256SUMS.txt") { $sum, $file = $l -split "\s+", 2; $list[$file.TrimStart("*").Trim()] = $sum }
foreach ($f in Get-ChildItem $Files -Filter mundarium-*) { Need ($list[$f.Name] -eq (Get-FileHash $f -Algorithm SHA256).Hash.ToLower()) "$($f.Name) has its published SHA-256" }

Say "Installing"
$setup = (Get-ChildItem $Files -Filter *-setup.exe).FullName
$p = Start-Process $setup -ArgumentList "/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/TASKS=desktopicon", "/LOG=$Out\install.log" -PassThru -Wait
Need ($p.ExitCode -eq 0) "the installer ended with $($p.ExitCode)"
$key = Get-ChildItem HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall, HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall -ErrorAction SilentlyContinue | Get-ItemProperty | Where-Object { $_.DisplayName -eq "Mundarium" }
Need $key "listed among the installed apps: $($key.DisplayName) $($key.DisplayVersion) by $($key.Publisher)"
$app = $key.InstallLocation.TrimEnd("\")
$exe = "$app\mundarium.exe"
Need (Test-Path $exe) "the program is in $app"
Need (Test-Path "$app\LICENSE.txt") "the licence is beside it"
$links = @(Get-ChildItem "$env:APPDATA\Microsoft\Windows\Start Menu\Programs", "$env:ProgramData\Microsoft\Windows\Start Menu\Programs", ([Environment]::GetFolderPath("Desktop")), "$env:PUBLIC\Desktop" -Recurse -Filter Mundarium.lnk -ErrorAction SilentlyContinue)
Need ($links.Count -ge 2) "shortcuts: $($links.FullName -join ', ')"
$info = (Get-Item $exe).VersionInfo
Need ($info.ProductName -eq "Mundarium") "version information: $($info.ProductName) $($info.ProductVersion)"

Say "First run: a new world, some powers, a save"
$world = "$Worlds\saves\verify.mun"
$said = Play $exe "first" @("--size", "1024x640") @(
  "set lang en", "wait 6", "shot $Out\1-title.png",
  "new 11 192", "wait 6", "shot $Out\2-new-world.png",
  "speed 4", "until 12", "speed 1", "town 0 34", "wait 5", "shot $Out\3-town.png",
  "casttown Fire 0 2", "wait 4", "shot $Out\4-fire.png",
  "casttown Atom 0 1", "wait 3", "shot $Out\5-atom.png", "wait 6", "shot $Out\6-after.png",
  "say", "speed 0", "wait 2", "print", "save $world", "wait 2", "key Escape", "wait 2", "key Escape", "wait 2", "shot $Out\7-menu.png", "quit") 12
$before = Print $said
Need $before "the saved world is $before"
Need (Test-Path $world) "the save is where it belongs: $world, $((Get-Item $world).Length) bytes"
foreach ($n in "1-title", "2-new-world", "3-town", "4-fire", "5-atom", "6-after", "7-menu") { Need ((Get-Item "$Out\$n.png").Length -gt 30000) "picture $n" }

Say "Second run: the saved world"
$said = Play $exe "second" @("--size", "1024x640") @("load $world paused", "wait 3", "print", "shot $Out\8-loaded.png", "key Space", "observe on", "wait 20", "say", "shot $Out\9-observer.png", "quit")
$after = ($said | Where-Object { $_ -match "^world tick" } | Select-Object -First 1)
Need ($after -eq $before) "the loaded world is the same in every detail: $after"

Say "With the graphics card (here Windows' own software driver), whose driver then starts anew"
$said = Play $exe "card" @("--gpu", "--size", "960x540", "--load", $world) @("wait 8", "town 0 40", "wait 8", "say", "lose", "wait 12", "say", "waste", "wait 8", "say", "shot $Out\10-card.png", "quit") 10
$told = @($said | Where-Object { $_ -match "^year" } | Select-Object -Unique)
Need ($told.Count -eq 3) "the game goes on without the lost card"
Need (@($said | Where-Object { $_ -match "threw a picture away" }).Count -ge 1) "a picture the card has thrown away is noticed"
Need ((Get-Item "$Out\10-card.png").Length -gt 30000) "and still draws"

Say "A crash on purpose"
Get-ChildItem "$Worlds\saves" -Filter auto-*.mun | Remove-Item
Play $exe "crash" @("--size", "960x540", "--load", $world) @("wait 6", "crash") 0 3 | Out-Null
Need (@(Get-ChildItem "$Worlds\saves" -Filter auto-*.mun).Count -eq 1) "the world was saved before the game went"
Need (Test-Path "$Worlds\crash.txt") "the reason is written down"

Say "Removing"
$p = Start-Process "$app\unins000.exe" -ArgumentList "/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART" -PassThru -Wait
for ($i = 0; $i -lt 40 -and (Test-Path $app); $i++) { Start-Sleep -Milliseconds 500 }
Need (-not (Test-Path $app)) "the folder of the program is gone"
Need (-not ($links | Where-Object { Test-Path $_.FullName })) "the shortcuts are gone"
$key = Get-ChildItem HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall, HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall -ErrorAction SilentlyContinue | Get-ItemProperty | Where-Object { $_.DisplayName -eq "Mundarium" }
Need (-not $key) "no longer among the installed apps"
Need (Test-Path $world) "the saved worlds stayed"
Remove-Item $Worlds -Recurse -Force

Say "Portable version"
$zip = (Get-ChildItem $Files -Filter *-portable.zip).FullName
Expand-Archive $zip "$Out\..\portable" -Force
$exe = (Get-ChildItem "$Out\..\portable" -Recurse -Filter mundarium.exe).FullName
Play $exe "portable" @("--size", "960x540") @("new 5 192", "wait 8", "shot $Out\11-portable.png", "save", "wait 2", "quit") | Out-Null
$data = Join-Path (Split-Path $exe) "data"
Need ((Get-ChildItem "$data\saves" -Filter *.mun).Count -ge 1) "its save is in its own folder"
Need (-not (Test-Path $Worlds)) "nothing was left in the folder of the user"

Say "Everything works"
