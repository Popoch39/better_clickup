# Installs the latest release of Better ClickUp on Windows, from PowerShell:
#
#   irm https://raw.githubusercontent.com/Popoch39/better_clickup/main/install.ps1 | iex
#
# The executable goes to %LOCALAPPDATA%\Programs\Better ClickUp, with a shortcut in the Start menu.
# $env:BETTER_CLICKUP_VERSION = '0.1.0' installs that release instead of the latest one. The
# download is checked against the SHA256SUMS of its release. To remove the app:
#
#   & ([scriptblock]::Create((irm https://raw.githubusercontent.com/Popoch39/better_clickup/main/install.ps1))) -Uninstall

param([switch]$Uninstall)

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
# Windows PowerShell 5.1 may not offer TLS 1.2 by default, which GitHub requires.
[Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

$repo = 'Popoch39/better_clickup'
$target = 'x86_64-pc-windows-msvc'
$installDir = Join-Path $env:LOCALAPPDATA 'Programs\Better ClickUp'
$exe = Join-Path $installDir 'Better ClickUp.exe'
$shortcut = Join-Path ([Environment]::GetFolderPath('Programs')) 'Better ClickUp.lnk'

if ($Uninstall) {
    Remove-Item -Recurse -Force -ErrorAction SilentlyContinue $installDir, $shortcut
    Write-Host 'Better ClickUp removed.'
    return
}

$version = $env:BETTER_CLICKUP_VERSION
if (-not $version) {
    $version = (Invoke-RestMethod "https://api.github.com/repos/$repo/releases/latest").tag_name.TrimStart('v')
}
$name = "better-clickup-$version-$target"
$base = "https://github.com/$repo/releases/download/v$version"

$work = Join-Path ([IO.Path]::GetTempPath()) ([Guid]::NewGuid())
New-Item -ItemType Directory -Path $work | Out-Null
try {
    Write-Host "Installing Better ClickUp $version."
    $zip = Join-Path $work "$name.zip"
    $sums = Join-Path $work 'SHA256SUMS'
    Invoke-WebRequest "$base/$name.zip" -OutFile $zip -UseBasicParsing
    Invoke-WebRequest "$base/SHA256SUMS" -OutFile $sums -UseBasicParsing

    $line = Get-Content $sums | Where-Object { ($_ -split '\s+')[1] -eq "$name.zip" } | Select-Object -First 1
    if (-not $line) { throw "SHA256SUMS of release $version does not list $name.zip." }
    $expected = ($line -split '\s+')[0]
    $actual = (Get-FileHash $zip -Algorithm SHA256).Hash
    if ($actual -ne $expected) { throw "$name.zip does not match its checksum: not installed." }

    Expand-Archive -Path $zip -DestinationPath $work
    New-Item -ItemType Directory -Force -Path $installDir | Out-Null
    try {
        Copy-Item (Join-Path $work "$name\Better ClickUp.exe") $exe -Force
    } catch {
        throw 'Could not replace Better ClickUp.exe: close Better ClickUp, then run this again.'
    }

    $shell = New-Object -ComObject WScript.Shell
    $link = $shell.CreateShortcut($shortcut)
    $link.TargetPath = $exe
    $link.WorkingDirectory = $installDir
    $link.Save()

    Write-Host "Better ClickUp installed in $installDir, and in the Start menu."
} finally {
    Remove-Item -Recurse -Force -ErrorAction SilentlyContinue $work
}
