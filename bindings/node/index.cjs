'use strict';
const {join} = require('node:path');
const {platform, arch} = process;
const target = platform === 'linux' && arch === 'x64' && process.report.getReport().header.glibcVersionRuntime
  ? 'linux-x64-gnu' : platform === 'darwin' && ['arm64', 'x64'].includes(arch)
  ? `darwin-${arch}` : platform === 'win32' && arch === 'x64' ? 'win32-x64-msvc' : null;
if (!target) throw new Error('Channelkit supports Linux x64 glibc, macOS arm64/x64, and Windows x64. No platform fallback is used.');
const native = require(join(__dirname, `channelkit.${target}.node`));

class ChannelkitError extends Error {
  constructor(details) {
    super(details.message);
    this.name = 'ChannelkitError';
    this.code = details.code;
    this.details = details;
    this.confirmed = details.confirmed || [];
    this.retryAfterMs = details.retry_after_ms;
  }
}
function unwrap(result) {
  const value = JSON.parse(result);
  if (!value.ok) throw new ChannelkitError(value.error);
  return value.value;
}
function utility(name, value) { return unwrap(native.utility(name, JSON.stringify(value))); }
function conversation(provider, installation, channel, thread = null) {
  return utility('conversation', {provider, installation, channel, thread});
}
function text(value) { return utility('content', {Text: value}); }
function markdown(value) { return utility('content', {Markdown: value}); }
function ui(document) { return utility('ui', document); }
function uiSchema(provider = null) { return utility('ui_schema', provider); }
function patchUi(document, expected, changes) { return utility('patch_ui', {document, expected, changes}); }
function card(title, body, actions) { return utility('content', {Card: {title, body, actions}}); }
function splitText(value, maxChars) { return utility('split_text', {text: value, max_chars: maxChars}); }
class Adapter {
  #adapter;
  #metadata;
  constructor(config) {
    try { this.#adapter = new native.NativeAdapter(JSON.stringify(config)); }
    catch (error) { throw new ChannelkitError(JSON.parse(error.message)); }
    this.#metadata = unwrap(this.#adapter.metadata());
  }
  get providerCapabilities() { return {...this.#metadata.capabilities}; }
  conversation(channel, thread = null) {
    return conversation(this.#metadata.provider, this.#metadata.installation, channel, thread);
  }
  receive(body, headers = {}, {method = 'POST', query = {}} = {}) {
    if (!Buffer.isBuffer(body)) throw new TypeError('webhook body must be the original Buffer');
    const result = unwrap(this.#adapter.receive(body, JSON.stringify({method, headers, query})));
    result.response.body = Buffer.from(result.response.body);
    return result;
  }
  async _call(operation, args) { return unwrap(await this.#adapter.call(JSON.stringify({operation, ...args}))); }
  planUi(document) { return this._call('plan_ui', {document}); }
  postUi(target, document, policy = 'require_interactive') { return this._call('post_ui', {target, document, policy}); }
  async post(target, content) { return this._call('post', {target, content: typeof content === 'string' ? text(content) : content}); }
  async reply(source, content) { return this._call('reply', {source, content: typeof content === 'string' ? text(content) : content}); }
  react(target, emoji = null) { return this._call('react', {target, emoji}); }
  async edit(target, content) { return this._call('edit', {target, content: typeof content === 'string' ? text(content) : content}); }
  delete(target) { return this._call('delete', {target}); }
  history(target, {cursor = null, limit = 100} = {}) { return this._call('history', {target, cursor, limit}); }
  typing(target) { return this._call('typing', {target}); }
}
class Slack extends Adapter {
  constructor({installation, teamId, token, signingSecret, apiOrigin = null}) {
    super({provider: 'slack', installation, team_id: teamId, token, signing_secret: signingSecret, api_origin: apiOrigin});
  }
}
class WhatsApp extends Adapter {
  constructor({installation, phoneNumberId, token, appSecret, verifyToken, apiOrigin = null}) {
    super({provider: 'whatsapp', installation, phone_number_id: phoneNumberId, token, app_secret: appSecret, verify_token: verifyToken, api_origin: apiOrigin});
  }
  sendTemplate(target, name, language, components = []) { return this._call('template', {target, name, language, components}); }
}
module.exports = {Slack, WhatsApp, ChannelkitError, conversation, text, markdown, card, ui, uiSchema, patchUi, splitText, version: native.version()};
