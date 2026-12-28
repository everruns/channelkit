/// Native direct-adapter bindings. HTTP acceptance, authorization and agents remain host-owned.
import type {Buffer} from 'node:buffer';
export type Provider = 'slack' | 'whatsapp';
export interface Conversation { provider: Provider; installation: string; channel: string; thread: string | null }
export interface MessageRef { conversation: Conversation; id: string }
export interface User { id: string; display_name: string | null; is_bot: boolean }
export interface Message { reference: MessageRef; author: User; text: string; attachments: Array<{id: string; name: string | null; media_type: string | null; size: number | null}>; direct: boolean; mentioned: boolean; reply_to: string | null; timestamp: number | null }
export type Content = {Ui: {blocks: UiBlock[]; fallback: string}} | {Text: string} | {Markdown: string} | {Card: {title: string; body: string; actions: Array<{id: string; label: string}>}};
export interface Receipt { messages: MessageRef[]; status: 'accepted' | 'sent' | 'delivered' | 'read' | 'failed' }
export interface Ingress { response: {status: number; content_type: string; body: Buffer}; events: Array<{id: string; kind: Record<string, unknown>}> }
export class ChannelkitError extends Error { code: string; details: Record<string, unknown>; confirmed: MessageRef[]; retryAfterMs?: number }
declare class Adapter {
  readonly providerCapabilities: Record<string, 'Native' | 'Emulated' | 'Conditional' | 'Unsupported'>;
  conversation(channel: string, thread?: string | null): Conversation;
  receive(body: Buffer, headers?: Record<string, string>, options?: {method?: string; query?: Record<string, string>}): Ingress;
  planUi(document:UiDocument):Promise<{blocks:Array<'Native'|'Emulated'|'TextFallback'|'Unsupported'>; interactions_preserved:boolean}>;
  postUi(target:Conversation, document:UiDocument, policy?:'best_effort'|'text_only'|'require_interactive'|'require_native'):Promise<Receipt>;
  post(target: Conversation, content: string | Content): Promise<Receipt>;
  reply(source: Message, content: string | Content): Promise<Receipt>;
  react(target: MessageRef, emoji?: string | null): Promise<null>;
  edit(target: MessageRef, content: string | Content): Promise<null>;
  delete(target: MessageRef): Promise<null>;
  history(target: Conversation, options?: {cursor?: string | null; limit?: number}): Promise<{messages: Message[]; next_cursor: string | null; complete: boolean; native: boolean}>;
  typing(target: MessageRef): Promise<null>;
}
export class Slack extends Adapter { constructor(config: {installation: string; teamId: string; token: string; signingSecret: string; apiOrigin?: string | null}) }
export class WhatsApp extends Adapter {
  constructor(config: {installation: string; phoneNumberId: string; token: string; appSecret: string; verifyToken: string; apiOrigin?: string | null});
  sendTemplate(target: Conversation, name: string, language: string, components?: unknown[]): Promise<Receipt>;
}
export function conversation(provider: Provider, installation: string, channel: string, thread?: string | null): Conversation;
export function text(value: string): Content;
export function markdown(value: string): Content;
export function card(title: string, body: string, actions: Array<{id: string; label: string}>): Content;
export function splitText(value: string, maxChars: number): string[];
export const version: string;
export interface UiButton {id: string; label: string; primary?: boolean; value?: string; url?: string; confirm?: string}
export interface UiField {label: string; value: string}
export type UiBlock = {plot: ChartSpec} | {chart: Chart} | 'divider' | {heading:string} | {text:string} | {context:string} | {code:string}
  | {quote:string} | {callout:string} | {badge:string} | {list:string[]} | {metric:UiField}
  | {fields:UiField[]} | {actions:UiButton[]} | {image:{url:string; alt:string}}
  | {table:{columns:{title:string; align?:'left'|'center'|'right'}[]; rows:string[][]}}
  | {details:{summary:string; text:string}} | {bar_chart:{title:string; points:{label:string; value:number}[]}}
  | {progress:{label:string; percent:number}}
  | {steps:{label:string; state:'pending'|'running'|'complete'|'failed'}[]}
  | {select:{id:string; label:string; multiple?:boolean; options:{id:string; label:string}[]}}
  | {form:{id:string; submit:string; inputs:{id:string; label:string; required?:boolean; kind:'text'|'number'|'date'|'time'|'checkbox'}[]}};
export interface UiDocument {version:'1'; revision?:number; blocks:{id:string; block:UiBlock}[]}
export function ui(document:UiDocument):Content;
export function uiSchema(provider?:Provider):Record<string, unknown>;
export type UiNode = UiDocument['blocks'][number];
export function patchUi(document:UiDocument, expected:number, changes:({replace:UiNode}|{append:UiNode}|{remove:string})[]):UiDocument;
export interface Chart {
  type: 'line'|'area'|'bar'|'stacked_bar'|'donut'|'sparkline'|'gauge';
  title: string;
  labels: string[];
  series: Array<{name: string; values: number[]}>;
  format?: {type:'number'|'percent'} | {type:'currency'; currency:string} | {type:'unit'; unit:string};
  threshold?: number | null;
}

/** Portable chart shared with tuika-charts. Validate with the native parser. */
export interface ChartSpec {
  version: "1";
  title: string;
  x: {type:"category";labels:string[]} | {type:"numeric";values:number[]};
  y?: {title?:string|null;unit?:string|null;domain?:[number,number]|null};
  series: {type:"line"|"area"|"step"|"scatter"|"bar"|"band"|"donut"|"gauge"|"sparkline";
    name:string;values:number[];lower?:number[]|null;markers?:boolean;dashed?:boolean}[];
  stack?: "none"|"normal"|"percent";
  orientation?: "vertical"|"horizontal";
  references?: {axis:"x"|"y";value:number;label:string;dashed?:boolean}[];
}
