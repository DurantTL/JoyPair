# Run in x64 Developer PowerShell with Rust MSVC and Windows SDK installed.
$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot
try {
    if (-not (Get-Command fxc.exe -ErrorAction SilentlyContinue)) {
        $bin = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10\bin'
        $fxc = Get-ChildItem "$bin\10.*\x64\fxc.exe" -File -ErrorAction SilentlyContinue |
            Sort-Object FullName -Descending | Select-Object -First 1
        if (-not $fxc) { throw 'Missing x64 fxc.exe. Install Windows SDK 10.0.26100 or add fxc.exe to PATH.' }
        $env:Path = "$($fxc.DirectoryName);$env:Path"
    }
    cargo test --locked
    if ($LASTEXITCODE -ne 0) { throw 'Locked tests failed.' }
    cargo build --locked --release --bins
    if ($LASTEXITCODE -ne 0) { throw 'Release build failed.' }
    Write-Host 'Built target\release\joypair.exe and joypair-cli.exe. See CHARGE-TEST.md to opt in.'
} finally {
    Pop-Location
}
