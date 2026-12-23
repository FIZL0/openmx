@echo off
set G=C:\Users\runner\t96\Games
set D=C:\Users\runner\AppData\Roaming\openmx
set L=C:\Users\runner\t96\logs
mkdir %L%
taskkill /im openmx.exe >NUL
ping -n 4 127.0.0.1 >NUL
taskkill /f /im openmx.exe >NUL 2>&1
copy %D%\openmx-log.txt %L%\1-drop.txt >NUL
schtasks /run /tn openmx-t96-click >NUL
ping -n 13 127.0.0.1 >NUL
taskkill /im openmx.exe >NUL
ping -n 4 127.0.0.1 >NUL
taskkill /f /im openmx.exe >NUL 2>&1
copy %D%\openmx-log.txt %L%\2-double-click.txt >NUL
copy %D%\openmx-log-previous.txt %L%\2-previous.txt >NUL
%G%\openmx.exe --headless --no-sound --menu --screen photo --frames 40 --photo-at 30 >NUL 2>&1
copy %D%\openmx-log.txt %L%\3-photo.txt >NUL
%G%\openmx.exe --headless --no-sound --mods %D%\mods --track free09 --frames 5 >NUL 2>&1
copy %D%\openmx-log.txt %L%\4-ride.txt >NUL
%G%\openmx.exe --headless --play %G%\no.tape --track free09 >NUL 2>&1
copy %D%\openmx-log.txt %L%\5-no-tape.txt >NUL
%G%\openmx.exe c:/users/RUNNER/t96/Games/gone.iso --headless --track free09 --frames 5 >NUL 2>&1
copy %D%\openmx-log.txt %L%\6-no-disc.txt >NUL
%G%\openmx.exe %G%\MX.iso --where > %L%\7-where-terminal.out 2>&1
echo == whole user folder in the logs:
findstr /i /n "users runner" %L%\*.txt
echo == end
for %%f in (%L%\*.txt) do @echo == %%~nxf & type %%f
echo == where
type %L%\7-where-terminal.out
