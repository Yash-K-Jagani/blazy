$ErrorActionPreference = "Stop"

$InstallDir = Join-Path $env:LOCALAPPDATA "blazy\bin"
New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null

$ZipUrl = "https://github.com/Yash-K-Jagani/blazy/releases/latest/download/blazy-windows-x86_64.zip"
$TmpZip = Join-Path $env:TEMP "blazy-windows-x86_64.zip"

Write-Host "Downloading blazy from $ZipUrl ..."
Invoke-WebRequest -Uri $ZipUrl -OutFile $TmpZip
Expand-Archive -Path $TmpZip -DestinationPath $InstallDir -Force
Remove-Item $TmpZip -Force -ErrorAction SilentlyContinue

$UserPath = [Environment]::GetEnvironmentVariable("Path", "User")
$Parts = @()
if ($UserPath) {
    $Parts = $UserPath -split ";" | Where-Object { $_ -and $_.Trim() -ne "" }
}
if ($Parts -notcontains $InstallDir) {
    $NewPath = (@($InstallDir) + $Parts) -join ";"
    [Environment]::SetEnvironmentVariable("Path", $NewPath, "User")
    $env:PATH = "$InstallDir;$env:PATH"
    Write-Host "Added $InstallDir to User PATH."
}

Write-Host "Installed blazy to $InstallDir\blazy.exe"
& (Join-Path $InstallDir "blazy.exe") --version
