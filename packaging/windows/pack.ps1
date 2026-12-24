# Packs the finished program for Windows: packaging\windows\pack.ps1 -Version 1.0.0
# Makes dist\mundarium-VERSION-windows-x64-setup.exe and dist\mundarium-VERSION-windows-x64-portable.zip
param([Parameter(Mandatory)] [string] $Version, [string] $Program = "target\release\mundarium.exe")
$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..\..")
Remove-Item dist\win, dist\zip -Recurse -Force -ErrorAction SilentlyContinue
$Name = "mundarium-$Version"
New-Item -ItemType Directory -Force dist\win, "dist\zip\$Name" | Out-Null
Copy-Item $Program dist\win\mundarium.exe
Copy-Item LICENSE dist\win\LICENSE.txt
Copy-Item THIRD-PARTY.txt dist\win\THIRD-PARTY.txt
Copy-Item CREDITS.md dist\win\CREDITS.txt
(Get-Content packaging\README.txt -Raw -Encoding utf8).Replace("@VERSION@", $Version) | Set-Content dist\win\README.txt -Encoding utf8BOM -NoNewline

$Iscc = (Get-Command iscc -ErrorAction SilentlyContinue)?.Source ?? "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe"
& $Iscc /Qp "/DVersion=$Version" "/DSource=$PWD\dist\win" packaging\windows\mundarium.iss
if ($LASTEXITCODE -ne 0) { throw "Inno Setup failed" }

# With this file beside it the game keeps everything in its own folder.
Copy-Item dist\win\* "dist\zip\$Name\"
"Saves and settings go to the folder 'data' next to this file. / Zapisy i ustawienia trafiaja do folderu 'data' obok tego pliku." | Set-Content "dist\zip\$Name\portable.txt" -Encoding ascii
Compress-Archive -Path "dist\zip\$Name" -DestinationPath "dist\$Name-windows-x64-portable.zip" -Force -CompressionLevel Optimal
Get-ChildItem dist -File
