# Open the dashboard from your phone (Tailscale)

The maintainer: "I want to be able to open the dashboard from the phone ... I'm ok with it being accessed from a
browser, but still there are networking things to consider"; asked "do we mess with tailscale settings?" and agreed
to: one serve rule on this Mac, nothing tailnet-wide, never Funnel.

## What the user sees
- Settings, a section "Open on your phone": one switch, first its why in plain words ("See your PRs and press the
  buttons from your phone, over Tailscale, your private network. Nothing is opened to the internet."), then the
  detail smaller (the address, https or http, the command it runs).
- On: the address (`https://<mac>.<tailnet>.ts.net/?t=<token>`) as text with Copy, and a QR code of it (vendored
  small MIT QR lib, or a tiny encoder in Python; no network).
- States, each one plain line with its fix: Tailscale not installed (link to tailscale.com/download); not logged in
  / stopped ("Open Tailscale and log in"); no phone in the tailnet yet (no peer whose OS is iOS or Android: "Install
  Tailscale on your phone and log in with the same account"); HTTPS certificates off in the tailnet ("works over
  http; for https switch on HTTPS Certificates in the Tailscale admin console, DNS page" with the link); port 443
  (or 80) of this Mac's serve already used by something else: pr-watch does not take it, says so.

## What it does
- Find the CLI: `tailscale` on PATH, /usr/local/bin/tailscale, /opt/homebrew/bin/tailscale,
  /Applications/Tailscale.app/Contents/MacOS/Tailscale. State from `tailscale status --json` (BackendState,
  Self.DNSName, CertDomains, Peer[].OS).
- On: `tailscale serve --bg --https=443 http://127.0.0.1:<port>` when CertDomains is non-empty, else
  `--http=80`. Read `tailscale serve status --json` first and never replace a rule that is not pr-watch's.
- Off: remove only pr-watch's rule (`tailscale serve --https=443 off` / `--http=80 off`), never `serve reset`.
- Config key `phone_access` (bool, default false). The server re-points the rule at start when its port changed;
  Uninstall removes the rule.
- Never Funnel. Never touch ACLs, the admin console, other devices or Tailscale's own settings.

## Safety
- Requests through serve arrive from 127.0.0.1 with Host `<mac>.<tailnet>.ts.net`: accept that Host only while
  phone_access is on; the token stays required. Serve adds `Tailscale-User-Login`: with it present, accept only the
  Mac's own Tailscale user (Self.UserID's login), so another person in a shared tailnet is refused (403, plain page).
- The terminal (when it exists) and setup/uninstall/update endpoints answer only a 127.0.0.1/localhost Host.
- The page already moves ?t= out of the URL? If not: after load, replace the URL without the token (history
  keeps no token) and keep it in sessionStorage.

## Tests
- A fake `tailscale` in tests (like tests/fake-gh): status json variants, serve status, records the commands it got.
  Never the real tailscale.
- Switch on/off runs the right commands (https vs http), keeps a foreign rule, re-points on a port change, uninstall
  removes it; Host and Tailscale-User-Login rules (right user 200, other user 403, unknown Host 403 while off);
  local-only endpoints refuse the ts.net Host. Settings shows each state line.
- DECISIONS rule: "Phone access goes through Tailscale serve on this Mac only" with the maintainer's words.
