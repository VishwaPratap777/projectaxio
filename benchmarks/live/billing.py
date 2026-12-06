"""Join provider billing export evidence to runs; never invent missing charges."""
import argparse,csv,json,pathlib,decimal,hashlib

def main():
    p=argparse.ArgumentParser();p.add_argument('results',type=pathlib.Path);p.add_argument('mapping',type=pathlib.Path);p.add_argument('provider_export',type=pathlib.Path);a=p.parse_args()
    # Mapping is a reviewed allocation derived from original provider export, not a provider API.
    evidence=hashlib.sha256(a.provider_export.read_bytes()).hexdigest(); rows={}
    with a.mapping.open(newline='') as f:
        for r in csv.DictReader(f):
            if r['run_id'] in rows: raise ValueError('duplicate run allocation')
            if not r['provider_project_or_request_ids'].strip(): raise ValueError('missing source identifiers')
            d=decimal.Decimal(r['billed_cost_usd'])
            if not d.is_finite() or d<0: raise ValueError('invalid billing amount')
            rows[r['run_id']]=r
    paths={x.parent.name:x for x in a.results.glob('*/result.json')}
    if set(rows)-set(paths): raise ValueError('unknown run allocation')
    joined=[]
    for key,path in sorted(paths.items()):
        r=json.loads(path.read_text());r['run_id']=key
        if key in rows:
            r['billed_cost_usd']=rows[key]['billed_cost_usd'];r['billing_evidence']={'export_sha256':evidence,'allocation':rows[key],'status':'operator-reconciled; not independently validated'}
        joined.append(r)
    print(json.dumps(joined,indent=2))
if __name__=='__main__':main()
