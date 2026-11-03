/// Native direct-adapter bindings. HTTP acceptance, authorization and agents remain host-owned.
import type {Buffer} from 'node:buffer';
export type Provider = 'slack' | 'whatsapp';
export interface Conversation { provider: Provider; installation: string; channel: string; thread: string | null }
export interface MessageRef { conversation: Conversation; id: string }
export interface User { id: string; display_name: string | null; is_bot: boolean }
export interface Message { reference: MessageRef; author: User; text: string; attachments: Array<{id: string; name: string | null; media_type: string | null; size: number | null}>; direct: boolean; mentioned: boolean; reply_to: string | null; timestamp: number | null }
export type Content = {Text: string} | {Markdown: string} | {Card: {title: string; body: string; actions: Array<{id: string; label: string}>}};
export interface Receipt { messages: MessageRef[]; status: 'accepted' | 'sent' | 'delivered' | 'read' | 'failed' }
export interface Ingress { response: {status: number; content_type: string; body: Buffer}; events: Array<{id: string; kind: Record<string, unknown>}> }
export class ChannelkitError extends Error { code: string; details: Record<string, unknown>; confirmed: MessageRef[]; retryAfterMs?: number }
declare class Adapter {
  readonly providerCapabilities: Record<string, 'Native' | 'Emulated' | 'Conditional' | 'Unsupported'>;
  conversation(channel: string, thread?: string | null): Conversation;
  receive(body: Buffer, headers?: Record<string, string>, options?: {method?: string; query?: Record<string, string>}): Ingress;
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
