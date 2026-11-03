"""Runtime-importable data model types for the Rust JSON boundary."""
from typing import Any, Literal, Mapping, TypedDict

Provider = Literal["slack", "whatsapp"]
Content = dict[str, Any]
class Conversation(TypedDict):
    provider: Provider
    installation: str
    channel: str
    thread: str | None
class MessageRef(TypedDict):
    conversation: Conversation
    id: str
class User(TypedDict):
    id: str
    display_name: str | None
    is_bot: bool
class Attachment(TypedDict):
    id: str
    name: str | None
    media_type: str | None
    size: int | None
class Message(TypedDict):
    reference: MessageRef
    author: User
    text: str
    attachments: list[Attachment]
    direct: bool
    mentioned: bool
    reply_to: str | None
    timestamp: int | None
class Receipt(TypedDict):
    messages: list[MessageRef]
    status: Literal["accepted", "sent", "delivered", "read", "failed"]
class WebhookResponse(TypedDict):
    status: int
    content_type: str
    body: bytes
class Ingress(TypedDict):
    response: WebhookResponse
    events: list[dict[str, Any]]
class HistoryPage(TypedDict):
    messages: list[Message]
    next_cursor: str | None
    complete: bool
    native: bool
class Button(TypedDict):
    id: str
    label: str
