# Compila o wallrot e põe o exe ao lado do pastas.txt, onde a tarefa agendada espera.
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
cargo build --release
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
Copy-Item "$PSScriptRoot\target\release\wallrot.exe" "$PSScriptRoot\wallrot.exe" -Force
"ok: $PSScriptRoot\wallrot.exe"
