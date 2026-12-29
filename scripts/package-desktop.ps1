param(
    [Alias('PrReaderSource')][string]$PatchlyraSource = (Join-Path $PSScriptRoot '../../github-maintainer-agent'),
    [string]$Python = 'python',
    [switch]$SkipBuild
)
$ErrorActionPreference = 'Stop'
$repoRoot = Split-Path $PSScriptRoot -Parent
Push-Location $repoRoot
try {
    if (-not $SkipBuild) {
        cargo build --locked --release --bins
        if ($LASTEXITCODE -ne 0) { throw '桌面程序构建失败。' }
        cargo run --locked --release --example package
        if ($LASTEXITCODE -ne 0) { throw '程序资源打包失败。' }
    }
    $manifest = Get-Content -LiteralPath Cargo.toml -Raw
    $version = [regex]::Match($manifest, '(?m)^version = "([^"]+)"').Groups[1].Value
    $output = Join-Path $repoRoot "target/desktop-distributions/v$version"
    New-Item -ItemType Directory -Path $output -Force | Out-Null
    $hashes = @()
    foreach ($product in @(
        @{ Name = 'DFACM-Reminders'; Doc = 'DFACM'; Exe = 'DFACM-Reminders-x64.exe' },
        @{ Name = 'Patchlyra'; Doc = 'Patchlyra'; Exe = 'Patchlyra-x64.exe' },
        @{ Name = 'Codex-Progress'; Doc = 'Codex-Progress'; Exe = 'Codex-Progress-x64.exe' }
    )) {
        $folder = Join-Path $output $product.Name
        New-Item -ItemType Directory -Path $folder -Force | Out-Null
        Copy-Item -LiteralPath (Join-Path 'target/release' $product.Exe) -Destination $folder -Force
        Copy-Item -LiteralPath "docs/products/$($product.Doc).md" -Destination (Join-Path $folder '使用说明.md') -Force
        Copy-Item -LiteralPath THIRD_PARTY_NOTICES.txt -Destination $folder -Force
        $files = @($product.Exe, '使用说明.md', 'THIRD_PARTY_NOTICES.txt')
        if (Test-Path -LiteralPath 'target/release/WebView2Loader.dll') {
            Copy-Item -LiteralPath 'target/release/WebView2Loader.dll' -Destination $folder -Force
            $files += 'WebView2Loader.dll'
        }
        if ($product.Name -eq 'Patchlyra') {
            & $Python (Join-Path $PatchlyraSource 'scripts/build_reminders.py') $folder --portable
            if ($LASTEXITCODE -ne 0) { throw 'Patchlyra 组件构建失败。' }
            Copy-Item -LiteralPath scripts/connect-local.ps1 -Destination (Join-Path $folder '连接本机.ps1') -Force
            Copy-Item -LiteralPath (Join-Path $PatchlyraSource 'LICENSE') -Destination (Join-Path $folder 'Patchlyra-LICENSE.txt') -Force
            $files += @('patchlyra.pyz', 'pr-reader.pyz', '连接本机.ps1', 'Patchlyra-LICENSE.txt')
        }
        # Package an explicit file list: never include local paths, databases or account data.
        $bundleFiles = @($files | ForEach-Object { Join-Path $folder $_ })
        $zip = Join-Path $output "$($product.Name)-v$version-win-x64.zip"
        Compress-Archive -LiteralPath $bundleFiles -DestinationPath $zip -Force
        $hashes += ((Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash.ToLowerInvariant() + '  ' + [IO.Path]::GetFileName($zip))
        Write-Output $zip
    }
    $hashes | Set-Content -LiteralPath (Join-Path $output 'SHA256SUMS.txt') -Encoding ascii
} finally { Pop-Location }
