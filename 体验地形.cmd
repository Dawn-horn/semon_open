@echo off
cd /d "%~dp0"
cargo run --example render_demo -- %*
if errorlevel 1 pause
