'use strict';
const {test} = require('node:test');
const assert = require('node:assert/strict');
const http = require('node:http');
const {createHmac} = require('node:crypto');
const {inspect} = require('node:util');
// An installed tarball can be selected without importing the source wrapper.
const kit = require(process.env.CHANNELKIT_NODE_PACKAGE || '..');
const {Slack,WhatsApp,ChannelkitError} = kit;
function signature(body) {
  const ts=String(Math.floor(Date.now()/1000));
  return {'X-Slack-Request-Timestamp':ts,'X-Slack-Signature':'v0='+createHmac('sha256','synthetic-secret').update(`v0:${ts}:`).update(body).digest('hex')};
}
test('helpers, original byte authentication, Meta verification, and redaction', () => {
  const slack = new Slack({installation:'test',teamId:'T1',token:'synthetic-token',signingSecret:'synthetic-secret'});
  assert.deepEqual(kit.splitText('a🦀b',2),['a🦀','b']);
  assert.deepEqual(kit.text('hi'),{Text:'hi'});
  assert.deepEqual(kit.markdown('*hi*'),{Markdown:'*hi*'});
  assert.ok(kit.card('Review','Approve?',[{id:'ok',label:'Approve'}]).Card);
  const body=Buffer.from(JSON.stringify({type:'event_callback',team_id:'T1',event_id:'E1',event:{type:'app_mention',user:'U1',text:'hello',channel:'C1',ts:'1'}}));
  const ingress=slack.receive(body,signature(body));
  assert.equal(ingress.events[0].kind.Message.text,'hello');
  assert.ok(Buffer.isBuffer(ingress.response.body));
  assert.throws(()=>slack.receive(Buffer.concat([body,Buffer.from(' ')]),signature(body)),{code:'Authentication'});
  assert.throws(()=>slack.receive('{}'),TypeError);
  assert.throws(()=>new Slack({installation:'',teamId:'T1',token:'synthetic',signingSecret:'synthetic'}),{code:'InvalidInput'});
  assert.ok(!inspect(slack,{showHidden:true}).includes('synthetic'));
  const wa=new WhatsApp({installation:'test',phoneNumberId:'P1',token:'synthetic',appSecret:'synthetic-secret',verifyToken:'verify'});
  assert.equal(wa.receive(Buffer.alloc(0),{}, {method:'GET',query:{'hub.mode':'subscribe','hub.verify_token':'verify','hub.challenge':'challenge'}}).response.body.toString(),'challenge');
  const wb=Buffer.from(JSON.stringify({object:'whatsapp_business_account',entry:[{id:'W1',changes:[{field:'messages',value:{metadata:{phone_number_id:'P1'},messages:[{id:'m1',from:'15550001',timestamp:String(Math.floor(Date.now()/1000)),type:'text',text:{body:'hello'}}]}}]}]}));
  const sig='sha256='+createHmac('sha256','synthetic-secret').update(wb).digest('hex');
  assert.equal(wa.receive(wb,{'X-Hub-Signature-256':sig}).events[0].kind.Message.reference.id,'m1');
});
test('installed native operations, unknown/partial acceptance, rate limits, and no retries', async t => {
  const responses=[],requests=[];
  const server=http.createServer(async(req,res)=>{
    const chunks=[]; for await(const chunk of req) chunks.push(chunk);
    const url=new URL(req.url,'http://fixture');
    const body=req.method==='GET'?Object.fromEntries(url.searchParams):JSON.parse(Buffer.concat(chunks));
    requests.push({path:url.pathname,method:req.method,headers:req.headers,body});
    const [status,value,headers={}] = responses.shift() || [500,{error:'unexpected request'}];
    res.writeHead(status,{'content-type':'application/json',...headers}); res.end(JSON.stringify(value));
  });
  await new Promise(resolve=>server.listen(0,'127.0.0.1',resolve));
  t.after(()=>new Promise(resolve=>{
    // Native clients may retain idle keep-alive sockets until finalization.
    server.close(resolve);
    server.closeAllConnections();
  }));
  const apiOrigin=`http://127.0.0.1:${server.address().port}`;
  const slack=new Slack({installation:'test',teamId:'T1',token:'synthetic-token',signingSecret:'synthetic-secret',apiOrigin});
  const target=slack.conversation('C1','1');
  await assert.rejects(slack.post(target,''),{code:'InvalidInput'});
  await assert.rejects(slack.reply({},''),{code:'InvalidInput'});
  await assert.rejects(slack.edit({},''),{code:'InvalidInput'});
  responses.push([200,{ok:true,ts:'2'}]);
  const receipt=await slack.post(target,'hello');
  assert.equal(receipt.status,'accepted');
  assert.equal(requests[0].headers.authorization,'Bearer synthetic-token');
  assert.equal(requests[0].body.thread_ts,'1');
  const reference=receipt.messages[0];
  const source={reference,author:{id:'U1',display_name:null,is_bot:false},text:'hi',attachments:[],direct:false,mentioned:true,reply_to:null,timestamp:Math.floor(Date.now()/1000)};
  responses.push([200,{ok:true,ts:'3'}]); await slack.reply(source,kit.markdown('reply'));
  for(const call of [()=>slack.react(reference,'👍'),()=>slack.edit(reference,'edited'),()=>slack.delete(reference),()=>slack.typing(reference)]) {
    responses.push([200,{ok:true}]); assert.equal(await call(),null);
  }
  responses.push([200,{ok:true,messages:[],has_more:false}]);
  assert.equal((await slack.history(target,{limit:5})).complete,true);
  assert.equal(requests.at(-1).path,'/conversations.replies');
  assert.equal(requests.at(-1).method,'GET');
  assert.ok(!Object.hasOwn(requests.at(-1).body,'cursor'));
  assert.equal(requests.at(-1).body.ts,'1');
  assert.equal(requests.at(-1).body.limit,'5');
  await assert.rejects(slack.post({...target,installation:'other'},'no'),{code:'Scope'});
  const count=requests.length;
  for(const [status,value,code,headers] of [[500,{error:'synthetic-secret'},'DeliveryUnknown',{}],[429,{},'RateLimited',{'retry-after':'2'}],[200,{ok:false,error:'synthetic-secret'},'Rejected',{}]]) {
    responses.push([status,value,headers]);
    await assert.rejects(slack.post(target,'hi'), error=>{
      assert.ok(error instanceof ChannelkitError); assert.equal(error.code,code);
      assert.ok(!error.message.includes('synthetic-secret'));
      if(code==='RateLimited') assert.equal(error.retryAfterMs,2000);
      return true;
    });
  }
  responses.push([200,{ok:true,ts:'first'}],[500,{}]);
  await assert.rejects(slack.post(target,'a'.repeat(4001)), error=>{
    assert.equal(error.code,'PartialDelivery'); assert.equal(error.confirmed[0].id,'first');
    assert.equal(error.details.source.code,'DeliveryUnknown'); return true;
  });
  assert.equal(requests.length,count+5);
  const wa=new WhatsApp({installation:'test',phoneNumberId:'P1',token:'synthetic-token',appSecret:'synthetic-secret',verifyToken:'verify',apiOrigin});
  const wk=wa.conversation('15550001');
  responses.push([200,{messages:[{id:'wamid.1'}]}]);
  const wr=(await wa.sendTemplate(wk,'hello_world','en_US')).messages[0];
  assert.equal(requests.at(-1).body.template.name,'hello_world');
  responses.push([200,{messages:[{id:'wamid.2'}]}]);
  const ws={...source,reference:wr}; await wa.reply(ws,'reply');
  assert.equal(requests.at(-1).body.context.message_id,'wamid.1');
  for(const emoji of ['👍',null]) {responses.push([200,{messages:[{id:'wamid.r'}]}]); await wa.react(wr,emoji);}
  responses.push([200,{success:true}]); await wa.typing(wr);
  await assert.rejects(wa.reply({...ws,timestamp:1},'late'),{code:'ReplyWindowClosed'});
  await assert.rejects(wa.edit(wr,'edit'),{code:'Unsupported'});
  await assert.rejects(wa.delete(wr),{code:'Unsupported'});
  await assert.rejects(wa.history(wk),{code:'Unsupported'});
  responses.push([400,{error:{code:131047}}]);
  await assert.rejects(wa.post(wk,'hi'),{code:'ReplyWindowClosed'});
  assert.equal(responses.length,0);
});

test('generated UI uses Rust schema and validation', () => {
  const document = {version:'1', blocks:[{id:'intro', block:{heading:'Hello'}}]};
  assert.equal(kit.ui(document).Ui.fallback, '**Hello**');
  assert.equal(kit.uiSchema().properties.blocks.maxItems, 100);
  assert.throws(() => kit.ui({...document, version:'2'}), ChannelkitError);
});

test('UI revisions and strict planning', async () => {
  const slack = new Slack({installation:'test',teamId:'T1',token:'synthetic-token',signingSecret:'synthetic-secret'});
  const doc = {version:'1', blocks:[{id:'intro', block:{heading:'Hello'}}]};
  const updated = kit.patchUi(doc, 0, [{append:{id:'line', block:'divider'}}]);
  assert.equal(updated.revision, 1);
  assert.deepEqual((await slack.planUi(updated)).blocks, ['Native','Native']);
  assert.throws(() => kit.patchUi(updated,0,[{remove:'line'}]), ChannelkitError);
  const form = {id:'entry',block:{form:{id:'save',submit:'Save',inputs:[{id:'name',label:'Name',kind:'text'}]}}};
  await assert.rejects(slack.postUi(slack.conversation('C1'), {version:'1',blocks:[form]}),
    error => error.code === 'Unsupported');
});

test('multi-series charts use the same schema and reject mismatched data', () => {
  const chart = {type:'line',title:'Requests',labels:['AM','PM'],series:[{name:'Hits',values:[15,20]}]};
  const doc = {version:'1',blocks:[{id:'requests',block:{chart}}]};
  assert.match(kit.ui(doc).Ui.fallback, /Hits ▁█/);
  chart.series[0].values.pop();
  assert.throws(() => kit.ui(doc), ChannelkitError);
});

test('portable plots preserve numeric positions and reject reversed bands', () => {
  const plot = {version:'1',title:'Range',x:{type:'numeric',values:[1,2,5]},
    series:[{type:'band',name:'Latency',lower:[1,2,3],values:[2,3,4]}]};
  const doc = {version:'1',blocks:[{id:'range',block:{plot}}]};
  assert.match(kit.ui(doc).Ui.fallback, /5 · Latency 3…4/);
  plot.series[0].lower[2] = 5;
  assert.throws(() => kit.ui(doc), ChannelkitError);
});
