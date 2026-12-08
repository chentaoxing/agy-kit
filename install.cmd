@echo off
REM agy-kit one-click setup.
REM 1) Repoints your Antigravity shortcut so a normal double-click launches with the overlay.
REM 2) Starts Antigravity now with the overlay attached (Chinese by default).
REM Nothing is written into Antigravity itself; run uninstall.cmd to revert.
setlocal
set "AKIT=%~dp0akit.exe"

echo [1/2] Repointing your Antigravity shortcut...
"%AKIT%" install
echo.

echo [2/2] Launching Antigravity with the overlay...
"%AKIT%" start || "%AKIT%" start --restart
echo.

echo Done. From now on, double-clicking your Antigravity shortcut opens it with the overlay.
echo Switch language anytime:  akit.cmd locales zh-CN   (or the Interface language row inside Settings).
echo To revert everything:      uninstall.cmd
echo.
pause
