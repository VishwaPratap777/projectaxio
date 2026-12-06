import argparse,json,pathlib,statistics,decimal,collections
p=argparse.ArgumentParser();p.add_argument('results',type=pathlib.Path);a=p.parse_args()
rows=json.loads(a.results.read_text()) if a.results.is_file() else [json.loads(x.read_text()) for x in a.results.glob('*/result.json')]
groups=collections.defaultdict(list)
for r in rows: groups[(r['task'],r['arm'])].append(r)
for (task,arm),rs in sorted(groups.items()):
    def med(values): return statistics.median(values) if values else None
    good=[r for r in rs if r['passed']]; usage=[r['reported_usage'] for r in rs if r['reported_usage'] is not None]; billed=[decimal.Decimal(r['billed_cost_usd']) for r in rs if r['billed_cost_usd'] is not None]
    print(json.dumps({'task':task,'arm':arm,'attempts':len(rs),'passed':len(good),'setup_failures':sum(r['setup_exit']!=0 for r in rs),'usage_samples':len(usage),'median_reported_input':med([u['input_tokens'] for u in usage]),'median_reported_cached':med([u['cached_input_tokens'] for u in usage]),'median_reported_output':med([u['output_tokens'] for u in usage]),'median_agent_seconds':med([r['agent_seconds'] for r in rs if r['agent_seconds'] is not None]),'regression_suite_passes':sum(r['grades'].get('feature',{}).get('exit')==0 for r in rs),'billed_samples':len(billed),'total_billed_usd':str(sum(billed)) if len(billed)==len(rs) else None,'billed_cost_per_success_usd':str(sum(billed)/len(good)) if good and len(billed)==len(rs) else None}))
