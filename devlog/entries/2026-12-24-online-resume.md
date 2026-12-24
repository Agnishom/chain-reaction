+++
title = "Decided: save games in progress on every device, and resume online games"
date = 2026-12-24
tags = ["web", "mobile", "online", "decision"]
items = ["online-mobile", "phone-essentials", "online-host-resume"]
+++

The owner decided that games in progress are saved, with all players saving their progress
locally and a protocol to restore a game. The agreed design
([online-resume](../../docs/design/online-resume.md)): every device keeps its game in
`localStorage`, the host saving each move before sending it so that its record stays the
authority; an app switch is a pause, with only *Leave game* closing a session (not `pagehide`); a
killed host or guest resumes with its saved key, the host under the same endpoint id and link;
and `Join` carries the game's id, its length and a hash, so that the host can check a returning
guest's record (protocol version 3). Guests whose host never returns keep their copy to analyse
or finish against the computer; nothing is forfeited automatically. Local games are saved first,
in `phone-essentials`; online saving and resuming are `online-mobile`, which absorbs
`online-host-resume` (now dropped).
