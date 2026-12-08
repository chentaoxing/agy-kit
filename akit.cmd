@echo off
REM akit.cmd — run the agy-kit CLI from this folder without installing anything.
REM usage: akit <command>   (e.g. akit install, akit locales zh-CN, akit doctor)
"%~dp0akit.exe" %*
