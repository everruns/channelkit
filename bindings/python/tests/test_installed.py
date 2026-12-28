"""Black-box installed-wheel contracts. All tokens and HTTP peers are synthetic."""
import asyncio
from collections import deque
import hashlib
import hmac
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import threading
import time
import unittest
from urllib.parse import urlsplit, parse_qsl

from channelkit import Slack, WhatsApp, ChannelkitError, card, text, markdown, split_text


class Installed(unittest.IsolatedAsyncioTestCase):
    async def asyncSetUp(self):
        self.responses = deque()
        self.requests = []
        outer = self
        class Handler(BaseHTTPRequestHandler):
            def log_message(self, *args):
                pass
            def do_GET(self):
                self.respond(dict(parse_qsl(urlsplit(self.path).query)))
            def do_POST(self):
                self.respond(json.loads(self.rfile.read(int(self.headers['Content-Length']))))
            def respond(self, body):
                outer.requests.append((urlsplit(self.path).path, dict(self.headers), body, self.command))
                status, value, headers = outer.responses.popleft()
                payload = json.dumps(value).encode()
                self.send_response(status)
                self.send_header('Content-Length', str(len(payload)))
                for key, value in headers.items():
                    self.send_header(key, value)
                self.end_headers()
                self.wfile.write(payload)
        self.server = ThreadingHTTPServer(('127.0.0.1', 0), Handler)
        self.thread = threading.Thread(target=self.server.serve_forever, daemon=True)
        self.thread.start()
        self.origin = 'http://127.0.0.1:' + str(self.server.server_port)
        self.slack = Slack('test', 'T1', 'synthetic-token', 'synthetic-secret', api_origin=self.origin)
        self.wa = WhatsApp('test', 'P1', 'synthetic-token', 'synthetic-secret', 'verify', api_origin=self.origin)

    async def asyncTearDown(self):
        await asyncio.to_thread(self.server.shutdown)
        self.server.server_close()
        self.thread.join()
        self.assertEqual(len(self.responses), 0)

    def response(self, value, status=200, headers=None):
        self.responses.append((status, value, headers or {}))

    def signed_slack(self, body):
        timestamp = str(int(time.time()))
        digest = hmac.new(b'synthetic-secret', b'v0:' + timestamp.encode() + b':' + body, hashlib.sha256).hexdigest()
        return {'X-Slack-Request-Timestamp': timestamp, 'X-Slack-Signature': 'v0=' + digest}

    def test_signed_ingress_utilities_and_redaction(self):
        self.assertEqual(split_text('a🦀b', 2), ['a🦀', 'b'])
        self.assertEqual(text('hi'), {'Text': 'hi'})
        self.assertEqual(markdown('*hi*'), {'Markdown': '*hi*'})
        self.assertIn('Card', card('Review', 'Please approve', [{'id': 'ok', 'label': 'Approve'}]))
        body = json.dumps({'type':'event_callback','team_id':'T1','event_id':'E1','event':{'type':'app_mention','user':'U1','text':'hello','channel':'C1','ts':'1'}}).encode()
        result = self.slack.receive(body, self.signed_slack(body))
        self.assertEqual(result['events'][0]['kind']['Message']['text'], 'hello')
        self.assertIsInstance(result['response']['body'], bytes)
        with self.assertRaises(ChannelkitError) as error:
            self.slack.receive(body + b' ', self.signed_slack(body))
        self.assertEqual(error.exception.code, 'Authentication')
        with self.assertRaises(TypeError):
            self.slack.receive('{}')
        with self.assertRaises(ChannelkitError):
            Slack('', 'T1', 'synthetic-token', 'synthetic-secret')
        self.assertNotIn('synthetic', repr(self.slack))
        verification = self.wa.receive(b'', method='GET', query={'hub.mode':'subscribe','hub.verify_token':'verify','hub.challenge':'challenge'})
        self.assertEqual(verification['response']['body'], b'challenge')
        wa_body = json.dumps({'object':'whatsapp_business_account','entry':[{'id':'W1','changes':[{'field':'messages','value':{'metadata':{'phone_number_id':'P1'},'messages':[{'id':'m1','from':'15550001','timestamp':str(int(time.time())),'type':'text','text':{'body':'hello'}}]}}]}]}).encode()
        signature = 'sha256=' + hmac.new(b'synthetic-secret', wa_body, hashlib.sha256).hexdigest()
        event = self.wa.receive(wa_body, {'X-Hub-Signature-256':signature})['events'][0]
        self.assertEqual(event['kind']['Message']['reference']['id'], 'm1')
        self.assertEqual(self.requests, [])

    async def test_slack_operations_and_scope(self):
        target = self.slack.conversation('C1', '1')
        self.response({'ok':True,'ts':'2'})
        receipt = await self.slack.post(target, 'hello')
        reference = receipt['messages'][0]
        self.assertEqual(receipt['status'], 'accepted')
        self.assertEqual(self.requests[-1][2]['thread_ts'], '1')
        self.assertEqual(self.requests[-1][1]['authorization'], 'Bearer synthetic-token')
        source = dict(reference=reference, author=dict(id='U1',display_name=None,is_bot=False), text='hi',attachments=[],direct=False,mentioned=True,reply_to=None,timestamp=int(time.time()))
        self.response({'ok':True,'ts':'3'})
        await self.slack.reply(source, markdown('reply'))
        for method, args in [(self.slack.react,(reference,'👍')), (self.slack.edit,(reference,'edited')), (self.slack.delete,(reference,)),(self.slack.typing,(reference,))]:
            self.response({'ok':True})
            self.assertIsNone(await method(*args))
        self.response({'ok':True,'messages':[],'has_more':False})
        self.assertTrue((await self.slack.history(target, limit=5))['complete'])
        self.assertEqual(self.requests[-1][0], '/conversations.replies')
        self.assertEqual(self.requests[-1][3], 'GET')
        self.assertNotIn('cursor', self.requests[-1][2])
        self.assertEqual(self.requests[-1][2]['ts'], '1')
        self.assertEqual(self.requests[-1][2]['limit'], '5')
        with self.assertRaises(ChannelkitError) as error:
            await self.slack.post(dict(target, installation='other'), 'no')
        self.assertEqual(error.exception.code, 'Scope')
        self.assertEqual(len(self.requests),7)

    async def test_unknown_partial_rate_limit_and_rejected_are_preserved(self):
        target = self.slack.conversation('C1')
        for response, status, code, headers in [({'error':'synthetic-secret'},500,'DeliveryUnknown',{}), ({},429,'RateLimited',{'Retry-After':'2'}), ({'ok':False,'error':'synthetic-secret'},200,'Rejected',{})]:
            self.response(response,status,headers)
            with self.assertRaises(ChannelkitError) as failure:
                await self.slack.post(target, 'hi')
            self.assertEqual(failure.exception.code,code)
            self.assertNotIn('synthetic-secret',str(failure.exception))
            if code == 'RateLimited':
                self.assertEqual(failure.exception.retry_after_ms,2000)
        self.response({'ok':True,'ts':'first'})
        self.response({},500)
        with self.assertRaises(ChannelkitError) as failure:
            await self.slack.post(target,'a'*4001)
        self.assertEqual(failure.exception.code,'PartialDelivery')
        self.assertEqual(failure.exception.confirmed[0]['id'],'first')
        self.assertEqual(failure.exception.details['source']['code'],'DeliveryUnknown')
        self.assertEqual(len(self.requests),5)  # No retries.

    async def test_whatsapp_templates_reply_window_and_unsupported(self):
        target = self.wa.conversation('15550001')
        self.response({'messages':[{'id':'wamid.1'}]})
        reference = (await self.wa.send_template(target,'hello_world','en_US'))['messages'][0]
        self.assertEqual(self.requests[-1][2]['template']['name'],'hello_world')
        source = dict(reference=reference, author=dict(id='15550001',display_name=None,is_bot=False),text='hi',attachments=[],direct=True,mentioned=False,reply_to=None,timestamp=int(time.time()))
        self.response({'messages':[{'id':'wamid.2'}]})
        await self.wa.reply(source,'reply')
        self.assertEqual(self.requests[-1][2]['context']['message_id'],'wamid.1')
        for emoji in ('👍',None):
            self.response({'messages':[{'id':'wamid.r'}]})
            await self.wa.react(reference,emoji)
        self.response({'success':True})
        await self.wa.typing(reference)
        for method,args,code in [(self.wa.reply,(dict(source,timestamp=1),'late'),'ReplyWindowClosed'),(self.wa.edit,(reference,'edit'),'Unsupported'),(self.wa.delete,(reference,),'Unsupported'),(self.wa.history,(target,),'Unsupported')]:
            with self.assertRaises(ChannelkitError) as failure:
                await method(*args)
            self.assertEqual(failure.exception.code,code)
        self.response({'error':{'code':131047}},400)
        with self.assertRaises(ChannelkitError) as failure:
            await self.wa.post(target,'hello')
        self.assertEqual(failure.exception.code,'ReplyWindowClosed')
        self.assertEqual(len(self.requests),6)


class GeneratedUi(unittest.IsolatedAsyncioTestCase):
    def test_document(self):
        from channelkit import ui, ui_schema
        document = {"version": "1", "blocks": [{"id": "intro", "block": {"heading": "Hello"}}]}
        self.assertEqual(ui(document)["Ui"]["fallback"], "**Hello**")
        self.assertEqual(ui_schema()["properties"]["blocks"]["maxItems"], 100)
        with self.assertRaises(ChannelkitError):
            ui(dict(document, version="2"))

    def test_chart(self):
        from channelkit import ui
        chart = {"type": "gauge", "title": "Load", "labels": ["CPU"],
                 "series": [{"name": "Used", "values": [75]}]}
        doc = {"version": "1", "blocks": [{"id": "load", "block": {"chart": chart}}]}
        self.assertIn("75%", ui(doc)["Ui"]["fallback"])
        chart["series"][0]["values"] = [101]
        with self.assertRaises(ChannelkitError):
            ui(doc)

    def test_portable_plot(self):
        from channelkit import ui
        plot = {"version": "1", "title": "Traffic",
                "x": {"type": "numeric", "values": [1, 2, 5]},
                "series": [{"type": "step", "name": "Hits", "values": [7, 8, 9]}]}
        doc = {"version": "1", "blocks": [{"id": "traffic", "block": {"plot": plot}}]}
        self.assertIn("5 · Hits 9", ui(doc)["Ui"]["fallback"])
        plot["x"]["values"][2] = 1
        with self.assertRaises(ChannelkitError):
            ui(doc)

    async def test_plan_and_patch(self):
        from channelkit import patch_ui
        slack = Slack("test", "T1", "synthetic-token", "synthetic-secret")
        doc = {"version":"1","blocks":[{"id":"intro","block":{"heading":"Hello"}}]}
        updated = patch_ui(doc, 0, [{"append":{"id":"line","block":"divider"}}])
        self.assertEqual(updated["revision"], 1)
        self.assertEqual((await slack.plan_ui(updated))["blocks"], ["Native", "Native"])
        with self.assertRaises(ChannelkitError):
            patch_ui(updated, 0, [{"remove":"line"}])


if __name__ == '__main__':
    unittest.main()
