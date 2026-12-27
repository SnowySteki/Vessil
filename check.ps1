# Fast project check: formatting, linter (warnings as errors), and unit tests.
$ErrorActionPreference = "Stop"

Write-Host "==> Checking code formatting (cargo fmt)..." -ForegroundColor Cyan
cargo fmt --all -- --check
if ($LASTEXITCODE -ne 0) {
    Write-Host "Formatting check failed. Run 'cargo fmt --all' to fix." -ForegroundColor Red
    exit $LASTEXITCODE
}

Write-Host "==> Running linter (cargo clippy, warnings as errors)..." -ForegroundColor Cyan
cargo clippy --workspace --all-targets -- -D warnings
if ($LASTEXITCODE -ne 0) {
    Write-Host "Clippy check failed." -ForegroundColor Red
    exit $LASTEXITCODE
}

Write-Host "==> Running unit tests (cargo test)..." -ForegroundColor Cyan
cargo test --workspace
if ($LASTEXITCODE -ne 0) {
    Write-Host "Tests failed." -ForegroundColor Red
    exit $LASTEXITCODE
}

Write-Host "==> All checks passed!" -ForegroundColor Green
