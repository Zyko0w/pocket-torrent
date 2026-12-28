# Construit une version signée de Pocket Torrent sur ce PC et prépare les fichiers de la release GitHub.
# Secours : normalement, GitHub s'en charge (.github/workflows/ci.yml et .github/publier.sh).
#
# Usage (dans une fenêtre PowerShell, pour pouvoir taper le mot de passe) :
#   powershell -ExecutionPolicy Bypass -File scripts\build-release.ps1
#
# Les notes viennent de NOUVEAUTES.md. Une clé déjà dans l'environnement est utilisée telle quelle.
# Le mot de passe de la clé est demandé sans écho, gardé seulement le temps du build, jamais écrit.
# Résultat dans src-tauri\target\release\publication\v<version>\ : installateur (sans espace dans
# le nom, GitHub les remplace), sa signature et latest.json, prêts pour `gh release create`.

param(
    [string]$Notes,
    [string]$KeyPath = "$env:USERPROFILE\.tauri\torrent-cloud.key",
    [string]$Repo = "Zyko0w/pocket-torrent"
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

$version = (Get-Content "src-tauri\tauri.conf.json" -Raw | ConvertFrom-Json).version
if (-not $Notes) {
    $text = [IO.File]::ReadAllText("$root\NOUVEAUTES.md") -replace "`r`n", "`n"
    $found = [regex]::Match($text, "(?ms)^## $([regex]::Escape($version))\n(.*?)(?=^## |\z)")
    if (-not $found.Success) { throw "Ajoutez une section « ## $version » dans NOUVEAUTES.md." }
    $Notes = $found.Groups[1].Value.Trim()
}
Write-Host "Pocket Torrent $version" -ForegroundColor Cyan

if ($env:TAURI_SIGNING_PRIVATE_KEY) {
    npx tauri build
    if ($LASTEXITCODE -ne 0) { throw "le build a échoué" }
}
else {
if (-not (Test-Path $KeyPath)) { throw "Clé de signature introuvable : $KeyPath" }
$secure = Read-Host "Mot de passe de la clé de signature" -AsSecureString
$bstr = [Runtime.InteropServices.Marshal]::SecureStringToBSTR($secure)
try {
    $env:TAURI_SIGNING_PRIVATE_KEY = Get-Content $KeyPath -Raw
    $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = [Runtime.InteropServices.Marshal]::PtrToStringBSTR($bstr)
    npx tauri build
    if ($LASTEXITCODE -ne 0) { throw "le build a échoué (mot de passe incorrect ?)" }
}
finally {
    # rien ne reste dans l'environnement ni en mémoire non gérée
    [Runtime.InteropServices.Marshal]::ZeroFreeBSTR($bstr)
    Remove-Item Env:TAURI_SIGNING_PRIVATE_KEY, Env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD -ErrorAction SilentlyContinue
}
}

$bundle = "src-tauri\target\release\bundle\nsis"
$installer = "PocketTorrent_${version}_x64-setup.exe"
$out = "src-tauri\target\release\publication\v$version"
New-Item -ItemType Directory -Force $out | Out-Null
Copy-Item "$bundle\Pocket Torrent_${version}_x64-setup.exe" "$out\$installer"
Copy-Item "$bundle\Pocket Torrent_${version}_x64-setup.exe.sig" "$out\$installer.sig"

$latest = [ordered]@{
    version   = $version
    notes     = $Notes
    pub_date  = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
    platforms = [ordered]@{
        "windows-x86_64" = [ordered]@{
            signature = (Get-Content "$out\$installer.sig" -Raw).Trim()
            url       = "https://github.com/$Repo/releases/download/v$version/$installer"
        }
    }
}
# UTF-8 sans BOM : l'updater lit du JSON strict
New-Item -ItemType Directory -Force "$out\notes" | Out-Null
[IO.File]::WriteAllText("$root\$out\notes\notes.md", $Notes, (New-Object Text.UTF8Encoding $false))
[IO.File]::WriteAllText("$root\$out\latest.json", ($latest | ConvertTo-Json -Depth 5), (New-Object Text.UTF8Encoding $false))

# calcul direct (.NET) : Get-FileHash manque quand Windows PowerShell est lancé depuis PowerShell 7
$sha = [Security.Cryptography.SHA256]::Create()
$stream = [IO.File]::OpenRead("$root\$out\$installer")
try { $hash = -join ($sha.ComputeHash($stream) | ForEach-Object { $_.ToString("x2") }) }
finally { $stream.Dispose(); $sha.Dispose() }
Write-Host "`nPrêt dans $out" -ForegroundColor Green
Write-Host "SHA-256 : $hash"
