@echo off
rem Register .md file association for mdpeek (current user, no admin needed).
rem Run this from anywhere; it locates mdpeek.exe next to this script's parent dir.
setlocal
set "EXE=%~dp0..\mdpeek.exe"
if not exist "%EXE%" set "EXE=%~dp0..\target\release\mdpeek.exe"
if not exist "%EXE%" set "EXE=%~dp0mdpeek.exe"
if not exist "%EXE%" (
  echo mdpeek.exe not found. Build it first ^(cargo build --release^) or put mdpeek.exe next to this script.
  exit /b 1
)
for %%I in ("%EXE%") do set "EXE=%%~fI"
echo Registering .md -^> %EXE%
reg add "HKCU\Software\Classes\.md" /ve /d "mdpeek.md" /f >nul
reg add "HKCU\Software\Classes\mdpeek.md" /ve /d "Markdown Document" /f >nul
reg add "HKCU\Software\Classes\mdpeek.md\DefaultIcon" /ve /d "\"%EXE%\",0" /f >nul
reg add "HKCU\Software\Classes\mdpeek.md\shell\open\command" /ve /d "\"%EXE%\" \"%%1\"" /f >nul
echo Done. Double-clicking .md files now opens them in mdpeek.
echo To undo, run: reg delete "HKCU\Software\Classes\.md" /f ^& reg delete "HKCU\Software\Classes\mdpeek.md" /f
