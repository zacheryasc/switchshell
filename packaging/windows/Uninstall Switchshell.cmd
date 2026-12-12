@echo off
"%~dp0switchshell.exe" uninstall-service
if errorlevel 1 pause
