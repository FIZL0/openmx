#!/usr/bin/env python3
"""R87: take dump.py's "ShowAdvancedSettings" back out of copy 2's ini (PCSX2 writes its settings out
as it closes, after dump.py had put the file back). Run with the copy stopped."""
INI = '/home/rycs/runs/openmx/pcsx2/s2/PCSX2/inis/PCSX2.ini'
text = open(INI).read()
open(INI, 'w').write(text.replace('ShowAdvancedSettings = true\n', ''))
