@echo off
rem The race: National01, 4 riders, the player build, on whatever adapter Windows has.
set G=C:\OEM\g
set D=%APPDATA%\openmx
set O=\\host.lan\Data\out
if not exist %G% mkdir %G%
if not exist %G%\disc.iso copy /y \\host.lan\Data\disc.iso %G%\disc.iso
copy /y \\host.lan\Data\openmx.exe %G%\openmx.exe
ver
powershell -NoProfile -Command "Get-CimInstance Win32_VideoController | Format-List Name,DriverVersion,VideoModeDescription"
%G%\openmx.exe --version
echo start> %O%\start.txt
echo start %TIME%
%G%\openmx.exe %G%\disc.iso --track nat01 --race --race-bot --racers 4 --timings --seconds 60
echo exit %ERRORLEVEL% %TIME%
copy /y %D%\openmx-log.txt %O%\openmx-log.txt
echo end> %O%\end.txt
