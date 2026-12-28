"""Draw self-contained README diagrams. Run with --check to detect drift."""
import argparse
from html import escape
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]

# Accent, glyph, incoming context, input, outgoing context, output.
FLOWS = {
    'slack': ('ff9cce', 'hash', 'Channel mention', '@bot Build status?', 'Thread reply', 'All checks passed.'),
    'discord': ('a8acff', 'slash', 'Slash command', '/status', 'Original response', 'All systems online.'),
    'whatsapp': ('62e9b4', 'chat', 'Customer message', 'Where is my order?', 'Contextual reply', 'It arrives Friday.'),
    'teams': ('b6aeff', 'card', 'Team message', 'Which project?', 'Activity reply', 'Project Atlas'),
    'github': ('95e5ff', 'branch', 'Pull request', 'Review line 42', 'Review thread', 'Add a null check.'),
    'linear': ('baa3ff', 'layers', 'Agent Session', 'Triage this issue', 'Request for input', 'Assign to me?'),
    'x': ('d2e4ff', 'lock', 'Direct message', 'Can you help?', 'Private reply', 'What happened?'),
    'agentmail': ('ffbd78', 'mail', 'Inbox alias', 'help+billing', 'Threaded email', 'Re: Invoice copy'),
    'web': ('64e2ec', 'browser', 'Browser session', 'Show the forecast', 'SSE stream', 'Clear skies ...'),
    'core': ('70e4d0', 'chat', 'New mention', '@bot Hello!', 'Subscribed thread', 'Hello!'),
    'test-support': ('f8c478', 'code', 'Synthetic request', 'POST /messages', 'Loopback server', 'Captured headers'),
    'python': ('ffda72', 'code', 'Python coroutine', 'await slack.post(…)', 'Provider receipt', 'Message accepted'),
    'node': ('9bea8b', 'code', 'Node.js promise', 'await slack.post(…)', 'Provider receipt', 'Message accepted'),
    'providers': ('80dfff', 'layers', 'Offline transport', 'Synthetic events', 'Provider tour', 'Replies and SSE'),
    'hitl': ('ffb67e', 'check', 'Saved draft', 'Awaiting approval', 'After restart', 'Authorized reply'),
    'webhook-service': ('74eac8', 'store', 'HTTP receiver', 'Verified webhook', 'SQLite commit', 'Acknowledge HTTP'),
    'docs': ('99cbff', 'book', 'Choose a channel', 'Nine integrations', 'Build a handler', 'Guides and demos'),
}

# Icons in a 24-unit square, projected onto the top face of the stack.
ICONS = {
    'chat': 'M3 5Q3 3 5 3H19Q21 3 21 5V15Q21 17 19 17H11L5 21V17Q3 17 3 15ZM8 10H16',
    'mail': 'M2 5H22V19H2ZM2 5L12 13L22 5',
    'hash': 'M9 3L6 21M18 3L15 21M3 9H21M2 15H20',
    'slash': 'M16 2L8 22M5 8L2 12L5 16M19 8L22 12L19 16',
    'code': 'M8 5L1 12L8 19M16 5L23 12L16 19',
    'branch': 'M6 8V16M6 13Q18 13 18 8M3 5a3 3 0 1 0 6 0a3 3 0 1 0 -6 0M15 5a3 3 0 1 0 6 0a3 3 0 1 0 -6 0M3 19a3 3 0 1 0 6 0a3 3 0 1 0 -6 0',
    'card': 'M2 4H22V20H2ZM6 9H18M6 15H10M14 15H18',
    'layers': 'M2 8L12 2L22 8L12 14ZM2 13L12 19L22 13M5 19L12 23L19 19',
    'lock': 'M4 10H20V22H4ZM7 10V7A5 5 0 0 1 17 7V10M12 15V17',
    'browser': 'M2 4H22V20H2ZM2 9H22M6 14L8 16L6 18M12 17H16',
    'check': 'M3 12L9 18L21 5',
    'store': 'M3 6C3 1 21 1 21 6S3 11 3 6V18C3 23 21 23 21 18V6M3 12C3 17 21 17 21 12',
    'book': 'M12 6Q7 3 2 4V19Q7 18 12 21Q17 18 22 19V4Q17 3 12 6V21',
}


def canvas(title, color, art):
    return f'''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1080 252" width="1080" height="252" role="img">
<title>{escape(title)}</title>
<defs>
  <pattern id="dots" width="20" height="20" patternUnits="userSpaceOnUse"><circle cx="10" cy="10" r="1" fill="#91a4c4" opacity=".22"/></pattern>
  <linearGradient id="face" x2="1" y2="1"><stop stop-color="#fff"/><stop offset=".7" stop-color="#{color}"/></linearGradient>
  <radialGradient id="glow"><stop stop-color="#{color}" stop-opacity=".25"/><stop offset="1" stop-color="#{color}" stop-opacity="0"/></radialGradient>
</defs>
<rect width="1080" height="252" rx="20" fill="#0e1526"/>
<rect width="1080" height="252" rx="20" fill="url(#dots)"/>
<g font-family="Arial, Helvetica, sans-serif" stroke-linecap="round" stroke-linejoin="round">
{art}
</g>
</svg>
'''


def stack(x, glyph, color):
    face = 'M-84 -7L-11 -48Q0 -54 11 -48L84 -7Q96 0 84 7L11 48Q0 54 -11 48L-84 7Q-96 0 -84 -7Z'
    layers = ''.join(
        f'<path d="{face}" transform="translate(0 {y})" fill="{fill}" stroke="#{color}" stroke-width="2"/>'
        for y, fill in [(56, '#101b32'), (30, '#263651'), (5, '#192338'), (0, 'url(#face)')])
    return f'''<g transform="translate({x} 97)">
<ellipse rx="220" ry="120" cy="28" fill="url(#glow)"/>
{layers}
<path transform="matrix(2.1 1.18 -2.1 1.18 0 -28)" d="{ICONS[glyph]}" fill="none" stroke="#0e1931" stroke-width="2.3"/>
</g>'''


def panel(x, y, label, message, color):
    return f'''<g transform="translate({x} {y})">
<rect width="338" height="120" rx="18" fill="#182439" stroke="#41516a" stroke-width="1.5"/>
<circle cx="30" cy="35" r="6" fill="#{color}"/>
<text x="48" y="42" font-size="19" letter-spacing="1.5" font-weight="bold" fill="#{color}">{escape(label.upper())}</text>
<text x="24" y="88" font-size="29" font-weight="bold" fill="#f5f8ff">{escape(message)}</text>
</g>'''


def diagram(color, glyph, left, incoming, right, outgoing):
    title = f'{left} ({incoming}) → {right} ({outgoing})'
    art = f'''<path d="M380 100H405Q418 100 418 113V137Q418 150 431 150H493M590 108H640Q655 108 655 123V137Q655 152 670 152H695" fill="none" stroke="#{color}" stroke-width="3"/>
<path d="M685 142L696 152L685 162" fill="none" stroke="#{color}" stroke-width="3"/>
{panel(42, 40, left, incoming, 'aec5ea')}
{panel(700, 92, right, outgoing, color)}
{stack(540, glyph, color)}'''
    return canvas(title, color, art)


def cover(dark_logo):
    badge = dark_logo.replace('width="512" height="512"', 'x="48" y="56" width="86" height="86" stroke-linecap="butt"')
    art = f'''{badge}<text x="150" y="122" font-size="68" font-weight="bold" letter-spacing="-4" fill="#f5f8ff">Channel<tspan fill="#76efd1">kit</tspan></text>
<text x="53" y="178" font-size="29" fill="#c1d1ea">Messaging for your agents</text>
{stack(790, 'chat', '76efd1')}'''
    for i, (glyph, color) in enumerate([('mail','ffba87'),('hash','c3a3ff'),('code','88ceff'),('branch','76efd1')]):
        x = 590 if i < 2 else 990
        y = 63 if i % 2 == 0 else 189
        dx = 1 if i < 2 else -1
        dy = 1 if y == 63 else -1
        art += f'''<g transform="translate({x} {y})">
<path d="M0 0H{dx*66}L{dx*106} {dy*40}" fill="none" stroke="#{color}" stroke-width="2"/>
<circle cx="{dx*106}" cy="{dy*40}" r="4" fill="#{color}"/>
<rect x="-33" y="-33" width="66" height="66" rx="18" fill="#19263c" stroke="#{color}"/>
<path d="{ICONS[glyph]}" transform="translate(-18 -18) scale(1.5)" stroke="#{color}" fill="none" stroke-width="2"/>
</g>'''
    return canvas('Channelkit connects your Rust agent to chat, email, web and developer tools.', '76efd1', art)


def visuals():
    logo = (ROOT / 'logo.svg').read_text()
    dark = logo.replace('#081C3F', '#F4F7FC')
    yield ROOT / 'logo-dark.svg', dark
    yield ROOT / 'logo-mono.svg', logo.replace('#081C3F', '#111827').replace('#D4A43A', '#111827')
    yield ROOT / 'docs/visuals/channelkit.svg', cover(dark)
    for name, flow in FLOWS.items():
        crate = 'channelkit' if name == 'core' else f'channelkit-{name}'
        if (ROOT / 'crates' / crate).is_dir():
            path = ROOT / 'crates' / crate / 'docs/flow.svg'
        else:
            path = ROOT / f'docs/visuals/{name}.svg'
        yield path, diagram(*flow)


def generate(check=False):
    for path, content in visuals():
        if check:
            if not path.is_file() or path.read_text() != content:
                raise SystemExit(f'{path.name} needs regeneration. Run python3 scripts/readme_visuals.py')
        else:
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(content)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true')
    generate(parser.parse_args().check)
