+++
title = "Waves are a legal order, and the engine's test terminates"
kind = "theorem"
status = "done"
depends_on = ["lean-rules", "thm-endless-test"]
+++

# Waves are a legal order, and the engine's test terminates

Firing every unstable vertex once, wave after wave, is a legal firing sequence
(`legal_sequenceOfWaves`); on a connected graph, waves reach a stable configuration or fire
every vertex within finitely many waves (`exists_runWavesUntilAllFired`). See [the entry](../entries/2026-12-23-lean-theory-of-firing.md).
