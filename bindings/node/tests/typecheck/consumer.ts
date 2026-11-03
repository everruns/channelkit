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
