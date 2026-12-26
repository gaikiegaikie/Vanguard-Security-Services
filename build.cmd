@echo off
rem Builds EliteSecurity.asi and ElitePhone.asi (Rust, MSVC). Run from a "x64 Native Tools Command Prompt for VS 2022", or set
rem VCVARS to your vcvars64.bat. Paths of the machine it is built on are left out of the binary.
if defined VCVARS call "%VCVARS%" >nul
cd /d %~dp0
set RUSTFLAGS=--remap-path-prefix=%USERPROFILE%\.cargo\registry\src=crates --remap-path-prefix=%CD%=persistent-bodyguard
cargo build --locked --release || exit /b 1
copy /y target\release\persistent_bodyguards.dll target\release\EliteSecurity.asi >nul || exit /b 1
cl /nologo /std:c++17 /O2 /MT /LD /Ibridge bridge\security.cpp /Fotarget\release\security.obj /link /IMPLIB:target\release\ElitePhone.lib /OUT:target\release\ElitePhone.asi || exit /b 1
echo Built EliteSecurity.asi and ElitePhone.asi
