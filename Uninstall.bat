@echo off
rmdir /s /q "%LOCALAPPDATA%\Taccvis"
del "%USERPROFILE%\Desktop\Taccvis.lnk" "%APPDATA%\Microsoft\Windows\Start Menu\Programs\Taccvis.lnk" 2>nul
echo Taccvis removed.
pause
