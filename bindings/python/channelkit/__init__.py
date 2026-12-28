"""Rust-backed Slack and WhatsApp adapters. The application owns HTTP and agents."""
import json
from importlib.metadata import version
from . import _native
from .types import Attachment, Button, Content, Conversation, HistoryPage, Ingress, Message, MessageRef, Provider, Receipt, User, WebhookResponse

__version__ = version("channelkit")


class ChannelkitError(Exception):
    """Typed provider failure; unknown/partial acceptance must not be blindly retried."""
    def __init__(self, details):
        self.code = details["code"]
        self.details = details
        self.confirmed = details.get("confirmed", [])
        self.retry_after_ms = details.get("retry_after_ms")
        super().__init__(details["message"])


def _encode(value):
    return json.dumps(value, ensure_ascii=False, separators=(",", ":"))


def _unwrap(result):
    result = json.loads(result)
    if not result["ok"]:
        raise ChannelkitError(result["error"])
    return result["value"]


def _utility(name, value):
    return _unwrap(_native.utility(name, _encode(value)))


def conversation(provider, installation, channel, thread=None):
    return _utility("conversation", dict(provider=provider, installation=installation, channel=channel, thread=thread))


def text(value):
    return _utility("content", {"Text": value})


def markdown(value):
    return _utility("content", {"Markdown": value})


def ui(document):
    return _utility("ui", document)


def ui_schema(provider=None):
    return _utility("ui_schema", provider)


def patch_ui(document, expected, changes):
    return _utility("patch_ui", dict(document=document, expected=expected, changes=changes))


def card(title, body, actions):
    """Actions are dictionaries containing id and label; Rust validates all bounds."""
    return _utility("content", {"Card": dict(title=title, body=body, actions=actions)})


def split_text(value, max_chars):
    return _utility("split_text", dict(text=value, max_chars=max_chars))


class _Adapter:
    def __init__(self, config):
        try:
            self._adapter = _native.NativeAdapter(_encode(config))
        except ValueError as error:
            raise ChannelkitError(json.loads(str(error))) from None
        self._metadata = _unwrap(self._adapter.metadata())

    def __repr__(self):
        return f"<channelkit.{type(self).__name__}>"

    @property
    def provider_capabilities(self):
        """Underlying provider capabilities; see docs for the methods bound here."""
        return dict(self._metadata["capabilities"])

    def conversation(self, channel, thread=None):
        return conversation(self._metadata["provider"], self._metadata["installation"], channel, thread)

    def receive(self, body, headers=None, *, method="POST", query=None):
        """Verify original bytes and normalize events; never acknowledges HTTP or runs work."""
        if not isinstance(body, bytes):
            raise TypeError("webhook body must be original bytes")
        ingress = _unwrap(self._adapter.receive(body, _encode(dict(method=method, headers=headers or {}, query=query or {}))))
        ingress["response"]["body"] = bytes(ingress["response"]["body"])
        return ingress

    async def _call(self, operation, **arguments):
        return _unwrap(await self._adapter.call(_encode(dict(operation=operation, **arguments))))

    async def plan_ui(self, document):
        return await self._call("plan_ui", document=document)

    async def post_ui(self, target, document, policy="require_interactive"):
        return await self._call("post_ui", target=target, document=document, policy=policy)

    async def post(self, target, content):
        return await self._call("post", target=target, content=text(content) if isinstance(content, str) else content)

    async def reply(self, source, content):
        return await self._call("reply", source=source, content=text(content) if isinstance(content, str) else content)

    async def react(self, target, emoji=None):
        return await self._call("react", target=target, emoji=emoji)

    async def edit(self, target, content):
        return await self._call("edit", target=target, content=text(content) if isinstance(content, str) else content)

    async def delete(self, target):
        return await self._call("delete", target=target)

    async def history(self, target, *, cursor=None, limit=100):
        return await self._call("history", target=target, cursor=cursor, limit=limit)

    async def typing(self, target):
        return await self._call("typing", target=target)


class Slack(_Adapter):
    def __init__(self, installation, team_id, token, signing_secret, *, api_origin=None):
        super().__init__(dict(provider="slack", installation=installation, team_id=team_id,
                              token=token, signing_secret=signing_secret, api_origin=api_origin))


class WhatsApp(_Adapter):
    def __init__(self, installation, phone_number_id, token, app_secret, verify_token, *, api_origin=None):
        super().__init__(dict(provider="whatsapp", installation=installation, phone_number_id=phone_number_id,
                              token=token, app_secret=app_secret, verify_token=verify_token, api_origin=api_origin))

    async def send_template(self, target, name, language, components=None):
        return await self._call("template", target=target, name=name, language=language,
                                components=[] if components is None else components)


__all__ = ["Slack", "WhatsApp", "ChannelkitError", "conversation", "text", "markdown", "card", "ui", "ui_schema", "patch_ui", "split_text", "Attachment", "Button", "Content", "Conversation", "HistoryPage", "Ingress", "Message", "MessageRef", "Provider", "Receipt", "User", "WebhookResponse"]
