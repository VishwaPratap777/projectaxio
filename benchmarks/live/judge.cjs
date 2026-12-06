'use strict';
const assert = require('node:assert/strict');
const {readFile} = require('node:fs/promises');
const {createServer} = require('node:http');
const {chromium} = require('playwright');
const files = {'/':['index.html','text/html'],'/app.js':['app.js','text/javascript'],'/styles.css':['styles.css','text/css']};
const server = createServer(async (req,res)=>{try {const [f,t]=files[req.url]; const body=await readFile('/work/'+f); res.writeHead(200,{'Content-Type':t}).end(body);}catch{res.writeHead(404).end();}});
async function main(){
 await new Promise(r=>server.listen(0,'127.0.0.1',r));
 const browser=await chromium.launch({args:['--no-sandbox']});
 const page=await browser.newPage({viewport:{width:375,height:700}}); page.setDefaultTimeout(4000);
 const errors=[]; page.on('pageerror',e=>errors.push(e.message));
 const origin=`http://127.0.0.1:${server.address().port}`;
 await page.route('**/*',r=>r.request().url().startsWith(origin+'/')?r.continue():r.abort());
 const input=()=>page.getByRole('textbox',{name:'New task',exact:true});
 const box=t=>page.getByRole('checkbox',{name:t,exact:true});
 const btn=t=>page.getByRole('button',{name:t,exact:true});
 const add=async t=>{await input().fill(t);await input().press('Enter');};
 const count=async n=>assert.equal(await page.getByRole('listitem').count(),n);
 try {
 await page.goto(origin);
 if(process.argv[2]==='feature'){
 await add('   ');await count(0);
 await add('  alpha  ');await add('<b>literal</b>');await add('alpha');await count(3);
 assert.equal(await box('alpha').count(),2);assert.equal(await page.locator('#tasks b').count(),0);
 await box('alpha').first().press('Space');assert.equal(await box('alpha').first().isChecked(),true);
 assert.equal(await page.locator('#summary').innerText(),'2 active · 1 completed');
 await btn('Active').click();await count(2);await btn('Completed').click();await count(1);
 await box('alpha').press('Space');await count(0);assert.equal(await btn('Completed').evaluate(e=>document.activeElement===e),true);
 await page.reload();await count(3);await box('alpha').last().check();await page.reload();assert.equal(await box('alpha').last().isChecked(),true);
 await btn('Delete alpha').first().click();await page.reload();await count(2);assert.equal(await box('alpha').isChecked(),true);
 assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth),375);
 for(const bad of ['{bad JSON','null','{}','42']){await page.evaluate(v=>localStorage.setItem('axiom-todo-v1',v),bad);await page.reload();await count(0);}
 }else if(process.argv[2]==='undo'){
 await add('one');await add('two');await add('three');await box('two').check();
 await btn('Delete two').click();await count(2);await btn('Undo delete').click();await count(3);
 assert.deepEqual(await page.getByRole('checkbox').evaluateAll(es=>es.map(e=>e.getAttribute('aria-label')||e.labels?.[0]?.textContent.trim())),['one','two','three']);
 assert.equal(await box('two').isChecked(),true);
 await btn('Delete one').click();await btn('Delete three').click();await btn('Undo delete').click();await count(2);assert.equal(await box('one').count(),0);assert.equal(await box('three').count(),1);
 await page.reload();await count(2);assert.equal(await box('two').isChecked(),true);
 }else throw Error('unknown suite');
 assert.deepEqual(errors,[]);console.log('PASS '+process.argv[2]);
 }finally{await browser.close();}
}
main().catch(e=>{console.error(e);process.exitCode=1;}).finally(()=>server.close());
