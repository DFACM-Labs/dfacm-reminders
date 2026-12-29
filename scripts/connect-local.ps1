$ErrorActionPreference = 'Stop'
$pythonTool = (Get-Command python.exe -ErrorAction Stop).Source
$ghTool = (Get-Command gh.exe -ErrorAction Stop).Source
& $pythonTool -I -c 'import sys; raise SystemExit(0 if sys.version_info >= (3,11) else 1)'
if ($LASTEXITCODE -ne 0) { throw '需要 Python 3.11 或更新版本。' }
$codexTool = Get-Command codex -ErrorAction SilentlyContinue
$settings = @{ python = $pythonTool; gh = $ghTool; codex = if ($codexTool) { $codexTool.Source } else { $null } }
foreach ($name in @('patchlyra.runtime.json', 'pr-reader.runtime.json')) {
    [IO.File]::WriteAllText((Join-Path $PSScriptRoot $name), ($settings | ConvertTo-Json), [Text.UTF8Encoding]::new($false))
}
Write-Output '本机工具路径已保存。请确认已运行 gh auth login，再重新打开 Patchlyra。'
