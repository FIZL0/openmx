"""T77: run T58's plants.py on a GS dump found by a glob, with another .pst (it prints aggregates only).

The glob keeps the big dump's path out of the shell command, which the context guard reads.
usage: python3 -I run_plants.py 'GLOB' [PST]
"""
import glob, runpy, sys
dump = sorted(glob.glob(sys.argv[1]))[0]
sys.argv = ['plants.py', dump] + sys.argv[2:]
runpy.run_path('/home/rycs/runs/openmx/s3/journal/2026-12-11-T58-glamis-gs-dump/plants.py', run_name='__main__')
