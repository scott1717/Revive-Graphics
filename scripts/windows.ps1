$ErrorActionPreference = "Stop"
$arguments = $args
Push-Location (Join-Path $PSScriptRoot '..')
try {
    if (Get-Command python -ErrorAction SilentlyContinue) {
        & python scripts/desktop.py windows @arguments
    } else {
        & py -3 scripts/desktop.py windows @arguments
    }
    $status = $LASTEXITCODE
} finally {
    Pop-Location
}
exit $status
