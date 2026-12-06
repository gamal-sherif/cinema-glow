#!/usr/bin/env python3
"""Measure real player process CPU/RSS; command arguments are supplied explicitly."""
import argparse, json, subprocess, time, statistics, platform, pathlib
import psutil
p=argparse.ArgumentParser(); p.add_argument('--label',required=True); p.add_argument('--output',type=pathlib.Path,required=True); p.add_argument('--seconds',type=float,default=30); p.add_argument('command',nargs=argparse.REMAINDER); a=p.parse_args()
command=a.command[1:] if a.command[:1]==['--'] else a.command
if not command or a.seconds<3: p.error('provide a player command and at least 3 seconds')
a.output.parent.mkdir(parents=True,exist_ok=True); log=a.output.with_suffix('.log'); cpu=[]; rss=[]
with log.open('w') as stream:
    child=subprocess.Popen(command,stdout=stream,stderr=subprocess.STDOUT); process=psutil.Process(child.pid); process.cpu_percent(None); start=time.monotonic()
    try:
        while child.poll() is None and time.monotonic()-start<a.seconds:
            time.sleep(1)
            try:
                if child.poll() is not None: break
                cpu.append(process.cpu_percent(None)); rss.append(process.memory_info().rss/1048576)
            except psutil.NoSuchProcess: break
    finally:
        if child.poll() is None:
            child.terminate()
            try: child.wait(timeout=5)
            except subprocess.TimeoutExpired: child.kill(); child.wait()
if not cpu: raise SystemExit('No playback samples collected; inspect '+str(log))
report={'label':a.label,'platform':platform.platform(),'logical_cpus':psutil.cpu_count(),'command':command,'samples':len(cpu),'duration_seconds':round(time.monotonic()-start,2),'cpu_percent_one_logical_core_100_mean':statistics.mean(cpu),'cpu_percent_peak':max(cpu),'rss_mib_mean':statistics.mean(rss),'rss_mib_peak':max(rss),'exit_code':child.returncode,'log':str(log)}
a.output.write_text(json.dumps(report,indent=2)+'\n'); print(json.dumps(report,indent=2))
