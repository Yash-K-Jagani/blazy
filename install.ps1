$ErrorActionPreference = "Stop"

$InstallDir = Join-Path $env:LOCALAPPDATA "blazy\bin"
New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null

$Asset = "blazy-windows-x86_64.zip"
$BaseUrl = "https://github.com/Yash-K-Jagani/blazy/releases/latest/download"
$ZipUrl = "$BaseUrl/$Asset"
$SumsUrl = "$BaseUrl/SHA256SUMS.txt"
$TmpZip = Join-Path $env:TEMP $Asset
$TmpSums = Join-Path $env:TEMP "blazy-SHA256SUMS.txt"

Write-Host "Downloading blazy from $ZipUrl ..."
Invoke-WebRequest -Uri $ZipUrl -OutFile $TmpZip

try {
    Invoke-WebRequest -Uri $SumsUrl -OutFile $TmpSums
    $ExpectedLine = Get-Content $TmpSums | Where-Object { $_ -match [regex]::Escape($Asset) } | Select-Object -First 1
    if ($ExpectedLine) {
        $ExpectedHash = ($ExpectedLine -split '\s+')[0].ToLowerInvariant()
        $ActualHash = (Get-FileHash -Path $TmpZip -Algorithm SHA256).Hash.ToLowerInvariant()
        if ($ActualHash -ne $ExpectedHash) {
            throw "SHA256 checksum mismatch for $Asset! Expected $ExpectedHash, got $ActualHash"
        }
        Write-Host "Verified SHA256 checksum: $ActualHash"
    }
} catch {
    if ($_.Exception.Message -match "checksum mismatch") { throw }
    Write-Warning "Could not verify SHA256SUMS.txt: $($_.Exception.Message)"
}

Expand-Archive -Path $TmpZip -DestinationPath $InstallDir -Force
Remove-Item $TmpZip, $TmpSums -Force -ErrorAction SilentlyContinue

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
