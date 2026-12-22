param(
    [Parameter(Mandatory = $true)][string]$Dir,
    [int]$LargePages = 0
)

$ErrorActionPreference = "Stop"
$logs = Join-Path $Dir "logs"
New-Item -ItemType Directory -Force -Path $logs | Out-Null

$tomlPath = Join-Path $Dir "lmb.toml"
$gameExe  = ""

# 1. Check saved game_dir in lmb.toml
if (Test-Path $tomlPath) {
    $raw = Get-Content $tomlPath -Raw -Encoding UTF8
    if ($raw -match '(?m)^\s*game_dir\s*=\s*"([^"]+)"') {
        $savedDir = $Matches[1] -replace '\\\\', '\'
        if ($savedDir -and (Test-Path (Join-Path $savedDir "game_scarlett_master.exe"))) {
            $gameExe = Join-Path $savedDir "game_scarlett_master.exe"
        }
    }
}

# 2. Auto-detect in common relative folders
if (-not $gameExe) {
    $parent = Split-Path -Parent $Dir
    $candidates = @(
        (Join-Path $Dir "Game\game_scarlett_master.exe"),
        (Join-Path $parent "Game\game_scarlett_master.exe"),
        (Join-Path $parent "game_scarlett_master.exe"),
        (Join-Path $Dir "game_scarlett_master.exe")
    )
    foreach ($c in $candidates) {
        if ($c -and (Test-Path $c)) {
            $gameExe = (Resolve-Path $c).Path
            break
        }
    }
}

# 3. Prompt ONCE via Windows file picker (with console fallback)
if (-not $gameExe) {
    try {
        Add-Type -AssemblyName System.Windows.Forms
        $dlg = New-Object System.Windows.Forms.OpenFileDialog
        $dlg.Title  = "Select GTA 6 game_scarlett_master.exe (asked only once)"
        $dlg.Filter = "GTA 6 Executable (game_scarlett_master.exe)|game_scarlett_master.exe|Executables (*.exe)|*.exe"
        if ($dlg.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK -and (Test-Path $dlg.FileName)) {
            $gameExe = $dlg.FileName
        }
    } catch {
        # Fallback to console prompt
        Write-Host ""
        Write-Host "Could not auto-detect game_scarlett_master.exe." -ForegroundColor Yellow
        $inputPath = Read-Host "Enter full path to game_scarlett_master.exe (or its folder)"
        $inputPath = $inputPath.Trim('"').Trim()
        if (Test-Path (Join-Path $inputPath "game_scarlett_master.exe")) {
            $gameExe = Join-Path $inputPath "game_scarlett_master.exe"
        } elseif (Test-Path $inputPath -PathType Leaf) {
            $gameExe = $inputPath
        }
    }
}

if (-not $gameExe -or -not (Test-Path $gameExe)) {
    Write-Host "ERROR: game_scarlett_master.exe was not selected or not found." -ForegroundColor Red
    Start-Sleep -Seconds 4
    exit 1
}

# 4. Save game_dir and cache_dir into lmb.toml so it never asks again
$gameDir = Split-Path -Parent $gameExe
if (Test-Path $tomlPath) {
    $raw = Get-Content $tomlPath -Raw -Encoding UTF8
    $escGame  = $gameDir -replace '\\', '\\'
    $escCache = $Dir     -replace '\\', '\\'
    if ($raw -match '(?m)^\s*game_dir\s*=') {
        $raw = $raw -replace '(?m)^\s*game_dir\s*=\s*".*?"', "game_dir = `"$escGame`""
    }
    if ($raw -match '(?m)^\s*cache_dir\s*=') {
        $raw = $raw -replace '(?m)^\s*cache_dir\s*=\s*".*?"', "cache_dir = `"$escCache`""
    }
    Set-Content -Path $tomlPath -Value $raw -Encoding UTF8 -NoNewline
}

# 5. Launch larp.exe silently with all paths & RDNA 2 optimized env
$env:LARP_CONFIG       = $tomlPath
$env:LARP_DATA_DIR     = Join-Path $Dir "data"
$env:LARP_CACHE_DIR    = $Dir
$env:LARP_DISPLAY_MODE = "borderless"
$env:LARP_PREWARM_TIER = "full"
if ($LargePages -eq 1) {
    $env:LARP_LARGE_PAGES = "1"
} else {
    $env:LARP_LARGE_PAGES = "0"
}

$exe = Join-Path $Dir "bin\larp.exe"
$log = Join-Path $logs "last_launch.log"

$psi = New-Object System.Diagnostics.ProcessStartInfo
$psi.FileName = "cmd.exe"
$psi.Arguments = "/c `"`"$exe`" run --console series-s --execute `"$gameExe`" > `"$log`" 2>&1`""
$psi.WorkingDirectory = $Dir
$psi.UseShellExecute = $false
$psi.CreateNoWindow = $true
[System.Diagnostics.Process]::Start($psi) | Out-Null
