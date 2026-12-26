@echo off
if defined VCVARS call "%VCVARS%" >nul
cd /d "%~dp0"
if not exist target\mock mkdir target\mock
cl /nologo /std:c++17 /O2 /MT /LD /Ibridge bridge\test_host.cpp /Fotarget\mock\test_host.obj /link /IMPLIB:target\mock\test.lib /OUT:target\mock\vise_core.dll || exit /b 1
cargo test --locked --release simulated_checkout -- --ignored
