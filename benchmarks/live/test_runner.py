import json
import unittest
from collections import Counter
from runner import usage,price,schedule

class Harness(unittest.TestCase):
    def test_usage(self):
        e={'type':'turn.completed','usage':{'input_tokens':100,'cached_input_tokens':20,'output_tokens':10,'reasoning_output_tokens':3}}
        u=usage(json.dumps(e)); self.assertEqual(u['input_tokens'],100);self.assertEqual(u['reasoning_output_tokens'],3)
        self.assertEqual(price(u,{'input':'1','cached':'0.1','output':'5'}),'0.000132')
    def test_missing(self): self.assertIsNone(usage('{"type":"turn.failed"}'))
    def test_invalid(self):
        with self.assertRaises(ValueError): usage('{"type":"turn.completed","usage":{"input_tokens":2,"cached_input_tokens":3,"output_tokens":1}}')
    def test_balance(self):
        rows=list(schedule(4)); self.assertEqual(len(rows),32)
        for task in ('todo','undo'):
            arms=[a for _,t,a in rows if t==task]
            for offset in range(4): self.assertEqual(set(Counter(arms[offset::4]).values()),{1})
    def test_no_double_reasoning(self):
        u={'input_tokens':0,'cached_input_tokens':0,'output_tokens':100,'reasoning_output_tokens':90}
        self.assertEqual(price(u,{'input':'1','cached':'1','output':'1'}),'0.0001')
if __name__=='__main__':unittest.main()
