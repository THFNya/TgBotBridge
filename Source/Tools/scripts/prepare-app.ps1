param(
    [ValidateSet("debug", "release")]
    [string]$Configuration = "release"
)

$ErrorActionPreference = "Stop"
$root = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
$app = Join-Path $root "App"
$tools = Join-Path $root "Tools"
$dl = Join-Path $tools "dl"
$build = Join-Path $tools "build"

function Copy-Tree($src, $dst) {
    if (!(Test-Path $src)) { return }
    New-Item -ItemType Directory -Force -Path $dst | Out-Null
    Get-ChildItem -LiteralPath $src -Force | ForEach-Object {
        $to = Join-Path $dst $_.Name
        if ($_.PSIsContainer) {
            Copy-Tree $_.FullName $to
        } else {
            Copy-Item -LiteralPath $_.FullName -Destination $to -Force
        }
    }
}

function Extract-Zip($zip, $dst) {
    New-Item -ItemType Directory -Force -Path $dst | Out-Null
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    [System.IO.Compression.ZipFile]::ExtractToDirectory($zip, $dst)
}

Write-Host "Preparing App in $app"
New-Item -ItemType Directory -Force -Path $app | Out-Null
New-Item -ItemType Directory -Force -Path (Join-Path $app "data") | Out-Null
New-Item -ItemType Directory -Force -Path (Join-Path $app "licenses") | Out-Null
$oldComponents = Join-Path $app "components"
if (Test-Path $oldComponents) { Remove-Item -Recurse -Force $oldComponents }

$stage = Join-Path $build "app-stage"
if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
$components = Join-Path $stage "components"
New-Item -ItemType Directory -Force -Path $components | Out-Null

# ---- executable ----
$exeName = "tgbotbridge.exe"
$exeSrc = Join-Path $tools "src\app\target\x86_64-pc-windows-gnu\$Configuration\$exeName"
if (!(Test-Path $exeSrc)) {
    throw "Executable not found: $exeSrc. Run cargo build first."
}
Copy-Item -LiteralPath $exeSrc -Destination (Join-Path $app "TgBotBridge.exe") -Force

# ---- tg-ws-proxy runtime ----
$tgwsSrc = Join-Path $tools "src\tg-ws-proxy"
$tgwsDst = Join-Path $components "tgws"
$appDst = Join-Path $tgwsDst "app"
$pyDst = Join-Path $tgwsDst "python"
New-Item -ItemType Directory -Force -Path $tgwsDst | Out-Null
New-Item -ItemType Directory -Force -Path $appDst | Out-Null

Copy-Tree (Join-Path $tgwsSrc "proxy") (Join-Path $appDst "proxy")
Copy-Tree (Join-Path $tgwsSrc "utils") (Join-Path $appDst "utils")
Get-ChildItem -Path $appDst -Recurse -Directory -Filter "__pycache__" -ErrorAction SilentlyContinue | Remove-Item -Recurse -Force

$tgwsVersion = "0.0.0"
$initFile = Join-Path $tgwsSrc "proxy\__init__.py"
if (Test-Path $initFile) {
    $m = Select-String -Path $initFile -Pattern '__version__\s*=\s*"([^"]+)"'
    if ($m) { $tgwsVersion = $m.Matches[0].Groups[1].Value }
}
Set-Content -Path (Join-Path $appDst "VERSION") -Value $tgwsVersion -Encoding ASCII
Copy-Item -LiteralPath (Join-Path $tgwsSrc "LICENSE") -Destination (Join-Path $app "licenses\tg-ws-proxy-LICENSE.txt") -Force

# ---- Bot API bridge (botproxybridge) ----
$botSrc = Join-Path $tools "src\thirdparty\botproxybridge"
$botDst = Join-Path $components "botbridge"
if (Test-Path $botSrc) {
    if (Test-Path $botDst) { Remove-Item -Recurse -Force $botDst }
    New-Item -ItemType Directory -Force -Path $botDst | Out-Null
    Copy-Tree (Join-Path $botSrc "app") (Join-Path $botDst "app")
    Get-ChildItem -Path (Join-Path $botDst "app") -Recurse -Directory -Filter "__pycache__" -ErrorAction SilentlyContinue | Remove-Item -Recurse -Force
    Set-Content -Path (Join-Path $botDst "VERSION") -Value "1.0.0" -Encoding ASCII
    Set-Content -Path (Join-Path $botDst "SOURCE_URL") -Value "https://github.com/argentezzy/botproxybridge" -Encoding ASCII
    Copy-Item -LiteralPath (Join-Path $botSrc "LICENSE") -Destination (Join-Path $app "licenses\botproxybridge-LICENSE.txt") -Force
}

$preparedPython = Join-Path $build "python-embed"
$needPython = !(Test-Path (Join-Path $pyDst "python.exe")) -or !(Test-Path (Join-Path $pyDst "Lib\site-packages\telethon"))
if ($needPython) {
    if (Test-Path $pyDst) { Remove-Item -Recurse -Force $pyDst }
    if (Test-Path $preparedPython) {
        Write-Host "Copying prepared embedded Python"
        Copy-Tree $preparedPython $pyDst
    } else {
        Write-Host "Extracting embedded Python and wheels"
        Extract-Zip (Join-Path $dl "python-embed.zip") $pyDst
        $site = Join-Path $pyDst "Lib\site-packages"
        New-Item -ItemType Directory -Force -Path $site | Out-Null
        Add-Type -AssemblyName System.IO.Compression.FileSystem
        Get-ChildItem (Join-Path $dl "wheels\*.whl") | ForEach-Object {
            try { [System.IO.Compression.ZipFile]::ExtractToDirectory($_.FullName, $site) } catch { }
        }
        $pyaesTar = Get-ChildItem (Join-Path $dl "wheels\pyaes-*.tar.gz") -ErrorAction SilentlyContinue | Select-Object -First 1
        if ($pyaesTar) {
            $tmp = Join-Path $build "pyaes-extract"
            if (Test-Path $tmp) { Remove-Item -Recurse -Force $tmp }
            New-Item -ItemType Directory -Force -Path $tmp | Out-Null
            tar.exe -xzf $pyaesTar.FullName -C $tmp
            $pyaesDir = Get-ChildItem $tmp -Directory | Select-Object -First 1
            if ($pyaesDir) {
                Copy-Item (Join-Path $pyaesDir.FullName "pyaes") (Join-Path $site "pyaes") -Recurse -Force
            }
        }
        $pth = Get-ChildItem (Join-Path $pyDst "python*._pth") | Select-Object -First 1
        Set-Content -Path $pth.FullName -Encoding ASCII -Value @(
            "python312.zip",
            ".",
            "Lib\site-packages",
            "..\app",
            "import site"
        )
    }
}

# ---- bundle components into one zip ----
$zipPath = Join-Path $app "components.zip"
if (Test-Path $zipPath) { Remove-Item -LiteralPath $zipPath -Force }
Get-ChildItem -Path $components -Recurse -Directory -Filter "__pycache__" -ErrorAction SilentlyContinue | Remove-Item -Recurse -Force
Get-ChildItem -Path $components -Recurse -File -Include "*.pyc","*.pyo" -ErrorAction SilentlyContinue | Remove-Item -Force
Add-Type -AssemblyName System.IO.Compression.FileSystem
[System.IO.Compression.ZipFile]::CreateFromDirectory(
    $stage,
    $zipPath,
    [System.IO.Compression.CompressionLevel]::Optimal,
    $false
)
Remove-Item -Recurse -Force $stage

# ---- docs ----
$docsDst = Join-Path $app "Docs"
if (Test-Path $docsDst) { Remove-Item -Recurse -Force $docsDst }
Copy-Tree (Join-Path $root "Docs") $docsDst

Write-Host ""
Write-Host "App ready:"
Write-Host "  exe:        $app\TgBotBridge.exe"
Write-Host "  bundle:     $zipPath"
Write-Host "  tg-ws-proxy:$tgwsVersion"
Write-Host "  size:       $([math]::Round(((Get-ChildItem $app -Recurse -File | Measure-Object Length -Sum).Sum / 1MB), 1)) MB"
