# phone

Open on your phone: the dashboard on your phone over the same Wi-Fi. While Settings' switch is on, the dashboard
listens a second time, on this Mac's local network address (never a VPN's, never every interface), and answers only
devices of that network; the token is still needed. It stops by itself on another network than the one it was
turned on in. Settings shows the address and its QR code. Once, at start after an update from the release before
Same Wi-Fi, the rule that release left in the old VPN goes, and phone access starts off. Moved in from the top (the
item "Move-out: the phone").

## What it takes

- From core: `core.files` (`write_json`), `core.log` (`SETTINGS_LOG`), `core.host` (its type).
- From the host: `log` (settings.log's lines, for the Activity panel) and `report` (the Errors panel).
- From the dashboard, as a `Top` (`top.py`), built by `dashboard/server.py` from its own parts: the settings now,
  its port and token, its request handler (the listener serves it too), whether config.json is there, its reads and
  save, and DRY_RUN.
- From the environment: `PR_WATCH_NETWORK` (a file that stands for this Mac's network, the tests'),
  `PR_WATCH_PHONE_CLIENTS` (one more range let in, the tests' browser), `PR_WATCH_PHONE_EVERY` (the look's turn) and
  the old VPN's command for the cleanup (`phone_legacy.py`).

## What it gives

It hooks one point, `routes`: `GET /api/phone` (what Settings shows, with the QR code) and `POST /api/phone`
(`{"on": true|false}`, the switch). Each name is typed.

| Name | What it does | Who calls it |
|---|---|---|
| `register(host, top)` | hooks the routes, and gives back the dashboard's phone access (`Access`): `listener`, `loop(state_dir)` (`state_dir()`: the folder as it is at each turn), `stop()` | `dashboard/server.py` |
| `Access` | the phone access `register` gives: the listener following the switch and the network, Settings' answer and switch, the cleanup at start | `dashboard/server.py` |
| `Top` | what the dashboard's parts must be (`top.py`) | `dashboard/server.py` |
| `plain(address)` | an address without its brackets or zone, lower case | `dashboard/server.py` (who may come in) |
| `allowed_client(address, cidr)` | a device of this network: a private address in its range | `dashboard/server.py` (who may come in) |
| `forget(state_dir)` | forgets the network it was turned on in | `bin/phonectl.py` (uninstall's `off`) |

## The files it owns

`<state_dir>/phone.json`: the network phone access was turned on in (its router's address and hardware address,
and a label). The release before Same Wi-Fi wrote its old rule there; the cleanup reads it once, then removes it.
`phone_access` in config.json is the top's: only this switch, `phonectl.py off` and the one-time cleanup at start
(off, after an update from the release before Same Wi-Fi) change it.

## Its parts

| File | Job |
|---|---|
| `api.py` | what it gives |
| `phone.py` | this Mac's network, which network is the same, who is a device of it, and the second listener |
| `access.py` | the phone access as the dashboard runs it: follow, loop, stop, answer, switch, the cleanup at start |
| `routes.py` | Settings' addresses |
| `qr.py` | the QR code, as an SVG (`qr.py "<text>"` prints one) |
| `phone_legacy.py` | the one-time cleanup of the old VPN rule |
| `top.py` | what it takes of the dashboard (`Top`) |

## Its tests

`tests/` in this folder, seconds: no install, no dashboard, no Chrome. `test_access.py`: the switch and the answer
through the routes, the listener with a handler of the test's, its stop and the cleanup, on the test kit, with a
`Top` of the test's. `test_network.py`: who is a device of the network, which network is this Mac's.
`test_qr.py`: known codes, every size. `test_api.py`: the contract, the names above, each typed, and pyright finds
no fault in the modules (`tests/typecheck.py`, on this Mac only). The dashboard keeps `tests/test_phone.py`: the
listener through the real dashboard, who may open it, the pages and uninstall's `off`.
