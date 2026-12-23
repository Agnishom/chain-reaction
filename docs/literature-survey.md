# Literature survey (2026-12-23)

The full results of the literature survey run on 2026-12-23: what is known about Chain Reaction and
the theory behind it. The [devlog entry](../devlog/entries/2026-12-23-literature-survey.md)
summarises it and records what follows for the project.

How it was made: four agents searched the web from different angles (the game itself, chip-firing
without a sink, parallel chip-firing, coloured and competitive variants); for each angle a second
agent checked that every source exists and that its statements and hypotheses are quoted
correctly, correcting or dropping what it could not confirm; a final agent wrote the synthesis
below. The text is kept as the agents wrote it, apart from the note below.

Verification levels: **read** (the statement was read in the source), **2nd** or **second-hand**
(seen restated in a source that was read), **snippet** (only a search result or bibliographic
record), **memory** (not seen in any source), **ours** (a deduction of ours, in no source).

> **Note.** Section 2 reads our "finding (4)" as "some fixed vertex is empty at every moment" and
> objects to it. The finding is that at every moment *some* vertex is empty, the vertex varying,
> as proved in `firstMoveK₂_owner` (`theory/ChainReaction/Counterexamples.lean`). That is
> consistent with every vertex firing infinitely often.

The "findings (1)–(4)" referred to are ours, as stated to the agents: (1) chip counts, odometers
and owners after a move do not depend on the firing order; (2) a stabilization never ends iff
every vertex fires; (3) a stable configuration holds at most 2m − n chips, so a never-ending
stabilization is forced after 2m − n + 1 moves; (4) vertices can be empty inside a never-ending
stabilization.

## Synthesis

Tags used below: **[read]** means a checker read the statement in the source during this run. **[2nd]** means it was seen only as restated in a source that was read. **[snippet]** means only a search snippet or bibliographic record was seen. **[memory]** means it was not seen in any source. **[ours]** means our own deduction, not stated in any source. Klivans theorem numbers come from the author-hosted PDF and may differ from the printed edition.

### 1. Short answer

Partly. Taken one move at a time, the game is textbook material. A move adds a chip and stabilizes, which is sinkless chip-firing on a finite connected undirected graph (Björner–Lovász–Shor 1991). Findings (1)–(3) are classical facts there, or follow from them at once.

The game itself also has a studied ancestor: the uncoloured **toppling game**. It was proposed by G. Puleo at the Illinois REGS programme in 2010/11 and is studied in Bonato–Kinnersley–Prałat 2014. It has the same dynamics and the same end rule (the mover wins when a stabilization never ends). It differs in three ways: no owners, chips may go on any vertex, and exactly two players.

Our exact game has no published theory: no winner results, no complexity results, no solved boards. By "our exact game" I mean owners, capture, placement on an empty or own vertex, L players, and the mover winning an endless stabilization. The closest statement is MathOverflow 30251. It uses our mechanic but a different win condition.

### 2. What the game is in known terms, and what applies directly

**Setting.** Our setting is the sinkless chip-firing game of Björner–Lovász–Shor (BLS): threshold deg(v), sequential firing. Owners have no standard counterpart.

**Finding (1): chip counts and odometers do not depend on firing order.**
- Klivans, *The Mathematics of Chip-Firing* (CRC 2018), Thm 2.2.2 [read]. This is local and global confluence. The remark after it says every stabilizing sequence has the same length and the same per-vertex firing counts.
- Holroyd–Levine–Mészáros–Peres–Propp–Wilson 2008, Lemma 2.2 [read]. It holds on any digraph with no sink needed. It is monotone: if one legal history ends stable, no other legal history fires any vertex more often. This is the most convenient form to formalize.
- Björner–Lovász 1992, Thm 1.1 [2nd, via Hujter–Tóthmérész 2019, Thm 2.5]. It is a dichotomy: either every legal game runs forever, or every one ends with the same length, the same final configuration and the same firing counts. So "never ends" is a property of the configuration, not of the firing order.
- Least action principle:
  - Klivans Lemma 2.6.18 [read] assumes a sink.
  - The sinkless form is Fey–Levine–Peres 2010 (J. Stat. Phys. 138), Lemma 2.3 [read]. It requires the competing odometer to be ℕ-valued.
- **Owners: no source covers them.** The argument [ours] runs as follows.
  - The configuration before the move is stable, so only the vertex where the chip was added is unstable at first, and it belongs to the mover.
  - Every chip that moves comes from the mover's vertices, so every chip that moves is the mover's.
  - So after the move, v is the mover's exactly when v is nonempty and either v is where the chip was added or some neighbour of v has positive odometer. Otherwise v keeps its owner.
  - Owners are therefore a function of the odometer.
  - The same argument fits Bond–Levine, *Abelian networks I* (SIAM J. DM 30, 2016): Thm 4.6, with Lemmas 4.3 and 4.4 [read]. Within one stabilization the input alphabet has a single letter (the mover's chip), so the state (count, owner) is trivially abelian [ours].
- **Caveat.** Chips with identities can break confluence: labelled chip-firing on ℤ, Hopkins–McConville–Propp, EJC 24(3) P3.13 (2017) [read]. Our argument depends on only one colour moving.

**Finding (2): a stabilization never ends iff every vertex fires.**
- This is exactly in Klivans [read]:
  - Lemma 2.3.1: if it never stabilizes, every vertex fires infinitely often. The proof uses connectedness.
  - Lemma 2.3.2: if every vertex fires, it never stabilizes.
  - Cor 2.3.3: it is finite iff some vertex never fires.
- Also:
  - Bonato–Kinnersley–Prałat Lemma 3 [read]: if every vertex fires, the configuration is volatile.
  - Hujter–Tóthmérész, EJC 78 (2019), Lemma 2.7 [read]: on strongly connected digraphs, every vertex fires infinitely often in any infinite game.
  - Goldberg (arXiv:1411.1652), Lemma 4.1 [read], credits Tardos with "some vertex never fires".
- Fey–Levine–Peres give a ℤ^d example of an infinite avalanche in which every site fires only finitely often [read]. It shows why we need a finite graph.

**Finding (3): a stable configuration has at most 2m − n chips.**
- Klivans Thm 2.3.6, credited to BLS91 [read], has three parts:
  - N > 2m − n implies the stabilization is infinite.
  - N < m implies it is finite.
  - For m ≤ N ≤ 2m − n both kinds exist. The book constructs a non-stabilizing configuration only for N = m.
- BKP restates the thresholds [read].
- After k moves there are k chips. So the game ends at some move in the window [m, 2m − n + 1] [ours].
- The REGS page states the same window for the uncoloured game, and notes that on a tree the window is the single point n − 1 [read].
- **A caveat specific to us:** a player can have no legal move once every vertex is owned by someone else. This cannot happen on trees [ours]: before move n − 1 there are at most n − 2 chips, so some vertex is empty.
- Whether the game can end at move m under our placement rule is open.

**Finding (4): vertices can be empty forever. Read literally, this needs restating.**
- Klivans Lemma 2.3.1, which is half of our own finding (2), says every vertex fires infinitely often in an endless stabilization. A vertex holds at least deg(v) ≥ 1 chips whenever it fires, so for n ≥ 2 no vertex is empty at every moment.
- The finding is presumably meant relative to particular sampling times, for example infinitely often, or at the boundaries between rounds under some schedule. It should be stated that way in Lean.
- The relevant literature is parallel chip-firing ("waves"):
  - Bitar–Goles, TCS 92(2) (1992) [snippet]: periods 1 or 2 on trees.
  - Jiang, arXiv:1003.0943, Prop 2.5 [read]: an orbit is periodic iff every vertex fires equally often in it.
  - Kiwi–Ndoundam–Tchuente–Goles, TCS 136 (1994) [2nd]: periods of length exp(Ω(√(n log n))).
- Our final stabilization starts with N ≤ 2m − n + 1 < 2m chips. So it can never reach the fixed point where every vertex fires every round, and its wave period is at least 2 [ours].
- At N = 2m − n + 1 exactly:
  - Ji–Li–Wang, arXiv:2408.10508, Thm 1 [read]: no period 3 or 4.
  - Wang–Lannan, arXiv:2608.04153 (Aug 2026), Thm 1.2 [read]: period exactly 2. This is unrefereed, and the authors state that the proof was found by an LLM.

### 3. What is known about the game itself: little

**History.**
- *Hexplode*, by Jane Ansell, PCW Magazine 1983, has exactly our rules: threshold equal to degree, placement on an empty or own cell, capture. The source is a fan page [read]; the date is not confirmed in the magazine.
- Wikipedia's "Abelian sandpile model" article notes that Hexplode is the sandpile model with players placing grains [read].
- A 1984 "Critical Mass" type-in is named as an ancestor of the 1992 Amiga *Atoms* [read]. The magazine is unidentified.
- Other versions [read]:
  - Atari ST *Chain Reaction* (1992).
  - xchain, from an Acorn lineage. Its man page says: "Whoever goes first has quite an advantage."
  - The Android *Chain Reaction* (2–8 players, 9×6 board), as described on the Brilliant wiki.
- All of these end by elimination, not by an endless stabilization.
- KJumpingCube is a different game [read]. A cell fires when it holds more than deg(v) points and keeps the remainder.

**Complexity.**
- Nothing exists for the game itself.
- Moore–Nilsson, J. Stat. Phys. 96 (1999) [read]: predicting a sandpile's final state is P-complete on lattices of dimension 3 or more, with a sink. That concerns the cost of one move.
- [ours] Deciding the winner is in PSPACE:
  - The game lasts at most 2m − n + 1 moves.
  - One move can be simulated until it is stable or every vertex has fired. By finding (2) that decides the move.
  - The simulation takes polynomially many firings. Klivans Lemma 2.4.4 [read] says neighbouring odometers differ by at most N, and N ≤ 2m − n + 1. So while some vertex is unfired, every odometer is at most N·diam.
- No hardness result is known for any version.

**AI and solved boards.**
- Only hobby work exists: minimax, MCTS, an AlphaZero tutorial [snippet], and an ITB student paper (2025, different opening rule) [read].
- "Jenkins–Frayn" appears only on a seminar wiki [snippet]; I could not confirm the paper exists.
- No board of any size has been solved.

### 4. Related coloured and competitive variants

- **Uncoloured toppling game.**
  - REGS problem page "Games built on chip-firing" [read]:
    - the length window |E| ≤ length ≤ 2|E| − |V| + 1, which is n − 1 on trees, so parity decides;
    - cycles last n or n + 1 moves;
    - Conjecture 1: player 1 wins on every K_n. It is proved for odd n and checked by computer for small even n.
  - Bonato–Kinnersley–Prałat, DMTCS 16(3) (2014) 229–252 [read], on the variant where Max plays to prolong the game and Min to shorten it:
    - Thm 1: 0.5964 n² < t(K_n) < 0.6372 n².
    - Thm 2: the random graph G(n,p).
    - Thm 5: an exact volatility test on K_n.
    - Thm 6, credited to Cranston–West ("in preparation", apparently never published): the lengths with Max first and with Min first differ by at most 1.
  - Reiniger's 2018 blog [read]: player 1 wins on K_n for n ≤ 10 (by computer), and the summer group proved the odd case. This is unpublished.
- **MathOverflow 30251** (J. B. Lewis, 2010; the game called "Chaos") [read].
  - It has our mechanic for two players, including owners and placement on an unclaimed or own vertex. The win condition is to colour the whole graph.
  - Player 1 wins on K_n and player 2 wins on the path with 3 vertices.
  - An answer argues informally that player 1 wins on the n-cycle iff n is odd.
  - An endless stabilization fires every vertex, so it also colours the whole graph. Our endings are therefore wins under its rule too, but not conversely. Its results do not transfer directly.
- **Labelled chip-firing** [read]: Hopkins–McConville–Propp 2017; Klivans–Liscio, arXiv:2006.12324. Labels steer the chips there; there is no capture.
- **Abelian networks** [read]: Bond–Levine 2016, and Chan–Levine, Mem. AMS 276 (2022) no. 1358, for networks that never halt. This is the general order-independence framework.
- **Peripheral**: CGT of sowing games (Erickson 1996) [snippet]; two-component sandpiles (Alcaraz–Pyatov–Rittenberg 2009) [read].

### 5. What appears not to be known: where the project could contribute

1. **Who wins the coloured game, on any family.**
   - Trees are trivial [ours]. The game always lasts n − 1 moves and a legal move always exists, so with players numbered from 1 in turn order, player ((n − 2) mod L) + 1 wins.
   - Cycles: the window is {n, n + 1}. How capture and the placement rule change the uncoloured answer is open.
   - K_n is open even without colours, for even n > 10.
2. **Order independence of owners and the game's end window.** These have not been written down anywhere. No Lean or Mathlib formalization of BLS Thm 2.3.6, Klivans Lemmas 2.3.1–2.3.2 or BKP Lemma 3 turned up, but nobody searched for one specifically, so this is unchecked.
3. **Positions where the player to move has no legal move.** These are a rules question specific to us. Related open questions: can the game end exactly at move m, and for which reachable configurations with m ≤ N ≤ 2m − n does the stabilization never end? (BKP Thm 5 settles volatility on K_n.)
4. **Complexity.** We have a PSPACE upper bound [ours]. No lower bound is known for any version.
5. **A precise version of finding (4)**, and the wave periods of the final stabilization in the range m ≤ N ≤ 2m − n.
6. **Machine-checking Wang–Lannan Thm 1.2.** Its proof is unrefereed and LLM-found. A natural first step is its Lemma 3.4: activity below 1/2 implies N ≤ 2m − n, which extends our finding (3).

### 6. Reading list (best first)

1. **C. J. Klivans, *The Mathematics of Chip-Firing*, CRC 2018, Ch. 2.** It covers findings (1)–(3) with proofs ready for Lean: Thm 2.2.2, Lemmas 2.3.1–2.3.2, Cor 2.3.3, Thm 2.3.6, Thm 2.4.3 and Lemma 2.4.4. https://www.dam.brown.edu/people/cklivans/Chip-Firing.pdf
2. **A. Bonato, W. B. Kinnersley, P. Prałat, "Toppling numbers of complete and random graphs", DMTCS 16(3) (2014) 229–252.** The only refereed paper on the uncoloured game; its hypotheses match ours. https://dmtcs.episciences.org/2084 (arXiv:1305.1677)
3. **REGS page, "Games built on chip-firing" (Illinois).** The origin of the game, the length bounds, and the K_n conjecture. http://dwest.web.illinois.edu/regs/gamechip.html
4. **MathOverflow 30251, "Who wins this two-player game based on the sandpile model?"** The coloured mechanic with a different win rule.
5. **Holroyd et al., "Chip-firing and rotor-routing on directed graphs", In and Out of Equilibrium 2, Progr. Probab. 60 (2008) 331–364, Lemma 2.2.** The cleanest sinkless order-independence lemma. arXiv:0801.3306
6. **A. Björner, L. Lovász, P. W. Shor, "Chip-firing games on graphs", Eur. J. Combin. 12(4) (1991) 283–291.** The primary source. It is paywalled and was not read [snippet]; its theorem numbers are unverified, so cite it through Klivans.
7. **B. Bond, L. Levine, "Abelian networks I", SIAM J. DM 30 (2016) 856–874.** The general framework behind the order-independence of owners. arXiv:1309.3445
8. **T.-Y. Jiang, arXiv:1003.0943, and D. Ji, M. Li, D. Wang, arXiv:2408.10508.** Parallel chip-firing, for a precise version of finding (4) and the dynamics of the final stabilization.

## Sources by angle (as verified)

### The game itself

The earlier summary mostly holds up, with a few corrections and additions. On your question: there is no rigorous theory of the coloured game (Chain Reaction / Critical Mass / Atoms / Hexplode). The well-known theory that applies is chip-firing (Björner–Lovász–Shor 1991). The closest studied game is the uncoloured "toppling game": the same play and the same end rule (the last mover wins once firing never stops), but no capture, chips may go on any vertex, and exactly two players. It was proposed by Greg Puleo at the Illinois REGS programme (the REGS page dates the problem 2010 and says it was presented in 2011; Bonato–Kinnersley–Prałat say 2011). The main published paper is Bonato–Kinnersley–Prałat, DMTCS 16:3 (2014), 229–252.

I read the BKP arXiv PDF (v1) in full. Checked against it:
- **Setting:** finite, simple, undirected graphs, no sink; firing is sequential (one vertex at a time) and allowed when c(v) ≥ deg(v); the game starts with no chips and Max moves first.
- **What BKP attribute to BLS [3]:** volatility does not depend on firing order (a volatile configuration stays volatile after any firings), and maximal firing lists from a non-volatile configuration all end in the same stable configuration. Every volatile configuration has at least |E| chips, and every configuration with at least 2|E|−|V|+1 chips is volatile.
- **Lemma 3:** if some list of firings fires every vertex at least once, the configuration is volatile. The proof orders vertices by their last firing; the first of them ends with at least deg chips, a contradiction.
- **Lemma 4:** domination preserves volatility.
- **Theorem 1:** 0.596400 n² < t(K_n) < 0.637152 n² for large n.
- **Theorem 2:** t(G(n,p)) = (1+o(1)) p t(K_n) a.a.s. when pn ≥ n^{2/√log n}.

Missed in the earlier summary:
- **Theorem 5:** a configuration of K_n with every c(v) ≤ n−1 is volatile iff the vertices can be ordered so that c(v_i) ≥ n−i.
- **Theorem 6:** credited to Cranston–West [8]: on any graph, the Max-start and Min-start game lengths differ by at most 1.
- **Reference [8], corrected:** BKP list Cranston–West, "On the length of the toppling game", as "in preparation", not as a 2014 preprint. I found no published version.

The REGS page (read) confirms:
- the length bounds |E| ≤ length ≤ 2|E|−|V|+1;
- on trees the bounds coincide (n−1 moves), so the winner is fixed by parity;
- Conjecture 1: player 1 wins on every K_n. REGS students proved it for odd n, and it was checked by computer for small even n;
- Cranston's at-most-1 result, his conjecture that the two values are equal only on trees, and cycles giving n or n+1 depending on parity and who starts;
- the citation of MathOverflow question 30251 ("Who wins this two-player game based on the sandpile model?", J. B. Lewis). I could not open MathOverflow, so that question was not checked directly.

New source: Ben Reiniger's 2018 blog (read). For the last-mover-wins game on K_n it reports a computer check that the first player wins for n ≤ 10 and a proof for odd n. That is informal, but it is the best available status of REGS Conjecture 1.

I could not open the primary BLS paper (ScienceDirect and zbMATH returned 403). Its existence and bibliographic data are confirmed through MaRDI/zbMATH 0729.05048. Wikipedia (read) states the N < |E| ⇒ finite and N > 2|E|−|V| ⇒ infinite thresholds and order independence. The claim that every vertex fires infinitely often in an infinite game, which is the other direction of your finding (2), I only recall from memory; I did not see it in any source.

The game-history sources check out, with corrections:
- **xchain:** the man page says "Whoever goes first has quite an advantage."
- **Hexplode, a stronger ancestor than reported:** a fan page (read) says Jane Ansell published it in PCW Magazine in 1983, with exactly our rules (place on an empty or own hex, explode when the count reaches the number of adjoining sides, i.e. the degree, and capture). That is earlier than the 1984 "Critical Mass" type-in, which is still unidentified.
- **KJumpingCube:** confirmed. A cube jumps when it has more points than neighbours (threshold degree+1) and keeps the remainder; it was inspired by an unnamed Commodore 64 game.
- **ITB paper:** confirmed. Ahmad Syafiq, dated 1 June 2025; 5×5 grid, uniform critical mass 4; play only on own cells except an empty cell on the first turn; depth 5; second-player advantage attributed to that opening rule.
- **Medium AlphaZero (Sept 2022) and the CIC booklet:** they exist, but I could not read their contents.
- **CodinGame:** search snippets say it is a two-player game drawn after 200 turns, won when the opponent has no cells once each player has moved at least once.

I found no complexity result and no solved board for any version.

- **A. Bonato, W. B. Kinnersley, P. Prałat, 'Toppling numbers of complete and random graphs', Discrete Mathematics & Theoretical Computer Science 16:3 (2014) 229–252 (published 17 Nov 2014); DOI 10.46298/dmtcs.2084; arXiv:1305.1677 (v1, 7 May 2013); HAL hal-01188898** (read in source)  
  https://dmtcs.episciences.org/2084  
  *Results:* Setting:
- Finite, simple, undirected graphs with no sink.
- A vertex may fire when c(v) ≥ deg(v); firing is sequential.
- Volatile = some infinite legal firing sequence exists.
- Toppling game: start with no chips; Max and Min alternate, each adding one chip to any vertex; Max moves first; the game ends when a volatile configuration is reached. t(G) = game length under optimal play.

Attributed to Björner–Lovász–Shor [3]:
- Volatility does not depend on firing order (a volatile configuration stays volatile after any list of firings).
- From a non-volatile configuration, any two maximal firing lists give the same stable configuration.
- Every volatile configuration has ≥ |E| chips.
- Every configuration with ≥ 2|E|−|V|+1 chips is volatile.

Numbered results:
- Lemma 3: if some list of firings fires every vertex at least once, then c is volatile. Proof: order vertices by their last firing; the first has ≥ deg chips at the end.
- Lemma 4: if c1 dominates c2 and c2 is volatile, c1 is volatile.
- Theorem 5: a configuration of K_n with every c(v) ≤ n−1 is volatile iff there is an ordering with c(v_i) ≥ n−i.
- Theorem 6 (credited to Cranston–West [8]): toppling game and Min-start game lengths differ by at most 1 on any graph.
- Lemma 7: in-chip invariance under firing on K_n.
- Theorem 1: 0.596400 n² < t(K_n) < 0.637152 n² for sufficiently large n.
- Theorem 2: for pn ≥ n^{2/√log n}, a.a.s. t(G(n,p)) = (1+o(1)) p t(K_n), via a fractional game (Theorem 11).

Provenance:
- The game was suggested by Gregory Puleo to a University of Illinois research group in 2011 and studied by Cranston and West [8].
- Ref [8] is 'D.W. Cranston and D.B. West, On the length of the toppling game, in preparation'.
- Ref [17] is the REGS page.  
  *Relevance:* This is the uncoloured version of our game with the same end condition. It gives citable statements for:
- finding (1), firing-order independence of chip counts (owners are our addition);
- finding (3), at most 2m−n chips while stable, so a volatile configuration is forced after 2m−n+1 moves;
- the 'every vertex fires ⇒ never-ending' direction of finding (2), via Lemma 3.

The 'never-ending ⇒ every vertex fires (infinitely often)' direction is not stated here. Theorem 5 is a useful test for volatility on K_n.

Corrections to the earlier summary: Cranston–West is 'in preparation', not a 2014 preprint. The earlier summary also left out Theorems 5 and 6.
- **D. B. West (ed.), REGS problem page 'Games built on chip-firing' (2010); originator Greg Puleo, presented by Ben Reiniger, REGS 2011, University of Illinois** (read in source)  
  http://dwest.web.illinois.edu/regs/gamechip.html  
  *Results:* Rules: two players alternate on a connected graph; each turn places a token on any vertex, then vertices with ≥ degree tokens topple until none can. If toppling never stops, the last player to move wins.

Background:
- Inspired by 'Chaos', a REGS 2010 game by Joel Lewis based on the sandpile model.
- The toppling phase is BLS 1991 chip-firing.

Known facts:
- Toppling order does not matter.
- The game lasts at most 2|E|−|V|+1 and at least |E| turns.
- On trees the bounds coincide (n−1 moves), so parity decides the winner.

Conjecture 1: Player 1 wins on every complete graph.
- Proved by REGS students for odd n.
- Checked computationally for small even n.
- The fetched paraphrase also mentions an n²−3n+3 game length when the second player prolongs the game; treat that detail with caution.

Max/Min toppling game: Question 2 asks for t(K_n) and when t(G) meets either bound. Question 3: Cranston showed the Max-start and Min-start values differ by at most 1 and conjectures equality only on trees.

Cycles:
- odd n: Max-start n+1, Min-start n;
- even n: Max-start n, Min-start n+1.

References: BLS, Europ. J. Combin. 12 (1991) 283–291; J. B. Lewis, 'Who wins this two-player game based on the sandpile model?', MathOverflow.  
  *Relevance:* This is the closest serious theory to our game: the same end rule (the mover wins a never-ending stabilization), without colours or the placement restriction.

My inference, not stated in any source: the tree parity result carries over to the coloured game with any number of players. The chip total equals the number of moves, at most n−2 chips before move n−1 leaves an empty vertex (so a legal move exists), and m = 2m−n+1 = n−1 on a tree.

REGS Conjecture 1 suggests an analogous coloured question on K_n.
- **B. Reiniger, 'Combinatorial games' (blog post), 1 July 2018** (read in source)  
  https://bmreiniger.github.io/blog/2018/07/01/combinatorial-games  
  *Results:* The author describes variants of a game introduced as 'Chaos', based on chip-firing/sandpile ('toppling'). Players alternately add a chip to a vertex of a graph; between turns, vertices with ≥ degree chips send one chip to each neighbour; firing may go on forever, which ends the game.

Two impartial variants on complete graphs:
- Last play wins: a script finds that the first player wins on every K_n with up to ten vertices, and 'We did actually manage to prove that the first player wins when the number of vertices is odd.'
- Max/min: optimal play defines the 'game chip number'; small values are listed and a pattern is asked for.

The post links the REGS page.  
  *Relevance:* This source was missed by the earlier summary. It is the best available status of REGS Conjecture 1: a computer check up to n = 10 and a proof for odd n (not published). It is a natural baseline to compare against the coloured, placement-restricted game on K_n.
- **A. Björner, L. Lovász, P. W. Shor, 'Chip-firing games on graphs', European J. Combin. 12(4) (1991) 283–291; DOI 10.1016/S0195-6698(13)80111-4; zbMATH 0729.05048** (search snippet only)  
  https://doi.org/10.1016/S0195-6698(13)80111-4  
  *Results:* Existence and bibliographic data were confirmed via the MaRDI portal (zbMATH 0729.05048; keywords: degree, game, graph, number of edges, terminating configuration). ScienceDirect and zbMATH returned 403, so I could not read the paper.

Secondhand confirmation:
- BKP 2014 (read): order independence, ≥ |E| chips for volatility, and ≥ 2|E|−|V|+1 chips ⇒ volatile, on undirected graphs.
- Wikipedia 'Chip-firing game' (read): fewer chips than edges ⇒ always finite; more than 2|E|−|V| ⇒ always infinite; firing counts and the final state do not depend on order (citing BLS).

From memory only, not seen in any source this session: in an infinite game on a connected graph every vertex fires infinitely often; for |E| ≤ N ≤ 2|E|−|V| both outcomes occur, depending on the configuration.  
  *Relevance:* This is the primary source for findings (1)–(3). The 'infinite ⇒ every vertex fires infinitely often' half of finding (2) should be checked against the paper itself before citing; I could not verify it.
- **Wikipedia, 'Chip-firing game'** (read in source)  
  https://en.wikipedia.org/wiki/Chip-firing_game  
  *Results:* Verbatim:
- 'If the number of chips is less than the number of edges, the game is always finite.'
- 'If the number of chips is more than twice the number of edges minus the number of vertices, the game is always infinite.'
- Order independence: 'the number of times each vertex fires, and the eventual stable state, do not depend on the order of firing events' (cited to BLS 1991).

It makes no statement about every vertex firing.  
  *Relevance:* This is a secondary confirmation of the BLS thresholds behind findings (1) and (3), for readers without journal access.
- **Hexplode v2 (BBC Micro/Acorn Electron), fan release page on itch.io (user electrongreg); original game by Jane Ansell, PCW Magazine, 1983** (read in source)  
  https://electrongreg.itch.io/hexplode-v2  
  *Results:* The page says the original Hexplode was Jane Ansell's two-player hexagonal game, 'originally published in PCW Magazine, 1983'.

Rules:
- add a piece to an empty hexagon or one in your colour;
- when a hexagon's count reaches its number of adjoining sides, it explodes and captures the neighbours;
- chain reactions follow.

Separately, Wikipedia 'Abelian sandpile model' (read) says Hexplode is 'based around the Abelian sandpile model on a finite hexagonal grid' with grains 'placed by players'.  
  *Relevance:* This is the earliest dated instance found of exactly our rule family: threshold = degree, empty-or-own placement, capture. It predates the 1984 'Critical Mass' type-in.

The 1983 date comes from a fan page. I could not find the original PCW issue (I searched a Sept 1984 PCW OCR text for 'Hexplode' and found nothing).
- **Wikipedia, 'Abelian sandpile model', Cultural references section** (read in source)  
  https://en.wikipedia.org/wiki/Abelian_sandpile_model  
  *Results:* Verbatim: 'The computer game Hexplode is based around the Abelian sandpile model on a finite hexagonal grid' ... 'where instead of random grain placement, grains are placed by players.'  
  *Relevance:* Shows that the link between the game family and the sandpile model is acknowledged.
- **Atarimania entry: 'Chain Reaction' (Atari ST, 1992), coders Stephen Taylor & Colin Whitehead, GFA BASIC, no publisher; separate ST Format (UK) 1995 version** (read in source)  
  https://www.atarimania.com/game-atari-st-chain-reaction_8888.html  
  *Results:* Object: 'to be the only person left with atoms on the board at the end of the game.'

Rules:
- a corner cell explodes with two atoms, an edge cell with three, others with four;
- an exploding cell 'fires an atom into each cell next to it' and captures those cells;
- captured cells at critical mass explode in turn;
- you play only on an empty cell or one you own.

It also lists an ST Format 1995 version.  
  *Relevance:* This is an early dated instance of exactly our ruleset on the grid. Its end condition is elimination, not a never-ending stabilization.

The '2–6 players' detail in the earlier summary did not appear in the text I retrieved; treat it as unverified.
- **LaunchBox Games Database: 'Atoms' (Commodore Amiga, 1992, Michele Berionne) and 'Atoms!' (Amiga, 1992, Tom Kuhn)** (read in source)  
  https://gamesdb.launchbox-app.com/games/details/160317-atoms  
  *Results:* Verbatim: 'Atoms is one of the many unofficial remakes of the 1984 type-in game Critical Mass.'

The game:
- up to four players, adding pieces to a grid;
- a crowded cell bursts into its neighbours, possibly in a chain;
- captured pieces take the active player's colour;
- the goal is to eliminate all opponents.

A search snippet of /games/details/160318-atoms (Atoms!) gives the same 1984 Critical Mass remake wording.  
  *Relevance:* This is the only source naming a 1984 type-in 'Critical Mass' as the ancestor; the magazine is still unidentified. Do not confuse it with Sirius's 1983/84 text adventure or Durell's 1985 shoot-'em-up of the same name. Hexplode (1983) appears to predate it.
- **xchain(6) man page (Ubuntu bionic), written for Unix by Alistair Cunningham** (read in source)  
  https://manpages.ubuntu.com/manpages/bionic/man6/xchain.6.html  
  *Results:* 8×8 board. Maximum values: corner 1, edge 2, interior 3; a square exceeding its maximum explodes, so the threshold equals the degree.

On explosion it 'becomes unowned, and it's value is reset to 0'; the touching squares become the exploder's and are incremented.

Verbatim:
- win: 'When there is only one person left, they are the winner.'
- origin: 'First seen many years ago on the (as it was then) Acorn Archimedes. Original author unknown.'
- first mover: 'Whoever goes first has quite an advantage. To offset this, a random first person can be chosen.'  
  *Relevance:* This shows an Acorn lineage and an informal belief in a first-mover advantage. Correction: the exact wording is 'Whoever goes first has quite an advantage', not 'to offset the first-mover advantage'.
- **KDE KJumpingCube Handbook (program: Matthias Kiefer 1998–99, Ian Wadham 2012–13)** (read in source)  
  https://docs.kde.org/trunk_kf6/en/kjumpingcube/kjumpingcube/rules_and_tips.html  
  *Results:* Verbatim:
- 'At the start of the game, each cube has one point, is painted in a neutral color and has no owner.'
- 'If a cube has more points than it has neighbors, one point jumps to each of the neighbors.'
- The neighbours become the mover's, with their points; cascades follow.
- 'The winner is the player who ends up owning all the cubes.'

Credits page: 'inspired by a game that came out for the Commodore 64 and other early home computers', original author unknown.  
  *Relevance:* A variant: the threshold is degree+1 and the cube keeps the remainder, unlike our threshold of exactly deg(v). The earlier summary was correct; it is now read in source rather than snippet only.
- **Brilliant Math & Science Wiki, 'Chain Reaction (Game)'** (read in source)  
  https://brilliant.org/wiki/chain-reaction-game/  
  *Results:* Verbatim:
- 'Chain reaction is a deterministic combinatorial game of perfect information for 2 - 8 players.'
- 'It was originally developed by Buddy-Matt Entertainment for Android.'

Other content:
- the common board is 9×6;
- a cell explodes when its orbs equal its critical mass;
- 'The winner is the one who eliminates every other player's orbs.';
- a heuristic scoring function, with the remark that the naive orb-count heuristic 'turns out to be very wrong'.

There is no theorem, proof or complexity result. The page says the heuristic is 'not guaranteed to be an indicative of a dominant strategy'. The wiki is archived.  
  *Relevance:* This is the source of the modern rules and the 9×6 default. Its strategy claims are heuristics only.
- **Ahmad Syafiq (13523135), 'Design and Implementation of a Minimax-Based AI Agent in the Chain Reaction Game', Makalah IF2211 Strategi Algoritma, Semester II 2024/2025, Institut Teknologi Bandung (dated Bandung, 1 June 2025)** (read in source)  
  https://informatika.stei.itb.ac.id/~rinaldi.munir/Stmik/2024-2025/Makalah2025/Makalah-IF2211-Strategi-Algoritma-2025%20(71).pdf  
  *Results:* The game is adapted from JindoBlu's '2 Player games' mobile app:
- 5×5 grid, uniform critical mass 4;
- play only in cells you control, 'except during the first turn where an empty cell was permitted'.

The agent uses minimax with alpha-beta at depth five.

The abstract says the second player's advantage, 'due to the game's asymmetric opening rules', significantly affects outcomes: the second player can respond next to the first move and cause an early capture, with examples including a quick 15-move win as second player.  
  *Relevance:* This is a small-sample AI study. Its turn-order effect comes from an opening rule absent from our formulation, and its uniform threshold departs from threshold = degree.
- **notshridhar, 'chain-reaction-ai' (GitHub repository)** (read in source)  
  https://github.com/notshridhar/chain-reaction-ai  
  *Results:* README: Random ('picks from valid moves'), MCTS ('Naive Monte Carlo Tree Search that simulates games randomly. Needs long time to be good enough.'), Minimax ('Very hard to beat because of the aggressive static board evaluation function'). There are no benchmarks.  
  *Relevance:* This is typical of the hobby AI literature: qualitative claims only.
- **'AlphaZero from scratch in PyTorch for the game of Chain Reaction — Part 1', Medium (author handle bentou.pub), September 2022** (search snippet only)  
  https://medium.com/@bentou.pub/alphazero-from-scratch-in-pytorch-for-the-game-of-chain-reaction-part-1-8cffdc399233  
  *Results:* The article exists and is a two-part AlphaZero implementation tutorial; the snippet mentions handling explosions with a breadth-first queue. The earlier summary's 'modest bot that beats a random agent' aim was not visible in any snippet I saw.  
  *Relevance:* This is the only reinforcement-learning attempt found, with no strength measurements confirmed.
- **Rajan Kumar, Rohan Babbar, 'Chain Reaction Game', project booklet, Cluster Innovation Centre, University of Delhi** (search snippet only)  
  https://cic.du.ac.in/userfiles/downloads/ProjectBooklets/Chain%20Reaction%20Game.pdf  
  *Results:* A PDF with this title is indexed at cic.du.ac.in, but the indexed snippet shows only acknowledgments. The minimax / alpha-beta / killer-move claims and the author names in the earlier summary could not be confirmed.  
  *Relevance:* This is a student AI project with unverified content and low value.
- **CodinGame multiplayer bot-programming arena 'Chain Reaction'** (search snippet only)  
  https://www.codingame.com/multiplayer/bot-programming/chain-reaction-1  
  *Results:* Per the snippet:
- a two-player game; an exploding cell gives each orthogonal neighbour an orb and captures it;
- the game is a draw after 200 turns;
- a player wins when the opponent has no cells, after each player has moved at least once.  
  *Relevance:* A competitive bot arena exists, using elimination with a turn cap rather than our end rule.

*Open questions from this angle:* 1. Is there a theory of the coloured game? I found none. Every published or semi-published result (REGS page, Bonato–Kinnersley–Prałat 2014, the Reiniger blog, the unpublished Cranston–West work) concerns the uncoloured, unrestricted, two-player toppling game. Three of our findings seem new as stated for the coloured game:
- owners do not depend on firing order, because only the mover's chips move;
- the game ends exactly when every vertex fires;
- vertices can stay empty forever inside a never-ending stabilization.

2. A citable primary statement that infinite firing fires every vertex infinitely often on connected graphs. BKP only state 'every vertex fires ⇒ volatile' (Lemma 3). The converse should be checked in BLS 1991 itself, which I could not open. A Lean proof of both directions would be a clean contribution.

3. Which toppling-game results carry over (my inference, not in any source):
- the bounds m ≤ length ≤ 2m−n+1;
- on trees, length exactly n−1 for any number of players and any play, because an empty vertex always exists, so a legal move does too.
Does capture plus empty-or-own placement change who wins on cycles (uncoloured: n or n+1) or on K_n? REGS Conjecture 1 (player 1 wins on K_n) is proved only for odd n, with a computer check up to n = 10; the even-n case is open even without colours.

4. Cranston–West, 'On the length of the toppling game', is cited as 'in preparation' in 2013/2014. I found no published version. Its Max-start/Min-start result (BKP Theorem 6) is citable only through BKP.

5. Complexity: I found no hardness result for Chain Reaction, Critical Mass, Atoms, Hexplode or the toppling game. Solved boards: I found no exhaustive solution of any small grid. The first-mover advantage (xchain) and the second-player advantage (ITB, caused by an asymmetric opening rule) are anecdotes.

6. History: the 1983 PCW Hexplode (Jane Ansell) date comes from a fan page and has not been confirmed in the magazine. The 1984 'Critical Mass' type-in is still unidentified.

7. End conditions: every real implementation ends by elimination (Hexplode, Atari ST, xchain, Brilliant, CodinGame with a 200-turn draw rule). Our end rule (the mover wins a never-ending stabilization) is the toppling game's. No source compares the two.

### Chip-firing without a sink

I checked the summary source by source, and it largely holds up. Every source exists with the stated authors, venue and year. The theorem numbers I could check are correct, except for minor wording slips in a few places. Below are the corrections, followed by sources that were missing.

How I checked:
- Klivans's book: I downloaded the author-hosted PDF and extracted its text with Ghostscript. Every Klivans number below was read in that PDF.
- Hujter–Tóthmérész, Goldberg, Fey–Levine–Peres (FLP) and Holroyd et al.: I read their ar5iv pages with WebFetch.
- Björner–Lovász 1992 (BL92): the full-text PDF could not be fetched. The EMIS mirror returned an HTML block page, and the scispace copy was empty.
- Björner–Lovász–Shor 1991 (BLS91) and Tardos 1988: paywalled, so I saw neither paper itself.

Corrections:

(a) Klivans, "The Mathematics of Chip-Firing" (CRC 2018). All of these numbers are correct in the author PDF: Thm 2.2.2, Lemmas 2.3.1 and 2.3.2, Cor 2.3.3, Thm 2.3.6, Thm 2.4.3, Lemma 2.4.4, Lemma 2.6.18, Thm 3.1.3, Thm 4.2.2, and Exercises 2.8.7, 2.8.8 and 2.8.16.
- Hypotheses to keep in mind:
  - Sec. 2.6 opens with "For the remainder of the chapter, if not otherwise stated, we assume all graphs have a sink". So Lemma 2.6.18, the least action principle, is stated for graphs with a sink.
  - The proof of Thm 2.3.6(2) constructs a non-stabilizing configuration only at N = m. For m < N ≤ 2m − n it gives none.
  - The proof of Thm 2.3.6(1) says "for any simple graph Σ deg(v) = 2m". The same holds for loopless multigraphs.
  - The proof of Thm 2.4.3 cites Lemma 2.3.2 for "some vertex never fires". Logically that fact is Cor 2.3.3.
- Missed items in the book:
  - Exercise 2.8.12: if a configuration stabilizes, the number of firings is at most 2nN/λ₁, where λ₁ is the smallest nonzero Laplacian eigenvalue.
  - Thm 6.5.11 [BL92]: on a strongly connected digraph, fewer chips than the maximum number of edge-disjoint directed cycles means the configuration stabilizes. On an undirected graph seen as a digraph, each edge is a 2-cycle, which recovers N < m.
  - Prop 6.5.13 [BL92]: if a legal sequence fires each site v at least h_v times, then c does not stabilize. Here h is the primitive kernel vector of Δᵀ; this is the digraph analogue of Lemma 2.3.2.
  - Thm 6.5.15 [Eri91]: exponential stabilization times on digraphs.

(b) BL92, Thm 1.1. The number is confirmed: Hujter–Tóthmérész label their Thm 2.5 "([4, Theorem 1.1])". Their statement includes "the number of times a given vertex is fired is the same in every maximal legal game". They also note that BL92 proved it, and the lemma that every vertex fires infinitely often in an infinite game, only for nonnegative distributions. Their own proof allows negative entries. The bound |E| − |V| comes from a pigeonhole remark citing BL92, not from a numbered result.

(c) "Strongly convergent". This is Eriksson's term for games in which every play has the same length: his 1993 dissertation "Strongly convergent games and Coxeter groups", and "Strong convergence and a game of numbers", Eur. J. Combin. 17 (1996). BL92 credit Eriksson with a more general version of their Thm 1.1, which allows edges to be redrawn after each firing.

(d) Goldberg.
- Thm 2.1 is the dichotomy: "either every legal game can be continued indefinitely, or every legal game terminates after the same number of moves…". The summary's paraphrase dropped the first branch.
- In Sec. 3, "N ≤ 2m − n in a terminating game" is attributed to BLS, but "N < m means every distribution terminates" carries no attribution.
- On Tardos's slow example, Goldberg says only that it "does take O(n⁴) moves". The Θ(n⁴) claim comes from Klivans Ex. 2.8.8.

(e) Wikipedia. The three bullets about the chip-count regimes have no inline citation. Only the sentences on antimatroids and order independence cite BLS91 and Knauer (2009).

(f) Holroyd et al. Lemma 2.2 holds on any digraph; no sink is needed. The paper attributes it to [Dha90] and [DF91]. Venue confirmed: In and Out of Equilibrium 2, Progr. Probab. 60, Birkhäuser 2008, pp. 331–364, doi 10.1007/978-3-7643-8786-0_17.

(g) Bibliographic details confirmed:
- Hujter–Tóthmérész: Eur. J. Combin. 78 (2019) 90–104, doi 10.1016/j.ejc.2019.01.007.
- Bond–Levine: SIAM J. Discrete Math. 30 (2016) 856–874, doi 10.1137/15M1030984.
- Dhar: PRL 64(14) (1990) 1613–1616.
- Eriksson: PAMS 112(4) (1991) 1203–1205.
- Biggs: J. Algebraic Combin. 9 (1999) 25–45. In Biggs's variant, one vertex is always in debt.

On finding (1): our claim that owners are order-independent is consistent with the literature, and probably easiest to justify directly. Within one stabilization, every chip that moves has the mover's colour. So the final owner of v depends only on whether v was the placement vertex or v or a neighbour of v fired, and firing counts are order-independent (BL92 Thm 1.1; Holroyd et al. Lemma 2.2). In general, labelled or coloured chips break confluence: Hopkins–McConville–Propp show this for labelled chip-firing on Z.

On finding (4): the relevant literature is about parallel chip-firing, where all unstable vertices fire at once:
- Bitar–Goles 1992: eventually periodic, with period 1 or 2 on trees.
- Kiwi et al. 1994: periods can be exponentially long.
- Levine (ETDS, published online 2010): a devil's staircase on the complete graph.
- Ji–Li–Wang 2024 and Wang–Lannan 2026: parallel games with 2m − n < N < 2m chips have period 2.

Our game's forced endless stabilization at move 2m − n + 1 has N = 2m − n + 1 chips, which falls in exactly that range.

- **C. J. Klivans, The Mathematics of Chip-Firing, CRC Press (Discrete Mathematics and Its Applications), 2018. Author-hosted PDF.** (read in source)  
  https://www.dam.brown.edu/people/cklivans/Chip-Firing.pdf  
  *Results:* Numbers checked in the author PDF:
- Thm 2.2.2 (Commutativity), with two parts: (1) local confluence (diamond), (2) global confluence. The remark after it: every stabilizing sequence has the same length, and each site fires the same number of times.
- Lemma 2.3.1: never stabilizes ⇒ every vertex fires infinitely often. The proof uses connectedness.
- Lemma 2.3.2: if every vertex can legally fire at least once, the process never stabilizes (look at the vertex that stopped firing first).
- Cor 2.3.3: the process is finite ⇔ some vertex never fires.
- Thm 2.3.6 [BLS91], for G finite connected with n vertices, m edges and N chips: (1) N > 2m − n ⇒ infinite; (2) m ≤ N ≤ 2m − n ⇒ both kinds exist (the non-stabilizing one is constructed only at N = m, via an acyclic orientation); (3) N < m ⇒ finite.
- Thm 2.4.3 [Tar88]: on an undirected graph, stabilization takes at most 2mnd firings. Lemma 2.4.4: neighbouring firing counts differ by at most N.
- Ex 2.8.12: eigenvalue bound 2nN/λ₁.
- Ex 2.8.8: Tardos's bound is best possible, Θ(n⁴).
- Ex 2.8.7: in the regime N > 2m − n there are paths of different lengths from a configuration back to itself.
- Ex 2.8.16: a critical configuration with deg(q) chips placed on q does not stabilize.
- Lemma 2.6.18 (Least Action Principle): d = stab(c) = c − Δz and c − Δw stable ⇒ w ≥ z. Stated in Sec. 2.6, which assumes a sink for the rest of the chapter.
- Thm 3.1.3: #critical = #superstable = #spanning trees.
- Thm 4.2.2: |S(G)| = #critical = #superstable = #spanning trees = det Δ_q.
- Ch. 6, digraphs without a sink: Thm 6.5.11 [BL92], fewer chips than the maximum number of edge-disjoint directed cycles ⇒ stabilizes; Prop 6.5.13 [BL92], each v fires at least h_v times ⇒ no stabilization; Thm 6.5.15 [Eri91], exponential toppling time.  
  *Relevance:* Main reference for findings (1)–(3). Thm 2.3.6(1) is our 2m − n bound. Thm 2.3.6(3) shows the game cannot end before move m. Our derived window [m, 2m − n + 1] and 'exactly n − 1 on trees' follow, though they are not stated in the book. Cor 2.3.3 with Lemmas 2.3.1 and 2.3.2 is finding (2). The least action principle here assumes a sink; without one, w ≥ 0 must be assumed (as in FLP).
- **A. Björner, L. Lovász, P. W. Shor, Chip-firing games on graphs, European Journal of Combinatorics 12(4) (1991) 283–291, doi:10.1016/S0195-6698(13)80111-4, MR1120415, zbMATH 0729.05048.** (search snippet only)  
  https://portal.mardi4nfdi.de/wiki/Publication:805639  
  *Results:* Original source of the three chip-count regimes on undirected connected graphs (via Klivans Thm 2.3.6), of the dichotomy that the game is either always finite or always infinite with fixed firing counts (via Goldberg Thm 2.1), and of the eigenvalue bound s ≤ 2nN/λ₂ (via Goldberg Thm 3.3). The antimatroid structure of firing orders is cited to it by Wikipedia, together with Knauer 2009.  
  *Relevance:* Primary citation for findings (1)–(3). Bibliographic data confirmed by MaRDI, the Klivans bibliography and Wikipedia. The paper is paywalled and I did not read it; its content is known only through secondary restatements.
- **A. Björner, L. Lovász, Chip-firing games on directed graphs, Journal of Algebraic Combinatorics 1(4) (1992) 305–328, doi:10.1023/A:1022467132614, MR1203679.** (search snippet only)  
  https://emis.univie.ac.at/journals/JACO/Volume1_4/l31v67681vv718ll.html  
  *Results:* - Thm 1.1 (number confirmed through Hujter–Tóthmérész's citation '[4, Theorem 1.1]'): on a digraph, either every legal game can be continued forever, or every legal game terminates after the same number of moves with the same final distribution, and each vertex fires the same number of times in every maximal legal game. Proved for nonnegative distributions.
- Also: in an infinite game on a strongly connected digraph, every vertex fires infinitely often.
- Klivans Thm 6.5.11: fewer chips than the maximum number of edge-disjoint directed cycles ⇒ stabilizes.
- Klivans Prop 6.5.13: if a legal sequence fires each v at least h_v times, there is no stabilization.
- Search snippets: BL92 credit Eriksson with a more general Thm 1.1 for 'mutating' graphs, and mention topics including periodicity, reachability and probabilistic aspects.  
  *Relevance:* Cleanest statement of the dichotomy behind findings (1) and (2): 'never ends' is a property of the configuration, not of the firing order. I could not read the full text: the EMIS PDF returned an HTML block page and the scispace copy was empty.
- **B. Hujter, L. Tóthmérész, Chip-firing based methods in the Riemann–Roch theory of directed graphs, European Journal of Combinatorics 78 (2019) 90–104, doi:10.1016/j.ejc.2019.01.007; arXiv:1511.03568.** (read in source)  
  https://ar5iv.labs.arxiv.org/html/1511.03568  
  *Results:* - Thm 2.5 ([4, Theorem 1.1], i.e. BL92): either every legal game can be continued indefinitely, or every legal game terminates after the same number of moves with the same final distribution. 'Moreover, the number of times a given vertex is fired is the same in every maximal legal game.' The authors note that BL92 proved it only for nonnegative distributions, and that the proof also works with negative entries.
- Lemma 2.7: on a strongly connected digraph, in any infinite legal game every vertex fires infinitely often. Integer distributions with negative entries are allowed.
- A legal firing needs x(v) ≥ outdeg(v).
- A pigeonhole remark citing BL92 (not a numbered result): degree > |E| − |V| ⇒ non-terminating, where |E| counts arcs; for an undirected graph this is 2m − n.  
  *Relevance:* Verbatim modern restatement of BL92 Thm 1.1, the order independence of firing counts used in finding (1). Lemma 2.7 extends finding (2). Volume and pages were confirmed by a library catalogue search snippet; the theorems were read on ar5iv.
- **G. Tardos, Polynomial bound for a chip firing game on graphs, SIAM Journal on Discrete Mathematics 1(3) (1988) 397–398, doi:10.1137/0401039, MR955655.** (search snippet only)  
  https://epubs.siam.org/doi/10.1137/0401039  
  *Results:* - A terminating game on an undirected graph terminates within polynomially many firings: Goldberg Thm 3.1 states s ≤ nND; Klivans Thm 2.4.3 states 2mnd.
- An example needing order n⁴ firings: Goldberg says 'O(n⁴)'; Klivans Ex 2.8.8 says the bound is best possible, Θ(n⁴).
- Goldberg Lemma 4.1 credits Tardos with 'at least one vertex has not fired during a terminating game'.
- Eriksson's abstract also credits Tardos with the polynomial bound for undirected graphs.  
  *Relevance:* Bounds the length of a single finite stabilization in our game. An early source for the 'some vertex never fires' half of finding (2). Paywalled; I did not read it.
- **F. Goldberg, Chip-firing may be much faster than you think, arXiv:1411.1652 (2014).** (read in source)  
  https://ar5iv.labs.arxiv.org/html/1411.1652  
  *Results:* - Thm 2.1 (BLS): either every legal game can be continued indefinitely, or every legal game terminates after the same number of moves (with the same final position and fixed per-vertex firing counts).
- Sec. 3: 'in a terminating game we must necessarily have N ≤ 2m − n' (attributed to BLS); 'if N < m then every initial distribution with N chips will terminate' (unattributed).
- Thm 3.1 (Tardos): s ≤ nND, with D the diameter.
- Thm 3.3 (BLS): s ≤ 2nN/λ₂.
- Lemma 4.1 (Tardos): at least one vertex has not fired in a terminating game.
- Main new result: a bound via the Laplacian pseudo-inverse (Thm 4.4).  
  *Relevance:* An independent restatement of the BLS and Tardos facts behind findings (1)–(3). It is an arXiv preprint; I did not check for a journal version.
- **A. Fey, L. Levine, Y. Peres, Growth rates and explosions in sandpiles, Journal of Statistical Physics 138(1–3) (2010) 143–159; arXiv:0901.3805.** (read in source)  
  https://ar5iv.labs.arxiv.org/html/0901.3805  
  *Results:* Setting: Z^d, not a finite graph.
- Lemma 2.1 (abelian property): if some finite legal toppling procedure stabilizes η, then every legal procedure is finite, with the same toppling counts.
- Lemma 2.2: if η stabilizes, then u(x) = 0 for some x.
- Lemma 2.3 (least action principle): η not exploding with odometer u, and u₁: Z^d → N stabilizing for η ⇒ u₁ ≥ u.
- 'If every site topples at least once, then η must be exploding.'
- An example in which adding one particle produces an infinite avalanche, yet each site topples only finitely many times. So 'exploding' is strictly stronger than an infinite avalanche on Z^d.  
  *Relevance:* Standard least action principle. Its requirement that u₁ take values in N is the hypothesis needed on our sinkless finite graphs. The infinite-volume example shows why finiteness and connectedness are needed in finding (2). Journal data confirmed in the Klivans bibliography.
- **A. E. Holroyd, L. Levine, K. Mészáros, Y. Peres, J. Propp, D. B. Wilson, Chip-firing and rotor-routing on directed graphs, in: In and Out of Equilibrium 2 (V. Sidoravicius, M. E. Vares, eds.), Progress in Probability 60, Birkhäuser, 2008, pp. 331–364, doi:10.1007/978-3-7643-8786-0_17; arXiv:0801.3306.** (read in source)  
  https://ar5iv.labs.arxiv.org/html/0801.3306  
  *Results:* - Lemma 2.2 (any digraph, no sink needed; attributed to [Dha90] and [DF91]): for two legal histories from the same configuration, if σ_n is stable then m ≤ n and no vertex fires more times in the second; if both end stable, then m = n, the final configurations agree, and firing counts agree.
- Lemma 2.4: with a global sink, every configuration stabilizes.
- Lemma 2.5: chip-addition operators commute (global sink).
- Def 2.11: recurrent = stable and accessible.
- Lemma 2.8: |S(G)| = det of the reduced Laplacian.
- Cor 3.18: matrix-tree theorem for oriented spanning trees.  
  *Relevance:* Lemma 2.2 is the monotone, sequence-level form of order independence and a convenient lemma to formalize for finding (1). It needs no sink, so it applies directly. Venue confirmed by search.
- **Wikipedia, 'Chip-firing game' (accessed 2026-12-23).** (read in source)  
  https://en.wikipedia.org/wiki/Chip-firing_game  
  *Results:* - In words: fewer chips than edges ⇒ always finite; at least as many ⇒ can be infinite; more than 2|E| − |V| ⇒ always infinite. These bullets have no inline citation.
- 'For finite chip-firing games, the possible orders of firing events can be described by an antimatroid', from which order independence of firing counts and the final state follows. Cited to BLS91 and Knauer (2009), 'Chip-firing, antimatroids, and polyhedra'.  
  *Relevance:* Quick confirmation of the regimes in finding (3). Correction: the regimes are not cited to BLS91 in the article; only the antimatroid sentences are.
- **K. Eriksson, No polynomial bound for the chip firing game on directed graphs, Proceedings of the AMS 112(4) (1991) 1203–1205, doi:10.1090/S0002-9939-1991-1065944-3.** (search snippet only)  
  https://www.ams.org/journals/proc/1991-112-04/S0002-9939-1991-1065944-3  
  *Results:* Some terminating chip-firing games on directed graphs need exponentially many firings (Klivans Thm 6.5.15, a construction on a directed wheel). Tardos's polynomial bound does not carry over to digraphs.  
  *Relevance:* The polynomial bound on stabilization length depends on the graph being undirected, as ours is. Volume and pages confirmed by the AMS page snippet and the Klivans bibliography.
- **K. Eriksson, Strong convergence and a game of numbers, European Journal of Combinatorics 17 (1996), doi:10.1006/eujc.1996.0031; and Eriksson's dissertation 'Strongly convergent games and Coxeter groups' (KTH, 1993).** (search snippet only)  
  https://portal.mardi4nfdi.de/wiki/Publication:1916058  
  *Results:* 'Strongly convergent' games: games in which every play reaches the end in the same number of steps whatever the order. The dissertation proves that strong convergence is equivalent to the 'polygon property'. BL92 credit Eriksson with a generalization of their Thm 1.1. The page range of the 1996 paper (379–390) is from memory.  
  *Relevance:* Source for the term 'strongly convergent' used in the summary, and a general abstract framework (polygon or diamond property implies strong convergence) for order independence in finding (1).
- **P. Bak, C. Tang, K. Wiesenfeld, Self-organized criticality: an explanation of the 1/f noise, Phys. Rev. Lett. 59(4) (1987) 381–384, doi:10.1103/PhysRevLett.59.381; Self-organized criticality, Phys. Rev. A 38(1) (1988) 364–374. D. Dhar, Self-organized critical state of sandpile automaton models, Phys. Rev. Lett. 64(14) (1990) 1613–1616, doi:10.1103/PhysRevLett.64.1613.** (search snippet only)  
  https://courses.physics.ucsd.edu/2016/Spring/physics235/BTW-PRL.pdf  
  *Results:* - BTW introduced the sandpile model, which has a dissipative boundary (a sink).
- Dhar characterized the critical state of the abelian sandpile and began its algebraic theory (abelian property, recurrent configurations).  
  *Relevance:* Historical origin of the abelian property in finding (1). These models have a sink, so they always stabilize; our sinkless setting is BLS/BL92 territory. All citation data confirmed by search and the Klivans bibliography.
- **N. L. Biggs, Chip-firing and the critical group of a graph, Journal of Algebraic Combinatorics 9(1) (1999) 25–45, doi:10.1023/A:1018611014097.** (search snippet only)  
  https://link.springer.com/article/10.1023/A:1018611014097  
  *Results:* A variant of the game in which one vertex is always in debt. The stable recurrent configurations form an abelian group (the critical group), whose order is the number of spanning trees.  
  *Relevance:* Background on the sandpile and critical group. Not directly needed: we have no sink.
- **C. Merino, The chip-firing game, Discrete Mathematics 302(1–3) (2005) 188–210, doi:10.1016/j.disc.2004.07.033.** (search snippet only)  
  https://portal.mardi4nfdi.de/wiki/Publication:2575794  
  *Results:* A survey of chip-firing (bibliographic data confirmed). I did not check its contents.  
  *Relevance:* Further reading only.
- **B. Bond, L. Levine, Abelian networks I. Foundations and examples, SIAM Journal on Discrete Mathematics 30(2) (2016) 856–874, doi:10.1137/15M1030984; arXiv:1309.3445.** (search snippet only)  
  https://epubs.siam.org/doi/10.1137/15M1030984  
  *Results:* A general framework of processors on the vertices of a graph whose outputs do not depend on the order in which inputs are processed. Proves a least action principle and a halting dichotomy for abelian networks, with non-unary examples ('oil and water', abelian mobile agents). Later parts (II–IV) treat halting, critical groups and nonhalting dynamics.  
  *Relevance:* Missed source. The natural general setting for order independence beyond plain chip-firing. Our coloured process is unary within one stabilization, since all moving chips have the mover's colour, so it fits as plain chip-firing plus a function of the odometer. Across moves, owner-tracking is not obviously an abelian network. Abstract read via search; theorems not checked.
- **S. Hopkins, T. McConville, J. Propp, Sorting via chip-firing, Electronic Journal of Combinatorics 24(3) (2017) #P3.13, doi:10.37236/6823; arXiv:1612.06816.** (search snippet only)  
  https://www.combinatorics.org/ojs/index.php/eljc/article/view/v24i3p13  
  *Results:* Labelled chip-firing on the infinite path Z: confluent, and it sorts the chips, when the number of chips is even. Not all initial configurations are confluent in the labelled process. The proof uses the fact that unlabelled stabilization preserves a natural partial order.  
  *Relevance:* Missed source. The closest published model of chips with identities. It shows that distinguishable chips can break order independence, so our owner-independence argument rests on all moving chips having the same colour within one stabilization.
- **J. Bitar, E. Goles, Parallel chip firing games on graphs, Theoretical Computer Science 92(2) (1992) 291–300.** (search snippet only)  
  https://ftp.math.utah.edu/pub/tex/bib/idx/tcs1990/92/2/291_300.html  
  *Results:* Introduces parallel chip-firing, in which all unstable vertices fire simultaneously. Every game on a finite graph is eventually periodic; on trees the period is 1 or 2. Bitar conjectured period ≤ |V|; Kiwi et al. (1994) disproved this with periods exp(Ω(√(n log n))).  
  *Relevance:* Missed source for finding (4), the long-run behaviour of endless stabilizations, which depends on the firing schedule. Venue from a bibliography record; results from secondary sources (Jiang, arXiv:1003.0943).
- **D. Ji, M. Li, D. Wang, Non-Stabilizing Parallel Chip-Firing Games, arXiv:2408.10508 (2024); D. Wang, N. Lannan, All parallel chip-firing games with 2|E|−|V| < |σ| < 2|E| have period 2, arXiv:2608.04153 (Aug 2026). Background: L. Levine, Parallel chip-firing on the complete graph: devil's staircase and Poincaré rotation number, Ergodic Theory Dynam. Systems (online 2010), doi:10.1017/S0143385710000088, arXiv:0811.2800.** (search snippet only)  
  https://arxiv.org/abs/2408.10508  
  *Results:* - Ji–Li–Wang: parallel games with 2|E| − |V| < N < 2|E| (exactly the range where every game is non-stabilizing) have period T ≠ 3, 4. They conjecture T = 2 (activity 1/2) and prove it for K_{a,a}, building on known cases for trees, cycles and complete graphs. No journal reference is listed.
- Wang–Lannan (2026) claims to prove that conjecture. It is an unrefereed preprint, and the abstract says it was produced with AI assistance.
- Levine: the activity on K_n forms a devil's staircase.  
  *Relevance:* Missed sources. Our forced endless stabilization at move 2m − n + 1 has N = 2m − n + 1, inside this range. Under the parallel schedule it would be eventually 2-periodic with every vertex firing every other step. This is relevant to stating finding (4) relative to a schedule. Treat Wang–Lannan with caution.

*Open questions from this angle:* What the literature does not settle, where the project could contribute:

1. Owners and capture. No source found treats coloured or capturing chip-firing. The closest are labelled chip-firing on Z (Hopkins–McConville–Propp 2017), where confluence can fail, and abelian networks (Bond–Levine 2016). Our owner independence follows from firing-count independence plus 'only the mover's chips move'. That argument appears to be new, but it is elementary.

2. The multi-player game. I found no game-theoretic analysis: who wins, strategies, or the complexity of deciding the winner. Combining Klivans Thm 2.3.6(1) and (3) with 'k chips after k moves' puts the end of the game in the window [m, 2m − n + 1], exactly n − 1 on trees and n or n + 1 on cycles. This is our derivation and is not in a source. Whether the lower end m is attainable under the placement rule (empty or own vertex) is open for us.

3. Which configurations in m ≤ N ≤ 2m − n stabilize. BLS and Klivans only say both kinds exist; Klivans constructs a non-stabilizing configuration only at N = m. Deciding it in general means simulating up to Tardos's bound. Configurations reachable in the game might admit a cleaner criterion.

4. Finding (4). By Lemma 2.3.1, every vertex fires infinitely often in an endless stabilization, so 'empty forever' cannot hold at every moment. The formal statement must be relative to a firing schedule or to sampling times. Sequential schedules are arbitrary; for the parallel schedule, the 2m − n < N < 2m period-2 results (Ji–Li–Wang conjecture, Wang–Lannan 2026 preprint, unrefereed) cover exactly our forced-end chip count.

5. Unverified primary texts. I could not read BLS91, BL92 or Tardos 1988 directly; the BL92 PDF was blocked. Their content and theorem numbering are confirmed only through Klivans, Hujter–Tóthmérész and Goldberg. Klivans theorem numbers come from the author PDF, not the printed edition.

6. Formalization. I did not search for a Lean/Mathlib formalization of BLS Thm 2.3.6, Cor 2.3.3 or the least action principle. The claim that none exists remains unchecked.

### Parallel chip-firing (waves)

I checked every source in the earlier summary. All 16 exist with the stated authors, venues and years, and none had to be dropped. Crossref, arXiv or the Utah TCS bibliography confirmed the metadata of each one. I also read the full text of Jiang 2010, Dall'Asta 2006 and the Chan–Levine introduction (by converting the PDFs to text), the HTML of Ji–Li–Wang 2024 and Wang–Lannan 2026, and the arXiv abstracts of the rest. The main point stands: our "waves" are the parallel chip-firing game (PCFG) of Bitar–Goles (TCS 92(2), 291–300, 1992), with the same threshold deg(v) and one chip sent to each neighbour. Physicists call it the deterministic fixed-energy sandpile. Several details needed correcting.

Corrections:
1. **Goles–Margenstern (TCS 172, 1997).** The universality result (it simulates two-register machines) uses a suitably built INFINITE graph, according to Chan–Levine, read in source. Chan–Levine also say parallel update is essential to the circuits, which rely on the timing of signals. The paper's index keywords do list "finite graphs; exponential cycles; exponential transient time", but universality cannot be quoted as a statement about finite boards. The sequential analogue is Cairns (arXiv:1508.00161): sandpiles on Z^3 emulate Turing machines, so some halting problems are undecidable there.
2. **Jiang (arXiv:1003.0943).** Lemma 2.1 actually says: in games with period > 1, eventually σ(v) ≤ 2deg(v) − 1 at every vertex. The fact "period 1 iff all or no vertices fire" is credited inside its proof to Bitar–Goles. Prop. 2.5, Lemma 2.3, Cor. 2.4 (the complement keeps the period), Cor. 3.8 and Thm 3.10 are as stated. Jiang states Kiwi et al.'s bound precisely: the period can be at least exp(Ω(√(n log n))).
3. **Transient lengths.** The earlier summary said no source bounds them. Jiang (read in source) says Kominers–Kominers proved a polynomial bound on the transient when N ≥ 4m − n. The Bu–Choi–Xu abstract (seen only in a search snippet) also gives an upper bound on the number of rounds before a game stabilizes. Neither covers the middle stair.
4. **Attribution.** "No period 3 or 4 when 2m − n < N < 2m" is Ji–Li–Wang's own Theorem 1, not Bu–Choi–Xu's. Bu–Choi–Xu is: N < m or N > 3m − n forces period 1, and for every N in [m, 3m − n] some game does not reach period 1. One search snippet garbled this as "outside".
5. **Dall'Asta (PRL 96, 058003, 2006).** He proves that a periodic orbit on the ring has T = 2 (when W = 1) or T dividing N; W is the longest run of consecutive waiting rounds of any site within one period. The phase diagram (frozen for density < 1, only T = 2 for 1 < density < 2, all sites active above 2) is partly numerical: "only orbits of period T = 2 are observed". Ji–Li–Wang still count cycles as a solved case of their conjecture.
6. **Farrell–Levine and Hujter–Kiss–Tóthmérész.** Farrell–Levine is Proc. AMS 144(7), 2847–2860 (2016). arXiv:1507.03209 is by Hujter, Kiss and Tóthmérész (Proc. AMS 145, 2017, 3343–3356). Its abstract says halting for Eulerian digraphs is in co-NP, and reachability is strongly polynomial on Eulerian digraphs. The "NP ∩ coNP" and "Björner–Lovász polynomial on simple Eulerian digraphs" were not seen in either abstract. Farrell–Levine's abstract says Björner–Lovász had an exponential-time algorithm.
7. **Other details.** Kiss–Levine–Tóthmérész appeared in RSA 66(1), e21255 (online 2024, print 2025). Levine's paper is ETDS 31(3), 891–910 (online 2010, issue 2011). Ji–Li–Wang's directed paper is now titled "Periods and atomic firing sequences of parallel chip-firing games on directed graphs" (v3, 2025). Jiang–Scully–Zhang is SIAM J. Discrete Math. 29(1), 615–630 (2015).
8. **Wang–Lannan (arXiv:2608.04153v1, 4 Aug 2026).** Confirmed: Theorem 1.2 for finite connected simple graphs, and Lemmas 3.1–3.5 as stated. The abstract says "We use GPT-5.6-Sol to prove this conjecture". The authors "verified the resulting argument and take full responsibility". Acknowledgments thank Ji and Li for helping review it. It is not refereed, has no formal verification and no transient bound.

Two corrections that matter for our game (my own deductions from the sources plus our findings; not stated in any source):
- **The middle stair applies only at N = 2m − n + 1.** The configuration before the last move was stable, so it held at most 2m − n chips. Firing conserves chips, so the final stabilization starts with N ≤ 2m − n + 1. The middle stair 2m − n < N < 2m therefore applies to our game only when N = 2m − n + 1 exactly, not to a range up to 2m. In that case, if Wang–Lannan is right, the final stabilization run in waves becomes period 2, with each vertex firing every other wave.
- **The final stabilization has period at least 2.** For n ≥ 2 we have N ≤ 2m − n + 1 < 2m. A fixed point where every vertex fires needs N ≥ 2m, so it is impossible. Every never-ending final stabilization, run in waves, therefore settles into an orbit of period ≥ 2. By Jiang's Prop. 2.5, every vertex fires in it, and equally often. Wang–Lannan's Lemma 3.4 (activity < 1/2 implies N ≤ 2m − n) extends our stable-configuration bound (activity 0) to every periodic orbit with activity below 1/2.
- **Remark on finding (4).** Under wave updating, no vertex can be empty forever: in the periodic part every vertex fires, so it holds at least deg(v) chips at those times. Finding (4) must therefore depend on the firing order, or concern the transient or chip counts between firings. Worth stating precisely in the Lean development.

Sources added: Jiang–Scully–Zhang (SIAM J. DM 2015; the no-clumps lemma used by Ji–Li–Wang and Wang–Lannan is its Thm 6.2), Bagnoli–Cecconi–Flammini–Vespignani (EPL 63, 2003), Cairns (SIAM J. DM 2018), and Ji–Li–Wang on directed graphs (arXiv:2407.15889).

- **J. Bitar and E. Goles, 'Parallel chip firing games on graphs', Theoretical Computer Science 92(2), 291–300, 20 Jan 1992, doi:10.1016/0304-3975(92)90316-8** (search snippet only)  
  https://ftp.math.utah.edu/pub/tex/bib/idx/tcs1990/92/2/291_300.html  
  *Results:* Bibliographic data confirmed in Crossref and the Utah TCS bibliography. Keywords include 'nontrivial computing capabilities; parallel dynamics; periodic behaviour; trees'. No abstract seen. Jiang 2010 (read in source) credits it with: introducing PCFG as a special case of Björner–Lovász–Shor; every position on a tree has period 1 or 2; period 1 iff all or no vertices fire; the PCFG can simulate AND, NOT and OR gates. Dall'Asta (read in source) quotes the same tree theorem and notes it fails on graphs with cycles.  
  *Relevance:* The founding paper for our waves. On tree boards a never-ending wave stabilization ends up with period 1 or 2. For our game's final stabilization only period 2 is possible, since all-fire needs N ≥ 2m.
- **M. A. Kiwi, R. Ndoundam, M. Tchuente, E. Goles, 'No polynomial bound for the period of the parallel chip firing game on graphs', Theoretical Computer Science 136(2), 527–532, 1994, doi:10.1016/0304-3975(94)00131-2** (search snippet only)  
  https://doi.org/10.1016/0304-3975(94)00131-2  
  *Results:* Bibliographic data confirmed in Crossref. Content per Jiang 2010 (read in source): disproves Bitar's conjecture that p(σ) ≤ |V|, by constructing a graph with a position of period at least exp(Ω(√(|V| log |V|))). Chan–Levine (read in source) also cite it for exponentially long periods.  
  *Relevance:* Wave periods on general boards have no polynomial bound, so any claim of ours about wave periodicity has to be restricted, for example to the middle stair or to special graph classes.
- **E. Goles and M. Margenstern, 'Universality of the chip-firing game', Theoretical Computer Science 172(1–2), 121–134, 10 Feb 1997, doi:10.1016/S0304-3975(95)00242-1** (search snippet only)  
  https://ftp.math.utah.edu/pub/tex/bib/idx/tcs1995/172/1/121-134.html  
  *Results:* Bibliographic data confirmed in Crossref and the Utah bibliography. Index keywords: 'exponential cycles; exponential transient time; finite graphs; parallel updating; periodic configurations; reachability problem; two-register machine; undirected graphs'. CORRECTION: Chan–Levine (read in source, Sec. 1.4) state that 'parallel update chip-firing on a suitably constructed infinite graph is capable of universal computation', and that parallel timing is essential to the circuits. So the universality is on an infinite graph. The finite-graph content (presumably exponential cycles and transients) is known only from the keywords.  
  *Relevance:* Wave dynamics can be computationally rich, but universality should not be quoted as a statement about finite boards. Exponential transients on finite graphs are suggested only by the keywords.
- **T.-Y. Jiang, 'On the Period Lengths of the Parallel Chip-Firing Game', arXiv:1003.0943 (v1 Mar 2010, v2 Jul 2013); no journal reference on arXiv** (read in source)  
  https://arxiv.org/abs/1003.0943  
  *Results:* Read in full text (v2). Undirected connected graph, threshold σ(v) ≥ deg(v), all firing vertices fire at once. CORRECTED: Lemma 2.1: in games with nontrivial period (> 1), U^tσ(v) ≤ 2deg(v) − 1 for all v once t is large enough. Its proof cites Kominers–Kominers, and cites Bitar–Goles for 'period 1 iff all or no vertices fire'. Lemma 2.2: a confined vertex satisfies Φ(v) ≤ Uσ(v) ≤ Φ(v) + deg(v) − 1, where Φ(v) is the number of firing neighbours. Lemma 2.3 and Cor. 2.4: the complement σ_c(v) = 2deg(v) − 1 − σ(v) of a confined position satisfies U(σ_c) = (Uσ)_c, so the period is the same. Prop. 2.5: U^tσ = σ iff every vertex fired the same number of times in those t steps. Cor. 3.8: on K_{a,b}, an odd period is at most min(a,b) and an even period at most 2min(a,b). Thm 3.10: the possible periods on K_{a,b} are exactly {i, 2i : 1 ≤ i ≤ min(a,b)}. Also states Kiwi et al.'s exp(Ω(√(n log n))) lower bound, Levine's proof of p ≤ n on K_n, and Kominers–Kominers' polynomial transient bound for N ≥ 4m − n.  
  *Relevance:* Prop. 2.5 is the parallel analogue of our finding (2): in a periodic orbit every vertex fires equally often, and if the orbit is not a stable fixed point, every vertex fires.
- **P. M. Kominers and S. D. Kominers, 'A constant bound for the periods of parallel chip-firing games with many chips', Archiv der Mathematik 95(1), 9–13, 2010, doi:10.1007/s00013-010-0129-x; also 'Candy-passing games on general graphs I, II' (2008 preprints)** (search snippet only)  
  https://doi.org/10.1007/s00013-010-0129-x  
  *Results:* Bibliographic data confirmed in Crossref. Ji–Li–Wang list the year as 2000 in their references, which is wrong. Content per Jiang (read in source): N ≥ 4|E| − |V| implies period 1, with a polynomial bound on the transient length. Vertices with σ(v) ≥ 2deg(v) ('abundant') stabilize; if one persists, every vertex fires from then on. A vertex with σ(v) ≤ 2deg(v) − 1 stays at or below that bound.  
  *Relevance:* A chip-count threshold for wave dynamics, and the one transient bound I found. It concerns the all-fire regime, which cannot occur in our game, since N ≤ 2m − n + 1 < 4m − n.
- **A. Bu, Y. Choi, M. Xu, 'An exact bound on the number of chips of parallel chip-firing games that stabilize', Archiv der Mathematik 119(5), 471–478, 2022, doi:10.1007/s00013-022-01777-3** (search snippet only)  
  https://doi.org/10.1007/s00013-022-01777-3  
  *Results:* Bibliographic data confirmed in Crossref; the Springer page could not be fetched. Per Ji–Li–Wang (read in source) and the search snippet of the abstract: N < |E| or N > 3|E| − |V| implies period 1 ('stabilizes'), and for each N in [|E|, 3|E| − |V|] some game does not. The abstract also gives an upper bound on the number of rounds before stabilization. Ji–Li–Wang credit them with proving the middle-stair conjecture for trees. CORRECTION: 'no period 3 or 4 in the middle stair' is Ji–Li–Wang's Theorem 1, not this paper's. Terminology warning: in the PCFG literature 'stabilizes' means period 1, which includes the all-fire fixed point, a never-ending stabilization in our sense.  
  *Relevance:* Never-ending wave runs exist with as few as m chips, consistent with BLS (N < m implies finite). So our game can end well before move 2m − n + 1.
- **D. Ji, M. Li, D. Wang, 'Non-Stabilizing Parallel Chip-Firing Games', arXiv:2408.10508 (v1 20 Aug 2024, v2 24 Aug 2024)** (read in source)  
  https://arxiv.org/html/2408.10508v2  
  *Results:* Read in HTML. Thm 1: T ∈ {3,4} implies |σ| ≤ 2|E| − |V| or |σ| ≥ 2|E| (their own result). Conjecture 2: 2|E| − |V| < |σ| < 2|E| implies T = 2; it credits trees to Bu–Choi–Xu, cycles to Dall'Asta and complete graphs to Levine. Thm 3: the conjecture holds on K_{a,a}. My fetch tool reported that the statement uses 2a² − a while the proof uses 2a² − 2a = 2m − n; I did not check this. Lemma 4 = Jiang Prop. 2.5. Lemma 5 = Jiang–Scully–Zhang Thm 6.2 (no clumpy firing sequences). Complement σ_c(v) = 2deg(v) − 1 − σ(v), with |σ_c| + |σ| = 4|E| − |V|.  
  *Relevance:* The closest prior work to our 2m − n bound in the wave setting. It is the source of the conjecture Wang–Lannan prove.
- **D. Wang, N. Lannan, 'All parallel chip-firing games with 2|E|−|V| < |σ| < 2|E| have period 2', arXiv:2608.04153v1 (4 Aug 2026), 7 pp.** (read in source)  
  https://arxiv.org/abs/2608.04153  
  *Results:* Read in abstract and HTML. Setting: finite, connected, simple, undirected graph. Thm 1.2: if 2|E| − |V| < |σ| < 2|E| then T = 2 and activity 1/2. Lemma 2.1 = Jiang Prop. 2.5; Lemma 2.2 = Jiang–Scully–Zhang Thm 6.2; Lemma 2.3 = complement (Jiang Lemma 2.3). Lemma 3.1: if activity < 1, every vertex has a suitable waiting round. Lemma 3.2: if 2q < T then every edge charge K_vw ≤ 0. Lemma 3.3: if activity < 1, |σ| ≤ 2|E| − |V| + Σ K_vw. Lemma 3.4: activity < 1/2 implies |σ| ≤ 2|E| − |V|. Lemma 3.5: activity > 1/2 implies |σ| ≥ 2|E|. Abstract: 'We use GPT-5.6-Sol to prove this conjecture'. LLM section: the proof 'was found by the large language model GPT-5.6-Sol'; the authors 'verified the resulting argument and take full responsibility'. Not refereed, no formal verification, and the transient is ignored (they set t0 = 0).  
  *Relevance:* In our game it applies exactly when the final stabilization starts with N = 2m − n + 1, the most chips possible (n ≥ 2). The waves then become period 2 with activity 1/2. Lemma 3.4 extends our stable-configuration bound (activity 0) to periodic orbits with activity < 1/2. A good target for Lean.
- **L. Levine, 'Parallel chip-firing on the complete graph: devil's staircase and Poincaré rotation number', Ergodic Theory and Dynamical Systems 31(3), 891–910 (online 2010, issue 2011), doi:10.1017/S0143385710000088; arXiv:0811.2800** (read in source)  
  https://arxiv.org/abs/0811.2800  
  *Results:* Abstract read, Crossref checked. On K_n, activity as a function of chip count is constant on long intervals with jumps between them, and approaches a devil's staircase as n grows. The proof reduces the dynamics to a circle map, and activity equals its Poincaré rotation number. Stairs correspond to periodic states of small period. Per Jiang (read in source), it proves Bitar's p ≤ n on K_n.  
  *Relevance:* Wave dynamics on complete-graph boards is fully understood, including the middle stair.
- **V. Kiss, L. Levine, L. Tóthmérész, 'The devil's staircase for chip-firing on random graphs and on graphons', Random Structures & Algorithms 66(1), e21255 (online Aug 2024, issue Jan 2025), doi:10.1002/rsa.21255; arXiv:2004.13104** (read in source)  
  https://arxiv.org/abs/2004.13104  
  *Results:* Abstract read, Crossref checked. On Erdős–Rényi random graphs, activity diagrams converge to a devil's staircase in several settings. Parallel chip-firing is extended to graphons, with a continuity result for activity. Activity on a graphon does not always exist, but exists for every configuration on a large class of graphons.  
  *Relevance:* Activity of wave dynamics on dense or random boards.
- **L. Dall'Asta, 'Exact solution of the one-dimensional deterministic fixed-energy sandpile', Phys. Rev. Lett. 96(5), 058003 (2006), doi:10.1103/PhysRevLett.96.058003; arXiv:cond-mat/0601267** (read in source)  
  https://arxiv.org/abs/cond-mat/0601267  
  *Results:* Read in full text (v1). Model: a ring of N sites, threshold 2, parallel update, which is the PCFG on the cycle C_N. Symmetry z → 3 − z. Exact: in the periodic state, if no site waits two rounds in a row (W = 1) then T = 2; if W > 1 then T divides N. Phase diagram, partly numerical (Fig. 1, N = 20): density ζ < 1 freezes (T = 1); for 1 < ζ < 2 'only orbits of period T = 2 are observed'; ζ > 2 gives all-active fixed points; at ζ = 1, 2, period-N orbits seem to dominate. Basin sizes are estimated statistically.  
  *Relevance:* Cycle boards: m = n, so the middle stair is N < ζN < 2N. 'Deterministic fixed-energy sandpile' is the physics search term.
- **T.-Y. Jiang, Z. Scully, Y. X. Zhang, 'Motors and impossible firing patterns in the parallel chip-firing game', SIAM J. Discrete Math. 29(1), 615–630 (2015), doi:10.1137/130933770; arXiv:1211.6786; FPSAC 2014 version in DMTCS Proc. AT, 537–548 [ADDED]** (read in source)  
  https://arxiv.org/abs/1211.6786  
  *Results:* Abstract read, Crossref checked. Introduces motors (vertices that fire on a fixed schedule) and characterizes which periodic firing patterns can occur. Thm 6.2, as cited by Ji–Li–Wang and Wang–Lannan: no vertex's firing sequence contains both 0000 and 1111. Chan–Levine paraphrase: if a vertex fires twice in a row, every vertex fires at least once in any two consecutive steps.  
  *Relevance:* A key lemma in the middle-stair proof. Needed if we formalize Wang–Lannan.
- **F. Bagnoli, F. Cecconi, A. Flammini, A. Vespignani, 'Short-period attractors and non-ergodic behavior in the deterministic fixed-energy sandpile model', Europhys. Lett. 63, 512 (2003); arXiv:cond-mat/0207674 [ADDED]** (search snippet only)  
  https://arxiv.org/abs/cond-mat/0207674  
  *Results:* From search snippets of the abstract: the deterministic BTW sandpile at fixed energy is non-ergodic. After a transient it settles onto periodic orbits that depend on the energy and the initial condition. Activity is step-like in energy, and periods and transient times stay constant on the same energy plateaus. Follow-up: Casartelli et al., 'Dynamical invariants in the deterministic fixed-energy sandpile', cond-mat/0502208.  
  *Relevance:* The physics origin of the activity staircase. It reports, empirically, that transient times are constant on plateaus.
- **E. Prisner, 'Parallel chip firing on digraphs', Complex Systems 8(5), 367–383 (1994)** (read in source)  
  https://www.complex-systems.com/abstracts/v08_i05_a05/  
  *Results:* Abstract page read: parallel firing on multidigraphs, eventually periodic. How the period depends on the digraph and chip count shows a sharp contrast between Eulerian and non-Eulerian digraphs. Year and pages from a search snippet and Ji–Li–Wang ('two years later' than 1992). Per later work: period 1 on acyclic digraphs, and no polynomial bound in general.  
  *Relevance:* Only relevant for directed boards. Undirected boards are Eulerian digraphs.
- **D. Ji, M. Li, D. Wang, 'Periods and atomic firing sequences of parallel chip-firing games on directed graphs', arXiv:2407.15889 (v1 Jul 2024, v3 Apr 2025; earlier title 'Parallel Chip-Firing Games on Directed Graphs') [ADDED]** (read in source)  
  https://arxiv.org/abs/2407.15889  
  *Results:* Abstract read. Directed versions of the main undirected results. Possible periods on directed simple cycles. Lower bounds on the maximum period for orientations of K_n and K_{a,b}. Motors on digraphs. A binary string is an atomic firing sequence on a strongly connected digraph iff it contains a 1 or equals '0'.  
  *Relevance:* Directed generalization; minor for us.
- **C. Moore and M. Nilsson, 'The computational complexity of sandpiles', J. Stat. Phys. 96(1–2), 205–224 (1999), doi:10.1023/A:1004524500416; arXiv:cond-mat/9808183** (read in source)  
  https://arxiv.org/abs/cond-mat/9808183  
  *Results:* Abstract read, Crossref checked. Abelian sandpile on Z^d lattices (with dissipation): predicting the stable state after avalanches is P-complete for d ≥ 3, and so is deciding recurrence. For d = 1 there is an O(n log n) serial algorithm and an NC^3 parallel one, via 'Additive Ranked Generability'. d = 2 is open.  
  *Relevance:* Complexity of resolving one move (a sequential stabilization), suggesting simulation is unavoidable. Note that it is a lattice setting with a sink, not ours.
- **H. Cairns, 'Some halting problems for abelian sandpiles are undecidable in dimension three', arXiv:1508.00161 (2015); SIAM J. Discrete Math. 32(4), 2636–2666 (2018) [ADDED]** (search snippet only)  
  https://arxiv.org/abs/1508.00161  
  *Results:* From search snippets and from Chan–Levine (read in source): sandpiles on Z^3 emulate Turing machines whatever the update order, so three halting problems are undecidable. Example from Chan–Levine: given a triply periodic configuration plus finitely many chips, will the origin fire infinitely often? Open in dimension 2. Venue from a citing reference only.  
  *Relevance:* Order-independent undecidability; contrasts with Goles–Margenstern, which needs parallel update. Infinite graphs only.
- **M. Farrell and L. Levine, 'CoEulerian graphs', Proc. AMS 144(7), 2847–2860 (2016), doi:10.1090/proc/12952; arXiv:1502.04690** (read in source)  
  https://arxiv.org/abs/1502.04690  
  *Results:* Abstract read, Crossref checked. Halting of chip-firing on a finite directed multigraph: Björner–Lovász had an exponential-time algorithm, this paper gives a linear-time one for coEulerian graphs, and the problem is NP-complete for general directed multigraphs. CORRECTION: the claim 'polynomial on simple Eulerian digraphs (Björner–Lovász)' is not in the abstract and is unverified.  
  *Relevance:* Contrast with undirected boards, where halting is decided by chip count alone outside m ≤ N ≤ 2m − n (BLS).
- **B. Hujter, V. Kiss, L. Tóthmérész, 'On the complexity of the chip-firing reachability problem', Proc. AMS 145 (2017), 3343–3356, doi:10.1090/proc/13498; arXiv:1507.03209** (read in source)  
  https://arxiv.org/abs/1507.03209  
  *Results:* Abstract read. CORRECTION of authors and claim: reachability is strongly polynomial on Eulerian digraphs; polynomial on general digraphs when the target is recurrent on each strongly connected component; reachability for general digraphs is in co-NP; halting for Eulerian digraphs is in co-NP. 'NP ∩ coNP' was not seen.  
  *Relevance:* Complexity background for sequential chip-firing on directed boards.
- **S. H. Chan and L. Levine, 'Abelian networks IV. Dynamics of nonhalting networks', Mem. Amer. Math. Soc. 276, no. 1358 (2022), vii+89 pp., doi:10.1090/memo/1358; arXiv:1804.03322** (read in source)  
  https://arxiv.org/abs/1804.03322  
  *Results:* Abstract and introduction read. Extends abelian networks to networks that do not halt. Minimal period length is intrinsic, independent of update order. A torsion group acts freely on invertible recurrent components of the trajectory digraph. Removal Lemma 4.2 extends the BLS exchange lemma and the least action principle (Fey–Levine–Peres 2010): any periodic path shortens to one of minimal length m, and all minimal periodic paths have the same multiset of labels. Exchange Lemma 4.4. Prop. 6.6: the firing rate is constant on components of the trajectory digraph. Thm 6.9. Sec. 1.4 summarizes the PCFG literature: short periods on trees, cycles, K_{a,b} and K_n; nonclumpiness; Goles–Margenstern on an infinite graph.  
  *Relevance:* An order-independent framework for our never-ending regime. The Removal Lemma is the general form of our finding (1) for runs that never end.
- **A. Björner, L. Lovász, P. Shor, 'Chip-firing games on graphs', European J. Combin. 12(4), 283–291 (1991), doi:10.1016/S0195-6698(13)80111-4; É. Tardos, 'Polynomial bound for a chip firing game on graphs', SIAM J. Discrete Math. 1(3), 397–398 (1988), doi:10.1137/0401039** (from memory)  
  https://doi.org/10.1016/S0195-6698(13)80111-4  
  *Results:* Bibliographic data of both confirmed in Crossref. Content from memory: N > 2m − n implies infinite, N < m implies finite, and in between it depends on the configuration. In an infinite game every vertex fires infinitely often. Termination, final configuration and firing counts do not depend on order. Tardos: a terminating game on an undirected graph ends within O(n^4) firings.  
  *Relevance:* The sequential counterparts of our findings (1)–(3); cross-reference only.

*Open questions from this angle:* What no source covers, and where our project could contribute:

1. **Owners and captures.** None of the papers I checked, parallel or sequential, tracks who owns the chips. Our finding that owners do not depend on firing order (only the mover's chips move) looks new. A related point, my own deduction rather than any source's: under wave updating every vertex fires in the periodic part of a never-ending run (Jiang Prop. 2.5), so it holds at least deg(v) chips then. So in waves no vertex is empty forever after the transient. Finding (4) should be stated with the firing order or time window it needs.

2. **The game's final stabilization.** It always starts with N ≤ 2m − n + 1 chips, so:
   - For n ≥ 2 it can never reach the all-fire fixed point (that needs N ≥ 2m). Its wave period is therefore at least 2, with equal firing counts (my deduction from Jiang's Prop. 2.5 and our 2m − n bound).
   - The middle stair (Wang–Lannan) covers only the case N = 2m − n + 1.
   - Endings with m ≤ N ≤ 2m − n are possible (Bu–Choi–Xu). Which periods actually occur in configurations reachable in play is open. Such a configuration is a stable configuration plus one chip, with each vertex owned by at most one player. It is unclear whether Kiwi-type exponential periods can arise there.

3. **Verifying Wang–Lannan in Lean.** Their Thm 1.2 has an LLM-found proof (GPT-5.6-Sol) that the authors checked by hand. It is 7 pages, not refereed and not formally verified. It depends on the no-clumps lemma (Jiang–Scully–Zhang Thm 6.2), which is itself nontrivial (motors). Lemma 3.4 (activity < 1/2 implies N ≤ 2m − n) is a natural extension of our stable-configuration bound and could be proved first.

4. **Transients.** Kominers–Kominers bound the transient polynomially only for N ≥ 4m − n (per Jiang). Bu–Choi–Xu give a bound on rounds to stabilization (abstract snippet only). Goles–Margenstern list exponential transients for finite graphs (keywords only). No transient bound for the middle stair, or for m ≤ N ≤ 2m − n, turned up.

5. **Sequential versus wave periods.** Chan–Levine give an order-free minimal period and firing rate. How these relate to the PCFG period and activity for undirected sinkless chip-firing is not spelled out in the passages I read.

6. **Strategy.** No source treats the multi-player game on top of either dynamics. The universality and undecidability results concern infinite graphs or lattices, so they say nothing direct about the complexity of play on a finite board.

### Coloured and competitive variants

I checked the "games" literature summary against the sources. All 14 sources exist with the stated authors and titles. Most of the key results are right, but a few need correcting, and some useful sources were missing.

Corrections:
(a) REGS page (http://dwest.web.illinois.edu/regs/gamechip.html, read in source). The page says Puleo introduced the game in 2010 and that Reiniger presented it at REGS 2011. Bonato–Kinnersley–Prałat instead say Puleo suggested it to an Illinois group in 2011. The page also says Puleo's game grew out of an earlier game called "Chaos", introduced by J. Lewis and based on the sandpile model (this is the MathOverflow 30251 game). The previous summary left this lineage out.
(b) Reiniger's 2018 blog post does not mention Puleo. It calls the last-mover-wins game "Chaos" and credits the odd-n proof to "we" (the summer group), not to the author alone. It does verify: P1 wins on K_n for n ≤ 10 by computer; game chip numbers 1, 4, 8, 12, 18, 26, 34 for n = 2..8; lower bounds C(n,2); upper bounds (n-1)^2 = 2m-n+1.
(c) Bonato–Kinnersley–Prałat, DMTCS 16(3) (2014) 229–252, doi:10.46298/dmtcs.2084. I verified the setting: finite simple undirected graphs, no sink, sequential firing, threshold deg(v). "Volatile" means the configuration admits an infinite firing sequence. Lemma 3 ("if some legal firing list fires every vertex at least once, the configuration is volatile"; later cited in the paper as "Corollary 3"), Lemma 4 (domination), Theorem 5 (K_n characterisation), Theorem 6 (Max-start and Min-start lengths differ by at most 1, credited to Cranston–West, in preparation), Theorems 1 and 2 are all stated correctly. The BLS facts are quoted as: firing order does not matter for volatility or for the final configuration; every volatile configuration has at least |E| chips; every configuration with at least 2|E|-|V|+1 chips is volatile. The arXiv page lists no journal reference; the DMTCS publication is confirmed through DOAJ and episciences.
(d) KJumpingCube is not exactly the MathOverflow game, even though MathOverflow says it is. The KDE handbook says a square spills over when its points EXCEED its number of orthogonal neighbours. That is a threshold of deg+1: deg points move out and one stays. MathOverflow and our game use deg.
(e) Bond–Levine I is published in SIAM J. Discrete Math. 30 (2016) 856–874, doi:10.1137/15M1030984. Its graph is DIRECTED (loops and multi-edges allowed). Lemma 4.7, "local abelianness implies global abelianness", is stated under the hypothesis that the network halts on all inputs. The general order-independence result is Theorem 4.6, the least action principle is Lemma 4.3, and the halting dichotomy is Lemma 4.4. An abelian processor (Def. 2.1) has a final state and output counts that depend only on the counts of input letters. With a unary input alphabet this holds automatically. During a stabilization every incoming chip is the mover's, so a state of (chip count, owner) is trivially abelian. That makes Bond–Levine a clean general route to our finding (1); this is my inference, not stated in the paper. The previous summary's description of Part II (halting iff the production matrix has Perron–Frobenius eigenvalue below 1, generalising an unpublished theorem of Gabrielov; Selecta Math. 22 (2016)) is confirmed. Part IV is Chan–Levine, Mem. AMS 276 (2022) no. 1358, on nonhalting networks.
(f) Klivans–Liscio is on arXiv only (FPSAC 2020 poster, submitted to JCTA). It gives a new proof of the Hopkins–McConville–Propp sorting theorem and settles further confluence conjectures. I did not verify the claim about red/blue chips in Klivans' book.
(g) I could not find the BLS paper itself (the ScienceDirect page returned 403), so its theorem numbers remain unverified. Its 2m-n and m thresholds are confirmed only second-hand (Bonato et al.; Wikipedia). The claim "an infinite game fires every vertex infinitely often" is confirmed second-hand, for strongly connected digraphs, as Lemma 2.7 of Hujter–Tóthmérész (EJC 78, 2019).
(h) Jenkins–Frayn: I still cannot find the original paper, only the TU Berlin wiki summary. Treat it as unverified.
(i) "Toppling conjectures" (Games of No Chance 4) is about Toppling Dominoes and is unrelated. It is a false hit for the search "toppling game".

Missing sources, now added:
- Björner–Lovász 1992 (digraphs, J. Algebraic Combin.): either every legal game from a given configuration continues forever, or every one terminates with the same length and final configuration.
- Tardos 1988: a polynomial bound on the length of a finite stabilization on undirected graphs. This bounds how long one move can take.
- Eriksson 1991: no such polynomial bound exists on digraphs.
- Moore–Nilsson 1999: predicting a sandpile's final state is P-complete on lattices of dimension 3 and higher. This bears on the cost of a single move, not on who wins.

I found no complexity, CGT, misère or multiplayer analysis of Chain Reaction, Critical Mass, KJumpingCube or Puleo's game, and no later paper on toppling numbers beyond Bonato–Kinnersley–Prałat. The answer to the user's question stands: the closest theory is the uncoloured toppling game (Puleo / REGS / Bonato–Kinnersley–Prałat) together with Björner–Lovász–Shor chip-firing. Our coloured game appears only as an open MathOverflow question, and that question uses a different win condition.

- **D. B. West (ed.), 'Games built on chip-firing', REGS (Research Experiences for Graduate Students) problem page, University of Illinois. Game introduced by G. Puleo in 2010, presented by B. Reiniger at REGS 2011; it grew out of J. Lewis's sandpile game 'Chaos'** (read in source)  
  http://dwest.web.illinois.edu/regs/gamechip.html  
  *Results:* Rules: two players alternate on a connected graph. A player adds a token to ANY vertex, then every vertex with at least deg(v) tokens topples, sending one token to each neighbour, until none is left. If toppling never stops, the last mover wins. Stated facts: toppling order does not matter; the game ends within 2|E|-|V|+1 turns; it lasts at least |E| turns and can end after exactly |E| turns on any graph; on trees the bounds coincide (n-1 moves), so parity decides the winner. Conjecture 1: Player 1 wins on every K_n. Students proved it for odd n, and it has been checked by computer for small even n; if Player 2 prolongs the game, it lasts n^2-3n+3 moves. Toppling (Max/Min) game, Question 2: find t(K_n), and decide when t meets the lower or upper bound. Question 3: Cranston showed Max-start and Min-start values differ by at most 1 and conjectures they are equal only on trees. n-cycle: value n or n+1 depending on the parity of n and who starts. References: BLS 1991; J. B. Lewis, MathOverflow 30251.  
  *Relevance:* The uncoloured shadow of our game: same chip dynamics, same threshold, and the mover wins an endless stabilization. It states our bound (3) and the order-independence in (1). By (1), owners do not affect chip counts, so its length bounds carry over to our game: at least m, at most 2m-n+1, exactly n-1 on trees. The tree case assumes every player always has a legal move, which our colour rule can break.
- **A. Bonato, W. B. Kinnersley, P. Prałat, 'Toppling numbers of complete and random graphs', Discrete Mathematics & Theoretical Computer Science 16(3) (2014) 229–252, doi:10.46298/dmtcs.2084; arXiv:1305.1677 (May 2013)** (read in source)  
  https://arxiv.org/abs/1305.1677  
  *Results:* Setting: finite simple undirected graphs, no sink, sequential firing, a vertex fires when it holds at least deg(v) chips. A configuration is volatile if it admits an infinite firing sequence. The toppling game: Max and Min alternately add one chip; t(G) is the length under optimal play. Thm 1: 0.596400 n^2 < t(K_n) < 0.637152 n^2 for large n (from Thm 9, upper, and Thm 10, lower). Thm 2: if pn >= n^{2/sqrt(log n)}, then a.a.s. t(G(n,p)) = (1+o(1)) p t(K_n). Lemma 3: if some legal firing list fires every vertex at least once, the configuration is volatile (referred to later in the text as 'Corollary 3'). Lemma 4: a configuration dominating a volatile one is volatile. Thm 5: a configuration of K_n with at most n-1 chips per vertex is volatile iff its vertices can be ordered so that c(v_i) >= n-i. Thm 6 (Cranston–West, 'in preparation'): Max-start and Min-start lengths differ by at most 1 on any graph. Facts credited to BLS: firing order does not affect volatility or the final configuration; every volatile configuration has at least |E| chips; at least 2|E|-|V|+1 chips implies volatile. Origin: Puleo suggested the game to an Illinois group in 2011; Cranston and West studied it.  
  *Relevance:* The only refereed paper on the uncoloured game. Lemma 3 is one direction of our finding (2), and Lemma 4 is a monotonicity we may need. Thm 5 gives an exact volatility test on K_n for unit tests. Its hypotheses (undirected, no sink, threshold deg) match ours exactly.
- **J. B. Lewis ('JBL'), 'Who wins this two-player game based on the sandpile model?', MathOverflow question 30251 (posted 2 July 2010), with one answer by user6979 (not accepted)** (read in source)  
  https://mathoverflow.net/questions/30251/who-wins-this-two-player-game-based-on-the-sandpile-model  
  *Results:* Our coloured mechanic. Blue and Green alternately add a token to an unclaimed vertex (claiming it) or to one of their own. A degree-d vertex topples on receiving d tokens. The mover colours every vertex a token lands on during the resulting topplings; the question notes that abelianness makes the toppling order irrelevant. WIN CONDITION: colour the entire graph (not an endless stabilization). Facts in the question: first-player win on K_n (play n-1 times on one vertex); second-player win on the path with 3 vertices. It also asks about directed graphs. The answer argues that on the n-cycle Player 1 wins iff n is odd, by keeping a component of chips the player occupies. It conjectures that P1 wins on even paths and suspects P2 wins on odd ones, and says general graphs are beyond the argument. It says KJumpingCube is 'precisely this game' on grids, which is not quite right (see the KJumpingCube entry).  
  *Relevance:* The closest published statement of our game. An endless stabilization fires every vertex (our finding 2), so it colours the whole graph and wins under both rules. But a finite avalanche that colours everything wins only under MathOverflow's rule. Our end rule is therefore stricter, and outcomes can differ. The cycle analysis is a test case.
- **B. Reiniger, 'Combinatorial games' (blog post, 1 July 2018)** (read in source)  
  https://bmreiniger.github.io/blog/2018/07/01/combinatorial-games/  
  *Results:* Calls the last-mover-wins game 'Chaos', from a summer research group. It does not name Puleo. P1 wins on every K_n with n <= 10 (computer). The group ('we') proved P1 wins for odd n. Game chip number for n=2..8: 1, 4, 8, 12, 18, 26, 34, against lower bounds 1, 3, 6, 10, 15, 21, 28 (C(n,2)) and upper bounds 1, 4, 9, 16, 25, 36, 49 ((n-1)^2).  
  *Relevance:* A computational baseline for the uncoloured game on K_n. The previous summary credited the odd-n proof to Reiniger personally; the post says 'we'. Note also the naming clash: REGS uses 'Chaos' for Lewis's colouring game.
- **A. Björner, L. Lovász, P. W. Shor, 'Chip-firing games on graphs', European J. Combin. 12(4) (1991) 283–291, doi:10.1016/S0195-6698(13)80111-4** (from memory)  
  https://doi.org/10.1016/S0195-6698(13)80111-4  
  *Results:* Undirected graphs, no sink. Finite games all have the same length and final configuration, and either all legal games from a configuration are finite or all are infinite. N < m chips: always finite. N > 2m-n: always infinite. m <= N <= 2m-n: depends on the configuration. On a connected graph an infinite game fires every vertex infinitely often. Theorem numbers NOT verified: I could not open the paper (ScienceDirect returned 403). The thresholds are confirmed second-hand by Bonato–Kinnersley–Prałat and Wikipedia.  
  *Relevance:* The basis of our findings (1)-(3).
- **A. Björner, L. Lovász, 'Chip-firing games on directed graphs', J. Algebraic Combin. 1(4) (1992) 305–328** (search snippet only)  
  https://emis.univie.ac.at/journals/JACO/Volume1_4/l31v67681vv718ll.html  
  *Results:* Digraph version. From a fixed configuration, either every legal game can be continued indefinitely, or every legal game terminates after the same number of moves with the same final configuration (as quoted by Hujter–Tóthmérész). It also relates the shortest period of infinite games to the longest terminating game.  
  *Relevance:* The general strong-convergence statement behind our finding (1) and behind 'never-ending is a property of the configuration, not of the firing order'.
- **B. Hujter, L. Tóthmérész, 'Chip-firing based methods in the Riemann–Roch theory of directed graphs', European J. Combin. 78 (2019) 90–104; arXiv:1511.03568** (search snippet only)  
  https://arxiv.org/abs/1511.03568  
  *Results:* Lemma 2.7: on a strongly connected digraph, every vertex fires infinitely often in any infinite legal game. The proof: a vertex loses chips only by firing, so a vertex that stops firing eventually blocks its in-neighbours. The paper also restates the Björner–Lovász dichotomy.  
  *Relevance:* A citable, checkable statement of one direction of our finding (2), with a short proof suitable for Lean.
- **G. Tardos, 'Polynomial bound for a chip firing game on graphs', SIAM J. Discrete Math. 1(3) (1988) 397–398, doi:10.1137/0401039; with K. Eriksson, 'No polynomial bound for the chip firing game on directed graphs', Proc. AMS 112(4) (1991)** (search snippet only)  
  https://epubs.siam.org/doi/10.1137/0401039  
  *Results:* A terminating chip-firing game on an undirected graph lasts polynomially many firings. Goldberg quotes the bound as s <= n·N·D (N chips, D diameter), often stated as O(n^4), and Tardos gives an example needing Θ(n^4) moves. Eriksson shows no polynomial bound exists on digraphs.  
  *Relevance:* Bounds the work in a single finite stabilization (one move of our game), which matters for implementation and for any complexity analysis. I did not see the exact form of the bound in the original.
- **S. Hopkins, T. McConville, J. Propp, 'Sorting via chip-firing', Electronic J. Combin. 24(3) (2017) P3.13, doi:10.37236/6823; arXiv:1612.06816; FPSAC 2017 extended abstract** (read in source)  
  https://arxiv.org/abs/1612.06816  
  *Results:* Labelled chips on Z: two chips a<b at the same vertex fire together, a moving left and b right. Thm 13: from n=2m chips at the origin, the stable configuration is sorted. Odd n: confluence fails; an explicit 3-chip example is given, and a preselected chip can be kept at the origin. Lemma 2: unlabelled confluence via Newman's lemma. Thm 28: type B analogue. I did not check the FPSAC/SLC volume number (78B #30).  
  *Relevance:* The main line on coloured or labelled chips. There, labels decide motion and confluence can fail. In our game colours never affect motion, and only the mover's colour moves during a stabilization, which is why owners stay order-independent.
- **C. Klivans, P. Liscio, 'Confluence in labeled chip-firing', arXiv:2006.12324 (June 2020; FPSAC 2020 poster; submitted to JCTA). Also C. J. Klivans, The Mathematics of Chip-Firing, CRC Press, 2018** (read in source)  
  https://arxiv.org/abs/2006.12324  
  *Results:* A new proof of the Hopkins–McConville–Propp sorting theorem for an even number of chips on a line, and applications to further confluence conjectures for labelled chip-firing. The previous summary said Klivans' book has a red/blue coloured chip-firing model; I did not verify that.  
  *Relevance:* Background only; no capture or recolouring of piles.
- **B. Bond, L. Levine, 'Abelian networks I. Foundations and examples', SIAM J. Discrete Math. 30 (2016) 856–874, doi:10.1137/15M1030984; arXiv:1309.3445. Sequels: Bond–Levine, 'Abelian networks II. Halting on all inputs', Selecta Math. 22 (2016), arXiv:1409.0169; S. H. Chan, L. Levine, 'Abelian networks IV. Dynamics of nonhalting networks', Mem. AMS 276 (2022) no. 1358, arXiv:1804.03322** (read in source)  
  https://arxiv.org/abs/1309.3445  
  *Results:* Part I: an automaton at each vertex of a DIRECTED graph (loops and multi-edges allowed). Def. 2.1: a processor is abelian if its final state and the number of letters it sends along each edge depend only on how many of each input letter it receives; checking words of length 2 suffices. Thm 4.6: halting status, final states and run times are order-independent. Lemma 4.3: least action principle. Lemma 4.4: halting dichotomy. Lemma 4.7: local abelianness implies global abelianness, under the hypothesis that the network halts on all inputs. Part II: a finite irreducible abelian network halts on all inputs iff the Perron–Frobenius eigenvalue of its production matrix is below 1; generalises an unpublished theorem of Gabrielov for toppling networks. Part IV: theory of nonhalting networks; update-order-free notions such as minimal period; a torsion group.  
  *Relevance:* A general framework for our finding (1). My inference, not in the paper: during a stabilization every incoming chip is the mover's, so the input alphabet is unary, and a state of (chip count, owner) is trivially abelian under Def. 2.1. Our owner-independence then follows from Thm 4.6 and Lemma 4.4. Part IV is relevant to never-ending stabilizations.
- **KDE, The KJumpingCube Handbook (M. Kiefer; later maintained by I. Wadham)** (search snippet only)  
  https://docs.kde.org/stable/fr/kdegames/kjumpingcube/rules_and_tips.html  
  *Results:* Grid game. A player increases a square they own or an unowned square. A square spills when its points EXCEED its number of orthogonal neighbours: e.g. an interior square at 5 points sends 4 to its neighbours and keeps 1, and the maximum any square reaches is 6. Neighbours are captured. The goal is to own all squares. Inspired by an unnamed Commodore 64 game.  
  *Relevance:* The game behind MathOverflow 30251. Its threshold is deg+1 with one point kept, while MathOverflow and our game use deg. This is a constant shift per vertex, but it changes the 2m-n bounds, so it is not 'precisely' the same game.
- **J. Erickson, 'Sowing games', in Games of No Chance (R. J. Nowakowski, ed.), MSRI Publications 29, Cambridge Univ. Press, 1996, pp. 287–297** (search snippet only)  
  https://jeffe.cs.illinois.edu/pubs/sowing.html  
  *Results:* An initial CGT investigation of two sowing games proposed by Conway and Guy: Sowing and Atomic Wari (Erickson's invention). Atomic Wari is all-small, so all its positions have infinitesimal values, and in the presence of remote stars, atomic weights decide play. Erratum: the first entry of Table 1 should read '2111' = 1/2, and the correct value of 211 is *.  
  *Relevance:* The nearest CGT treatment of a chip-moving game. Our game does not split into sums, has a non-normal end condition and allows more than two players, so CGT values are not directly applicable.
- **D. M. Broline, D. E. Loeb, 'The combinatorics of Mancala-type games: Ayo, Tchoukaitlon, and 1/pi', arXiv:math/9502225 (1995), report LACES 90D-95-1** (read in source)  
  https://arxiv.org/abs/math/9502225  
  *Results:* Relates Ayo endgames to winning positions of the solitaire Tchoukaitlon and determines the periodicity of pit occupancies. With n pits, the number of stones in a winning position grows asymptotically no faster than n^2/pi. The abstract does not mention chip-firing.  
  *Relevance:* Mancala combinatorics; no chip-firing or capture link. Peripheral.
- **F. C. Alcaraz, P. Pyatov, V. Rittenberg, 'Two-component abelian sandpile models', Phys. Rev. E 79 (2009) 042102, doi:10.1103/PhysRevE.79.042102; arXiv:0810.4053** (read in source)  
  https://arxiv.org/abs/0810.4053  
  *Results:* In multi-component sandpiles, associativity of the abelian algebras forces nonlinear relations among toppling probabilities. Models with two conservation laws have only trivial avalanches.  
  *Relevance:* A different multi-species sandpile notion (conserved species, no capture). Peripheral.
- **C. Moore, M. Nilsson, 'The computational complexity of sandpiles', J. Stat. Phys. 96 (1999) 205–224; arXiv:cond-mat/9808183** (search snippet only)  
  https://arxiv.org/abs/cond-mat/9808183  
  *Results:* Predicting the final state of a sandpile is P-complete in dimension d >= 3, and so is deciding whether a state is recurrent. Faster-than-simulation algorithms exist in d=1. d=2 is left open.  
  *Relevance:* Computing the result of a single move of our game (one stabilization) is P-hard on general graphs. This is the only complexity result found near our game; it says nothing about the hardness of deciding the winner.
- **Brilliant Math & Science Wiki, 'Chain Reaction (Game)'** (read in source)  
  https://brilliant.org/wiki/chain-reaction-game/  
  *Results:* m×n grid, commonly 9×6. Critical mass = number of orthogonal neighbours (2, 3 or 4). An explosion converts neighbouring orbs to the exploder's colour. 'The winner is the one who eliminates every other player's orbs.' Calls it 'a deterministic combinatorial game of perfect information for 2 - 8 players'. Heuristics only.  
  *Relevance:* The folk rules: same threshold and capture as ours, but the win is by elimination. No theory.
- **D. Jenkins, C. Frayn, 'Highly Volatile Game Tree Search in Chain Reaction' (original publication not found); summarised on the TU Berlin AlgoDat seminar wiki** (search snippet only)  
  https://wiki.neuro.tu-berlin.de/home/teaching/2025ss-AlgoDat-SE/WikiGames/Chain-Reaction  
  *Results:* According to the wiki: progressive pruning plus a volatility heuristic, with Monte Carlo playouts; 1000 games on a 5×5 board. It beats random play and does poorly against minimax at equal depth.  
  *Relevance:* AI search, not theory. I could not confirm that the paper exists beyond this wiki page.
- **M. Beougher, K. Ding, M. Everett, R. Huang, C. Lee, R. Morrison, B. Weber, 'Chip-firing on the Platonic solids: a primer for studying graph gonality', arXiv:2407.05158 (2024)** (read in source)  
  https://arxiv.org/abs/2407.05158  
  *Results:* An introduction to chip-firing games and gonality (independent sets, treewidth, scramble number, Dhar's burning algorithm). First proofs that the dodecahedron has gonality 6 and the icosahedron gonality 9. The two-player 'gonality game' is placement followed by a debt check, not alternating play.  
  *Relevance:* The divisor-theory sense of 'chip-firing game'; not relevant to our game.

*Open questions from this angle:* 1. Who wins our coloured game, with the mover winning an endless stabilization, on any nontrivial family? Nothing is published. MathOverflow 30251 uses a different win condition (colour the whole graph) and has only an informal cycle argument. Because our end rule is stricter, even the cycle result needs rechecking.
2. Puleo's uncoloured game: Conjecture 1 (P1 wins on K_n) is open for even n beyond n=10, which has been checked by computer. Exact toppling numbers are unknown even for K_n. Cranston–West appears never to have been published. Effect of the colour constraint: the uncoloured bounds (at least m, at most 2m-n+1, exactly n-1 on trees) transfer to our game only while every player has a legal move. With colours a player can have none: all vertices owned by others. How our rules handle this, and whether trees reduce to parity, is open and specific to us.
3. Formalisation: none of the BLS facts, the Bonato–Kinnersley–Prałat lemmas (Lemma 3, Lemma 4, Thm 5) or the REGS length bounds has been machine-checked. Owner-independence could be derived from Bond–Levine (unary alphabet, so state = (count, owner) is abelian), but no one has written this down.
4. Complexity: deciding the winner is in PSPACE because games have bounded length (at most 2m-n+1 moves, each stabilization polynomial by Tardos or else detected as never-ending). Hardness is unstudied for Chain Reaction, KJumpingCube and Puleo's game. Moore–Nilsson only gives P-hardness of computing a single move.
5. No CGT, misère or more-than-two-player analysis of any of these games was found.
6. Verification gaps: BLS theorem numbers, the original Jenkins–Frayn paper, and the red/blue chips claim about Klivans' book remain unverified.
