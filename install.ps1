# BGA-Clutterly 1-click installer (Windows)
# Usage: irm https://raw.githubusercontent.com/bgahero/bga-clutterly/main/install.ps1 | iex
#
# Downloads the latest release executable to %LOCALAPPDATA%\Programs\bga-clutterly
# and creates Desktop + Start Menu shortcuts. No administrator rights required.

$ErrorActionPreference = 'Stop'

# Ensure TLS 1.2 on older Windows PowerShell 5.1 defaults
[Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

$DownloadUrl = 'https://github.com/bgahero/bga-clutterly/releases/latest/download/bga-clutterly.exe'
$InstallDir  = Join-Path $env:LOCALAPPDATA 'Programs\bga-clutterly'
$InstallExe  = Join-Path $InstallDir 'bga-clutterly.exe'
$TempExe     = Join-Path $InstallDir 'bga-clutterly.exe.download'

Write-Host ''
Write-Host 'BGA-Clutterly installer' -ForegroundColor Cyan
Write-Host "  Downloading latest release..."

New-Item -ItemType Directory -Path $InstallDir -Force | Out-Null

try {
    # Download to a temp file first so a failed download never replaces a working install
    Invoke-WebRequest -Uri $DownloadUrl -OutFile $TempExe -UseBasicParsing

    if (-not (Test-Path $TempExe) -or (Get-Item $TempExe).Length -lt 1024) {
        throw 'The downloaded file is missing or too small. Please try again later.'
    }

    # Verify the download is a Windows executable (MZ header)
    $stream = [System.IO.File]::OpenRead($TempExe)
    try {
        $b0 = $stream.ReadByte()
        $b1 = $stream.ReadByte()
    } finally {
        $stream.Dispose()
    }
    if ($b0 -ne 0x4D -or $b1 -ne 0x5A) {
        throw 'The downloaded file is not a valid Windows executable (no release asset found yet?).'
    }

    $running = Get-Process -Name 'bga-clutterly' -ErrorAction SilentlyContinue |
        Where-Object { $_.Path -eq $InstallExe }
    if ($running) {
        throw 'BGA-Clutterly is currently running from the install folder. Close it (including the tray icon) and run the installer again.'
    }

    Move-Item -Path $TempExe -Destination $InstallExe -Force
} catch {
    if (Test-Path $TempExe) { Remove-Item $TempExe -Force -ErrorAction SilentlyContinue }
    Write-Host ''
    Write-Host "Installation failed: $($_.Exception.Message)" -ForegroundColor Red
    throw
}

function New-BgaShortcut {
    param([string]$Path, [string]$Target)
    $dir = Split-Path -Parent $Path
    if (-not (Test-Path $dir)) { New-Item -ItemType Directory -Path $dir -Force | Out-Null }
    $shell = New-Object -ComObject WScript.Shell
    try {
        $lnk = $shell.CreateShortcut($Path)
        $lnk.TargetPath = $Target
        $lnk.WorkingDirectory = Split-Path -Parent $Target
        $lnk.IconLocation = "$Target,0"
        $lnk.Description = 'BGA-Clutterly - Windows PC Cleaner & Optimizer'
        $lnk.Save()
    } finally {
        [void][System.Runtime.InteropServices.Marshal]::ReleaseComObject($shell)
    }
}

$StartMenuLnk = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\BGA-Clutterly.lnk'
$DesktopLnk   = Join-Path ([Environment]::GetFolderPath('Desktop')) 'BGA-Clutterly.lnk'

New-BgaShortcut -Path $StartMenuLnk -Target $InstallExe
New-BgaShortcut -Path $DesktopLnk -Target $InstallExe

$version = (Get-Item $InstallExe).VersionInfo.ProductVersion

Write-Host ''
Write-Host 'BGA-Clutterly installed successfully.' -ForegroundColor Green
Write-Host "  Program:    $InstallExe$(if ($version) { " (v$version)" })"
Write-Host "  Start Menu: $StartMenuLnk"
Write-Host "  Desktop:    $DesktopLnk"
Write-Host ''
Write-Host 'Launch it from the Desktop or Start Menu shortcut, or run:'
Write-Host ('  & "' + $InstallExe + '"')
Write-Host ''
