@echo off
cd /d "%~dp0"
node scripts\desktop-demo.mjs
if errorlevel 1 pause
