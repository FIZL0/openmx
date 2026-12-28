#!/bin/bash
# T107: race.py with the kit's modules and copy 9's settings.  bash race.sh OUT.csv SECONDS MODE ...
export KIT_CONFIG=$(cd "$(dirname "$0")" && pwd)/kit.toml KIT_PCSX2=9 PYTHONPATH=/home/rycs/repos/ps2-decomp-kit PYTHONDONTWRITEBYTECODE=1
exec timeout 600 python3 "$(dirname "$0")/race.py" "$@"
