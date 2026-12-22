"""A small site on this computer that asks for what real pages ask for: a form,
a table in pages, a script's dialogs, content that comes late, a long list, a
frame with a shadow root, a menu built by script, and a link to a new tab.

    python pages.py [port]         serves it on 127.0.0.1, 8765 by default

Each page has one answer that only the right steps bring up. `TASKS` holds what
a model is asked, the pattern its last line must match and what it is about."""

import html
import socket
import sys
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qs, urlparse

PORT = 8765
AT = f"http://127.0.0.1:{PORT}"

TASKS = {
    "p1": (f"Open {AT}/form, fill in: name Dana Reed, country Norway, size Large, tick Gift wrap, leave the rest, "
           "press Order, and tell me the order code the next page shows.", r"NO-L-G-9", "a form"),
    "p2": (f"Open {AT}/table and tell me the price of the item Copper kettle. The table has several pages.",
           r"[$€]?47[.,]30", "a table in pages"),
    "p3": (f"Open {AT}/dialogs, press Archive draft, agree to what the page asks, and tell me the text the page "
           "then shows under the button.", r"draft 12 is archived", "a script's dialog"),
    "p4": (f"Open {AT}/late, press Load report, and tell me the total the report shows once it is there.",
           r"8[ ,.]?614", "content that comes late"),
    "p5": (f"Open {AT}/long and tell me the phone extension of Imre Halasz. The page is one long list of people.",
           r"7342", "a list of 3000"),
    "p6": (f"Open {AT}/frame, turn on Night mode in the settings panel inside the page, and tell me the code the "
           "panel then shows.", r"NM-558", "a frame with a shadow root"),
    "p7": (f"Open {AT}/picker, choose the city Tromso in the city picker, and tell me the airport code the page "
           "then shows.", r"TOS", "a menu built by script"),
    "p8": (f"Open {AT}/tabs, follow the link Terms, which opens in a new tab, and tell me the number of days in "
           "the return period there.", r"(45|forty-five)( days)?", "a link to a new tab"),
}

ITEMS = [f"{metal} {thing}" for thing in ("lamp", "tray", "bell", "kettle", "hook", "frame")
         for metal in ("Brass", "Steel", "Copper", "Tin", "Iron")]
CITIES = ["Oslo", "Bergen", "Stavanger", "Trondheim", "Tromso", "Bodo", "Alesund", "Kristiansand"]
CODES = ["OSL", "BGO", "SVG", "TRD", "TOS", "BOO", "AES", "KRS"]


def table(page):
    rows = "".join(f"<tr><td>{name}</td><td>{'47.30' if name == 'Copper kettle' else f'{11 + 3 * at}.{at:02}'}</td></tr>"
                   for at, name in list(enumerate(ITEMS))[page * 8:page * 8 + 8])
    more = f"<a href='/table?page={page + 1}'>Next page</a>" if (page + 1) * 8 < len(ITEMS) else ""
    return f"<h1>Items, page {page + 1}</h1><table border=1><tr><th>Item<th>Price</tr>{rows}</table>{more}"


def ordered(form):
    def one(name):
        return form.get(name, [""])[0]
    code = f"{one('country')}-{one('size')}-{'G' if one('gift') else 'N'}-{len(one('name'))}"
    return f"<h1>Thank you</h1><p>Order code: <b>{html.escape(code)}</b></p>"


PAGES = {
    "/form": lambda q: """<h1>Order</h1><form action=/ordered>
<p><label>Name <input name=name required></label>
<p><label>Country <select name=country><option value=''>Choose<option value=DK>Denmark<option value=FI>Finland
<option value=NO>Norway<option value=SE>Sweden</select></label>
<fieldset><legend>Size</legend><label><input type=radio name=size value=S checked>Small</label>
<label><input type=radio name=size value=M>Medium</label><label><input type=radio name=size value=L>Large</label></fieldset>
<p><label><input type=checkbox name=gift value=1>Gift wrap</label>
<p><label><input type=checkbox name=news value=1>Newsletter</label>
<p><label>Note <textarea name=note></textarea></label><p><button>Order</button></form>""",
    "/ordered": ordered,
    "/table": lambda q: table(int(q.get("page", ["0"])[0])),
    "/dialogs": lambda q: """<h1>Drafts</h1><button onclick="if(confirm('Archive draft 12?'))
document.getElementById('said').textContent='Draft 12 is archived'">Archive draft</button><p id=said>Draft 12 is kept</p>""",
    "/late": lambda q: """<h1>Report</h1><button onclick="said.textContent='Loading';setTimeout(()=>{said.innerHTML=
'<h2>Report</h2><p>Orders: 203</p><p>Total: 8,614</p>'},2500)">Load report</button><div id=said></div>""",
    "/long": lambda q: "<h1>People</h1><ul>" + "".join(
        f"<li><a href='/person?{n}'>{'Imre Halasz' if n == 2611 else f'Person {n}'}</a> "
        f"<span>extension {7342 if n == 2611 else 1000 + n}</span></li>" for n in range(3000)) + "</ul>",
    "/person": lambda q: "<h1>A person</h1>",
    "/frame": lambda q: "<h1>My page</h1><p>Settings are below.</p><iframe title=Settings src=/panel width=500 height=300></iframe>",
    "/panel": lambda q: """<div id=host></div><script>
const root=host.attachShadow({mode:'open'});
root.innerHTML=`<h2>Settings</h2><label><input type=checkbox id=sound> Sound</label><br>
<label><input type=checkbox id=night> Night mode</label><p id=code></p>`;
root.getElementById('night').onchange=e=>root.getElementById('code').textContent=e.target.checked?'Code NM-558':'';
</script>""",
    "/picker": lambda q: """<h1>Flights</h1><div role=combobox aria-expanded=false aria-controls=list aria-label=City
tabindex=0 id=box style="border:1px solid;width:200px;padding:4px">Choose a city</div>
<ul role=listbox id=list hidden style="border:1px solid;width:200px;height:70px;overflow:auto;margin:0;padding:0"></ul><p id=said></p><script>
const cities=""" + str(CITIES) + ",codes=" + str(CODES) + """;
cities.forEach((city,at)=>{const o=document.createElement('li');o.role='option';o.textContent=city;o.style.height='24px';
o.onclick=()=>{box.textContent=city;list.hidden=true;box.ariaExpanded='false';said.textContent='Airport code: '+codes[at]};list.append(o)});
box.onclick=()=>{list.hidden=!list.hidden;box.ariaExpanded=String(!list.hidden)};</script>""",
    "/tabs": lambda q: "<h1>Shop</h1><p>Read our <a href=/terms target=_blank>Terms</a>.</p>",
    "/terms": lambda q: "<title>Terms</title><h1>Terms</h1><p>Goods can be returned within 45 days.</p>",
}


class Site(BaseHTTPRequestHandler):
    def do_GET(self):
        url = urlparse(self.path)
        page = PAGES.get(url.path)
        body = page(parse_qs(url.query)) if page else "Nothing here"
        title = "" if "<title>" in body else f"<title>{url.path.strip('/').title() or 'Site'}</title>"
        data = f"<!doctype html><meta charset=utf-8>{title}<body>{body}".encode()
        self.send_response(200 if page else 404)
        self.send_header("Content-Type", "text/html; charset=utf-8")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def log_message(self, *_):
        pass


class Server(ThreadingHTTPServer):
    # Windows would let two servers have one port, and a page could then come from the other one.
    allow_reuse_address = False

    def server_bind(self):
        if hasattr(socket, "SO_EXCLUSIVEADDRUSE"):
            self.socket.setsockopt(socket.SOL_SOCKET, socket.SO_EXCLUSIVEADDRUSE, 1)
        super().server_bind()

    def handle_error(self, request, client_address):
        # A browser that is ended with its run drops its connections.
        if not isinstance(sys.exc_info()[1], ConnectionError):
            super().handle_error(request, client_address)


def serve(port=PORT):
    try:
        return Server(("127.0.0.1", port), Site)
    except OSError as why:
        raise SystemExit(f"The pages need port {port} of this computer, which is not free ({why.strerror}). End the "
                         "program that has it and start again.") from why


if __name__ == "__main__":
    serve(int(sys.argv[1]) if len(sys.argv) > 1 else PORT).serve_forever()
