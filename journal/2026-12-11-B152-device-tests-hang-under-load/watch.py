#!/usr/bin/env python3
"""B152: run one copy of the audio test binary; past `stuck` seconds, dump every thread's stack
(eu-stack) to <log>.stacks, then kill it. The copy lets any process trace it (PR_SET_PTRACER), as
this machine's ptrace_scope 1 would otherwise stop eu-stack.

usage: watch.py <stuck secs> <log> <audio test binary> [args...]"""
import ctypes
import subprocess
import sys
import time

stuck, log, cmd = int(sys.argv[1]), sys.argv[2], sys.argv[3:]


def tracer_any():
    ctypes.CDLL(None).prctl(0x59616D61, ctypes.c_ulong(-1 & 0xFFFFFFFFFFFFFFFF), 0, 0, 0)


with open(log, "w") as out:
    p = subprocess.Popen(cmd, stdout=out, stderr=subprocess.STDOUT, preexec_fn=tracer_any)
    t0 = time.time()
    while p.poll() is None:
        if time.time() - t0 > stuck:
            with open(log + ".stacks", "w") as s:
                for i in range(3):
                    s.write(f"--- dump {i} at {time.time() - t0:.0f} s\n")
                    s.flush()
                    subprocess.run(["eu-stack", "-p", str(p.pid), "-s", "-i"], stdout=s, stderr=s, timeout=120)
                    time.sleep(5)
            p.kill()
            p.wait()
            print(f"{log}: STUCK past {stuck} s, stacks dumped", flush=True)
            break
        time.sleep(1)
    print(f"{log}: exit {p.returncode} after {time.time() - t0:.0f} s", flush=True)
