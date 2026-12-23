@echo off
rem Runs in the VM's desktop session: takes job.cmd from the shared folder, runs it, puts its log back.
echo up> \\host.lan\Data\out\up.txt
:l
if not exist \\host.lan\Data\job.cmd goto w
copy /y \\host.lan\Data\job.cmd C:\OEM\job.cmd >NUL
del \\host.lan\Data\job.cmd
call C:\OEM\job.cmd > C:\OEM\job.log 2>&1
copy /y C:\OEM\job.log \\host.lan\Data\out\job.log >NUL
:w
ping -n 3 127.0.0.1 >NUL
goto l
