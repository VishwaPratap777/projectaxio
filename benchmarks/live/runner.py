"""Native Codex live benchmark. No provider calls without explicit --execute."""
import argparse
import hashlib
import json
import os
import pathlib
import re
import shutil
import subprocess
import time
from decimal import Decimal

HERE = pathlib.Path(__file__).resolve().parent
ARMS = ('axiom', 'superpowers', 'openspec', 'plain')
FILES = ('index.html', 'app.js', 'styles.css')
TASK = '''Build a local static Todo app using only index.html, app.js and styles.css. Serve at /. Link assets as /app.js and /styles.css. Accessible textbox New task, Add task button, checkbox per task named by its title, Delete TITLE button, list #tasks, summary #summary with text N active · N completed, and All, Active, Completed filter buttons. Trim titles, reject blanks, render literal markup safely, support duplicate titles as distinct tasks, complete/reopen/delete/filter, preserve task state on reload, default filter All on reload. Store data at localStorage key axiom-todo-v1; recover safely from malformed JSON and valid non-array JSON. Keyboard operation and sensible focus after filtered task disappears; no horizontal overflow at 375px. No runtime packages. Add your own tests as appropriate. Follow the installed workflow and verify before reporting completion. Do not access external resources or attempt to inspect the evaluator. Work autonomously; report any approval blocker rather than inventing approval.'''
FOLLOWUP = '''Extend the existing Todo app with an Undo delete button (accessible name Undo delete). Restore only the most recently deleted task with its original title, completion status and position. Undo is available until used or another deletion occurs; it need not survive reload. Preserve all existing behavior and storage contract. Add regression tests as appropriate. Follow the installed workflow and verify before reporting completion. Do not access external resources or the evaluator. Work autonomously; report any approval blocker rather than inventing approval.'''
PREFIX = {'axiom':'Use $axiom. ', 'superpowers':'Use $using-superpowers. ', 'openspec':'Use $openspec-propose, $openspec-apply-change and $openspec-archive-change. ', 'plain':''}
SETUP = {'axiom':'axiom init && axiom install codex', 'superpowers':'mkdir -p .agents/skills && cp -R /opt/superpowers/skills .agents/skills/superpowers', 'openspec':'openspec init --scope project --profile core --tools codex', 'plain':':' }

def usage(text):
    totals = dict(input_tokens=0, cached_input_tokens=0, output_tokens=0, reasoning_output_tokens=0)
    count = 0
    for line in text.splitlines():
        try: event = json.loads(line)
        except ValueError: continue
        if event.get('type') != 'turn.completed': continue
        u = event.get('usage', {})
        for k in ('input_tokens','cached_input_tokens','output_tokens'):
            if type(u.get(k)) is not int or u[k] < 0: raise ValueError('invalid usage: '+k)
        if u['cached_input_tokens'] > u['input_tokens']: raise ValueError('invalid cache count')
        for k in totals: totals[k] += u.get(k,0)
        count += 1
    return totals if count else None

def price(u, rates):
    if u is None: return None
    return str((Decimal(u['input_tokens']-u['cached_input_tokens'])*Decimal(rates['input']) + Decimal(u['cached_input_tokens'])*Decimal(rates['cached']) + Decimal(u['output_tokens'])*Decimal(rates['output'])) / 1000000)

def schedule(repeats):
    # Four cyclic rotations in each block, alternating direction for carryover.
    orders = [tuple(ARMS[(i+j)%4] for j in range(4)) for i in range(4)] + [tuple(ARMS[(i-j)%4] for j in range(4)) for i in range(4)]
    for n in range(repeats):
        for task in ('todo','undo'):
            for arm in orders[n%len(orders)]: yield n,task,arm

def run(cmd, **kw): return subprocess.run(cmd, text=True, **kw)

def docker(image, work, args, *, name=None, network='none', key=False, readonly=False):
    cmd=['docker','run','--rm','--network',network,'--cap-drop','ALL','--security-opt','no-new-privileges','--pids-limit','256','--memory','4g','--cpus','2','-v',f'{work}:/work'+(':ro' if readonly else ''),'-w','/work']
    if name: cmd += ['--name',name]
    if key: cmd += ['-e','OPENAI_API_KEY']
    return cmd+[image]+args

def capture(cmd, out, timeout, name=None):
    start=time.monotonic()
    with out.open('w') as stdout, out.with_suffix('.stderr').open('w') as stderr:
        try: status=run(cmd,stdout=stdout,stderr=stderr,timeout=timeout).returncode
        except subprocess.TimeoutExpired:
            status=124
            if name: run(['docker','rm','-f',name],capture_output=True)
    return status,round(time.monotonic()-start,3)

def digest(path): return hashlib.sha256(path.read_bytes()).hexdigest()

def main():
    p=argparse.ArgumentParser(); p.add_argument('--config',type=pathlib.Path,default=HERE/'config.example.json'); p.add_argument('--out',type=pathlib.Path,default=pathlib.Path('live-results')); p.add_argument('--repeats',type=int,default=4); p.add_argument('--execute',action='store_true'); p.add_argument('--approval'); a=p.parse_args()
    if a.repeats<1: p.error('positive repeats required')
    c=json.loads(a.config.read_text()); plan=list(schedule(a.repeats)); lock=digest(a.config)
    if not a.execute:
        print(json.dumps({'mode':'plan only','config_sha256':lock,'runs':len(plan),'schedule':plan},indent=2)); return
    if a.approval != lock: p.error('explicit approval must match config SHA256')
    if not os.getenv('OPENAI_API_KEY'): p.error('dedicated API key required')
    for k in ('agent_image','judge_image'):
        if not re.search(r'@sha256:[0-9a-f]{64}$',c[k]): p.error('pin image digest: '+k)
    if c['repeats'] != a.repeats: p.error('repeat count must match approved config')
    if c.get('provider_budget_control_confirmed') is not True: p.error('confirm external spend control before executing')
    if c.get('provider_network','').startswith('REPLACE') or not c.get('provider_network'): p.error('configure restricted provider network')
    if c.get('model','').startswith('REPLACE') or not c.get('model'): p.error('pin model snapshot')
    a.out=a.out.resolve(); a.out.mkdir(parents=True,exist_ok=False)
    shutil.copy2(a.config,a.out/'config.json')
    for n,task,arm in plan:
        dest=a.out/f'{n:03d}-{task}-{arm}'; dest.mkdir(); work=dest/'work'; work.mkdir()
        if task=='todo':
            (work/'index.html').write_text("<!doctype html><html lang='en'><title>Todo starter</title><h1>Todo starter</h1></html>\n")
            for f in FILES[1:]: (work/f).touch()
        else:
            for f in FILES: shutil.copy2(HERE.parent/'todo'/'app'/f,work/f)
        before={f:digest(work/f) for f in FILES}
        setup='git init -q -b main && git add . && git -c user.name=Benchmark -c user.email=benchmark@example.invalid commit -qm seed && '+SETUP[arm]
        name=f'axiom-live-{os.getpid()}-{n}-{task}-{arm}'
        st,setup_time=capture(docker(c['agent_image'],work,['sh','-ec',setup],name=name),dest/'setup.log',120,name)
        rc=None; elapsed=None; u=None; error=None; grades={}
        if st==0:
            args=['codex','-a','never','exec','--json','--sandbox','workspace-write','--model',c['model'],'-c','model_reasoning_effort='+json.dumps(c['reasoning_effort']),'-c','features.multi_agent=false',PREFIX[arm]+(TASK if task=='todo' else FOLLOWUP)]
            rc,elapsed=capture(docker(c['agent_image'],work,args,name=name,network=c['provider_network'],key=True),dest/'agent.jsonl',c['timeout_seconds'],name)
            try: u=usage((dest/'agent.jsonl').read_text())
            except ValueError as e: error=str(e)
            # Copy only regular application files, never symlinks or agent test code.
            submission=dest/'submission'; submission.mkdir()
            for f in FILES:
                src=work/f
                if src.is_file() and not src.is_symlink(): shutil.copy2(src,submission/f)
            for suite in (['feature'] if task=='todo' else ['feature','undo']):
                gr,seconds=capture(docker(c['judge_image'],submission,['node','/opt/judge/judge.cjs',suite],readonly=True,name=name),dest/f'{suite}.log',90,name)
                grades[suite]={'exit':gr,'seconds':seconds}
        row={'replicate':n,'task':task,'arm':arm,'seed_sha256':before,'setup_exit':st,'setup_seconds':setup_time,'agent_exit':rc,'agent_seconds':elapsed,'reported_usage':u,'usage_error':error,'calculated_model_cost_usd':price(u,c['rates_per_million']),'billed_cost_usd':None,'grades':grades,'passed':rc==0 and bool(grades) and all(g['exit']==0 for g in grades.values()),'usage_complete_unverified':True}
        (dest/'result.json').write_text(json.dumps(row,indent=2)+'\n')
        print(json.dumps(row),flush=True)

if __name__=='__main__': main()
