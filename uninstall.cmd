@echo off
REM agy-kit one-click revert: stop the injector and restore your original Antigravity shortcut.
setlocal
set "AKIT=%~dp0akit.exe"
"%AKIT%" stop
"%AKIT%" uninstall
echo.
echo Restored. Antigravity now launches exactly as Google shipped it.
echo (Optional) remove settings/cache/logs:  del /q "%%APPDATA%%\agy-kit"
echo.
pause
