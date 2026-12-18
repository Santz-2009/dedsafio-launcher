@echo off
echo Instalando dependencias...
call npm install
echo Compilando launcher (.exe / .msi)...
call npm run tauri build
echo Listo! Revisa src-tauri\target\release\bundle\
pause
