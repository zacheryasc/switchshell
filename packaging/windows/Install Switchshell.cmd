@echo off
"%~dp0switchshell.exe" install-service
if errorlevel 1 pause
