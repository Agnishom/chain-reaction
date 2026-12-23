+++
title = "Does online play look and feel right?"
kind = "question"
status = "open"
depends_on = ["play-online"]
+++

# Does online play look and feel right?

For the owner to try: `npm run dev` in `web/`, choose *Host online* on the start screen, and paste its
link into a second tab (or another device on the same network, served with `--host`). Points
the build decided on its own:

- The link drops the page's setup query; the setup comes from the host.
- Remote seats carry a link icon on the scoreboard, a struck-through one when disconnected; the
  lobby lists each seat's status.
- The bundle grew from about 0.3 MB to 6 MB of WebAssembly (1.8 MB gzipped), loaded for hot-seat
  play too. Splitting the networking into its own module, or `wasm-opt`, would cut it.
