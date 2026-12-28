import {Slack,WhatsApp,ChannelkitError,card,text,markdown,splitText,Conversation,Message,Receipt} from '@everruns/channelkit';
const slack = new Slack({installation:'test',teamId:'T1',token:'synthetic',signingSecret:'synthetic'});
const whatsapp = new WhatsApp({installation:'test',phoneNumberId:'P1',token:'synthetic',appSecret:'synthetic',verifyToken:'verify'});
const target: Conversation = slack.conversation('C1','1');
async function usage(source: Message): Promise<Receipt> {
  const ingress=slack.receive(Buffer.from('{}'), {'x-slack-signature':'synthetic'});
  const raw: Buffer = ingress.response.body;
  void raw;
  splitText('🦀x',1);
  await slack.post(target,card('Title','Body',[{id:'approve',label:'Approve'}]));
  await slack.reply(source,markdown('*hi*'));
  await slack.react(source.reference,'👍');
  await slack.edit(source.reference,text('edit'));
  await slack.typing(source.reference);
  await slack.history(target,{limit:10});
  await slack.delete(source.reference);
  return whatsapp.sendTemplate(whatsapp.conversation('15550001'),'hello_world','en_US');
}
void usage;
function failure(error: ChannelkitError) { return [error.code,error.retryAfterMs,error.confirmed,error.details]; }
void failure;
// @ts-expect-error Unsupported bindings are intentionally absent.
slack.stream(target,'text');
// @ts-expect-error Conversation identifiers are strings.
slack.conversation(123);

import {ui, UiDocument, patchUi, uiSchema} from '@everruns/channelkit';
const doc: UiDocument = {version:'1',blocks:[{id:'progress',block:{progress:{label:'Tests',percent:50}}}]};
const updated = patchUi(doc,0,[{replace:{id:'progress',block:{badge:'Ready'}}}]);
void uiSchema('slack');
void ui(updated);
async function review() {
  if ((await slack.planUi(updated)).interactions_preserved) {
    await slack.postUi(target,updated,'require_interactive');
  }
}
void review;
const traffic: UiDocument = {version:'1',blocks:[{id:'requests',block:{chart:{
  type:'area',title:'Traffic',labels:['am','pm'],series:[{name:'Visits',values:[1,2]}]
}}}]};
void ui(traffic);
