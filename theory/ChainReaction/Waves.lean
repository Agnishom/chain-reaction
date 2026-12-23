module

public import ChainReaction.Divergence

/-!
# Waves

The engine stabilizes a configuration in *waves*: it fires every unstable vertex once, then
looks again. This file shows that this schedule is a legal firing order, so that every theorem
about legal firing sequences (the odometer formula, conservation of chips, …) applies to it.

* Distinct unstable vertices can be fired in any order (`legal_of_nodup`): firing one vertex never
  takes chips from another. The result depends only on the set of vertices fired
  (`fireAll_apply_of_nodup`), and two unstable vertices commute (`fire_comm`). Without the
  hypotheses this fails: firing a vertex twice, or a vertex that is not unstable, can lose chips.
* A *wave* fires the vertices unstable in `c` (`unstableSet`) once each, in any order. Its result
  has the closed form `wave`, by the odometer formula (`fireAll_eq_wave`). Iterating waves is a
  legal firing sequence (`legal_sequenceOfWaves`), which ends in the iterated wave
  (`fireAll_sequenceOfWaves`).
* `runWaves` fires waves until the configuration is stable, for at most `fuel` waves, and returns
  the waves it fired with the configuration it reached. It reduces by `decide` on small boards.
  When it reports a stable configuration, its waves stabilize `c` (`stabilizes_of_runWaves`).
  `runWavesUntilAllFired` also stops, as the engine does, as soon as every vertex has fired; when
  it reports this, it has found a legal sequence in which every vertex fires
  (`legal_of_runWavesUntilAllFired`).
* **The engine's test terminates** (`exists_runWavesUntilAllFired`): on a connected graph, enough
  fuel makes `runWavesUntilAllFired` reach a stable configuration or fire every vertex. Otherwise
  every wave is nonempty, the waves form an infinite legal sequence, and such a sequence fires
  every vertex (`exists_forall_mem_range_map`). On a disconnected graph the test may run forever
  (an example is at the end).

A wave is a set of vertices (a `Finset`), as the order of its firings does not matter. The firing
sequence of a list of waves lists each wave in some order (`sequenceOfWaves`); any other order
would do (`fireAll_eq_wave` holds for every enumeration).
-/

@[expose] public section

namespace ChainReaction

open Finset SimpleGraph

/-! ## The firing sequence of a list of waves -/

section Sequence

variable {V : Type*}

/-- The firing sequence of a list of waves: the vertices of each wave, in some order. -/
noncomputable def sequenceOfWaves (ws : List (Finset V)) : List V :=
  ws.flatMap Finset.toList

/-- No waves fire nothing. -/
@[simp, grind =] theorem sequenceOfWaves_nil : sequenceOfWaves ([] : List (Finset V)) = [] := rfl

/-- A vertex fires in a list of waves iff it lies in one of them. -/
@[simp, grind =] theorem mem_sequenceOfWaves {ws : List (Finset V)} {v : V} :
    v ∈ sequenceOfWaves ws ↔ ∃ s ∈ ws, v ∈ s := by
  simp [sequenceOfWaves]

/-- The firing sequence of the waves `ws ++ ws'`. -/
@[simp, grind =] theorem sequenceOfWaves_append (ws ws' : List (Finset V)) :
    sequenceOfWaves (ws ++ ws') = sequenceOfWaves ws ++ sequenceOfWaves ws' := by
  simp [sequenceOfWaves]

/-- The firing sequence of a single wave. -/
@[simp, grind =] theorem sequenceOfWaves_singleton (s : Finset V) :
    sequenceOfWaves [s] = s.toList := by
  simp [sequenceOfWaves]

end Sequence

variable {V : Type*} [Fintype V] {G : SimpleGraph V} [DecidableRel G.Adj]

/-! ## Firing distinct unstable vertices -/

section Distinct

variable [DecidableEq V]

/-- Distinct unstable vertices can be fired in any order: each stays unstable while the others
fire. -/
theorem legal_of_nodup {c : Configuration V} {l : List V} (hl : l.Nodup)
    (hu : ∀ v ∈ l, Unstable G c v) : Legal G c l := by
  induction l generalizing c with
  | nil => simp
  | cons v l ih =>
    simp only [List.nodup_cons, List.mem_cons, forall_eq_or_imp] at hl hu
    exact ⟨hu.1, ih hl.2 fun w hw =>
      (hu.2 w hw).fire_of_ne (ne_of_mem_of_not_mem hw hl.1).symm⟩

/-- Firing distinct unstable vertices: each of them loses its threshold of chips, and each vertex
gains one chip per neighbour fired. The result depends only on the set of vertices fired. -/
theorem fireAll_apply_of_nodup {c : Configuration V} {l : List V} (hl : l.Nodup)
    (hu : ∀ v ∈ l, Unstable G c v) (u : V) :
    fireAll G c l u =
      c u - (if u ∈ l then G.degree u else 0) + #{w ∈ G.neighborFinset u | w ∈ l} := by
  have h := fireAll_apply_eq (legal_of_nodup hl hu) u
  simp only [hl.count, Nat.cast_ite, Nat.cast_one, Nat.cast_zero, sum_boole] at h
  split_ifs at h ⊢ with hmem
  · have := unstable_iff.mp (hu u hmem)
    omega
  · omega

/-- Two orders of the same distinct unstable vertices fire to the same configuration. -/
theorem fireAll_eq_of_perm_of_nodup {c : Configuration V} {l l' : List V} (hl : l.Nodup)
    (hu : ∀ v ∈ l, Unstable G c v) (h : l.Perm l') : fireAll G c l = fireAll G c l' :=
  fireAll_eq_of_perm (legal_of_nodup hl hu)
    (legal_of_nodup (h.nodup_iff.mp hl) fun v hv => hu v (h.mem_iff.mpr hv)) h

/-- Firing two unstable vertices commutes. -/
theorem fire_comm {c : Configuration V} {v w : V} (hv : Unstable G c v) (hw : Unstable G c w) :
    fire G (fire G c v) w = fire G (fire G c w) v := by
  by_cases h : v = w
  · rw [h]
  · simpa using fireAll_eq_of_perm_of_nodup (l := [v, w]) (by simpa using h)
      (by simp [hv, hw]) (.swap w v [])

end Distinct

/-! ## A wave -/

variable (G)

/-- The vertices unstable in `c`: those that fire in the next wave. -/
def unstableSet (c : Configuration V) : Finset V := {v | Unstable G c v}

/-- A wave fires each vertex unstable in `c` once, in any order (`fireAll_eq_wave`): the unstable
vertices lose their threshold of chips, and each vertex gains one chip per unstable
neighbour. -/
def wave (c : Configuration V) : Configuration V := fun u =>
  c u - (if Unstable G c u then G.degree u else 0) + #{w ∈ G.neighborFinset u | Unstable G c w}

variable {G}

/-- The vertices of `unstableSet G c` are the unstable ones. -/
@[simp, grind =] theorem mem_unstableSet {c : Configuration V} {v : V} :
    v ∈ unstableSet G c ↔ Unstable G c v := by
  simp [unstableSet]

/-- A configuration is stable iff no vertex fires in its wave. -/
theorem unstableSet_eq_empty {c : Configuration V} : unstableSet G c = ∅ ↔ Stable G c := by
  simp [eq_empty_iff_forall_notMem, stable_iff_forall_not_unstable]

/-- The wave of a stable configuration fires nothing. -/
@[simp] theorem wave_of_stable {c : Configuration V} (h : Stable G c) : wave G c = c := by
  rw [stable_iff_forall_not_unstable] at h
  funext u
  simp [wave, h]

/-! ## Iterated waves -/

variable (G)

/-- The first `n` waves from `c`: wave `k` fires the vertices unstable after `k` waves. -/
def waves (c : Configuration V) (n : ℕ) : List (Finset V) :=
  (List.range n).map fun k => unstableSet G ((wave G)^[k] c)

variable {G}

/-- The first `n + 1` waves are the first `n`, then the next one. -/
theorem waves_succ (c : Configuration V) (n : ℕ) :
    waves G c (n + 1) = waves G c n ++ [unstableSet G ((wave G)^[n] c)] := by
  simp [waves, List.range_succ]

/-! ## Firing in waves is legal -/

section Fire

variable [DecidableEq V]

/-- Firing the unstable vertices of `c` once each, in any order, is legal. -/
theorem legal_of_mem_iff_unstable {c : Configuration V} {l : List V} (hl : l.Nodup)
    (h : ∀ v, v ∈ l ↔ Unstable G c v) : Legal G c l :=
  legal_of_nodup hl fun v => (h v).mp

/-- Firing the unstable vertices of `c` once each, in any order, gives the wave of `c`. -/
theorem fireAll_eq_wave {c : Configuration V} {l : List V} (hl : l.Nodup)
    (h : ∀ v, v ∈ l ↔ Unstable G c v) : fireAll G c l = wave G c :=
  funext fun u => by simp [fireAll_apply_of_nodup hl (fun v => (h v).mp), wave, h]

/-- A wave is a legal firing sequence. -/
theorem legal_wave (c : Configuration V) : Legal G c (unstableSet G c).toList :=
  legal_of_mem_iff_unstable (nodup_toList _) (by simp)

/-- A wave ends in `wave G c`. -/
@[simp] theorem fireAll_wave (c : Configuration V) :
    fireAll G c (unstableSet G c).toList = wave G c :=
  fireAll_eq_wave (nodup_toList _) (by simp)

/-- A wave conserves the total number of chips. -/
@[simp] theorem total_wave (c : Configuration V) : (wave G c).total = c.total := by
  rw [← fireAll_wave, total_fireAll (legal_wave c)]

/-- The first `n` waves end in the `n`-th iterated wave. -/
@[simp] theorem fireAll_sequenceOfWaves (c : Configuration V) (n : ℕ) :
    fireAll G c (sequenceOfWaves (waves G c n)) = (wave G)^[n] c := by
  induction n with
  | zero => simp [waves]
  | succ n ih => simp [waves_succ, ih, Function.iterate_succ_apply']

/-- **Firing in waves is legal.** The first `n` waves form a legal firing sequence. -/
theorem legal_sequenceOfWaves (c : Configuration V) (n : ℕ) :
    Legal G c (sequenceOfWaves (waves G c n)) := by
  induction n with
  | zero => simp [waves]
  | succ n ih => simp [waves_succ, ih, legal_wave]

end Fire

/-! ## Running waves -/

/-- The state of a run of waves: the waves fired so far, and the configuration reached. -/
abbrev WaveRun (V : Type*) := List (Finset V) × Configuration V

variable (G)

/-- One step of a run of waves: unless `stop` holds, fire the next wave and record it. -/
def waveStep (stop : WaveRun V → Prop) [DecidablePred stop] (p : WaveRun V) : WaveRun V :=
  if stop p then p else (p.1 ++ [unstableSet G p.2], wave G p.2)

/-- Fire waves from `c` until `stop` holds, for at most `fuel` waves. -/
def runWavesUntil (stop : WaveRun V → Prop) [DecidablePred stop] (fuel : ℕ)
    (c : Configuration V) : WaveRun V :=
  (waveStep G stop)^[fuel] ([], c)

/-- Fire waves from `c` until the configuration is stable, for at most `fuel` waves. -/
def runWaves (fuel : ℕ) (c : Configuration V) : WaveRun V :=
  runWavesUntil G (fun p => Stable G p.2) fuel c

/-- Every vertex has fired in some wave of `ws`. -/
def EveryVertexFired (ws : List (Finset V)) : Prop := ∀ v, ∃ s ∈ ws, v ∈ s

/-- Whether every vertex has fired is decidable. -/
instance [DecidableEq V] (ws : List (Finset V)) : Decidable (EveryVertexFired ws) :=
  inferInstanceAs (Decidable (∀ _, _))

/-- Fire waves from `c` until the configuration is stable or every vertex has fired (the engine's
test), for at most `fuel` waves. -/
def runWavesUntilAllFired [DecidableEq V] (fuel : ℕ) (c : Configuration V) : WaveRun V :=
  runWavesUntil G (fun p => Stable G p.2 ∨ EveryVertexFired p.1) fuel c

variable {G}

/-- A run of waves has fired the first `k` waves, for some `k ≤ fuel`, and reached the `k`-th
iterated wave. -/
theorem runWavesUntil_eq (stop : WaveRun V → Prop) [DecidablePred stop] (fuel : ℕ)
    (c : Configuration V) :
    ∃ k ≤ fuel, runWavesUntil G stop fuel c = (waves G c k, (wave G)^[k] c) := by
  induction fuel with
  | zero => exact ⟨0, le_rfl, rfl⟩
  | succ n ih =>
    obtain ⟨k, hk, h⟩ := ih
    rw [runWavesUntil, Function.iterate_succ_apply', ← runWavesUntil, h, waveStep]
    split_ifs
    · exact ⟨k, by omega, rfl⟩
    · exact ⟨k + 1, by omega, by simp [waves_succ, Function.iterate_succ_apply']⟩

/-- A run of waves either stops, or has fired all its `fuel` waves. -/
theorem runWavesUntil_stop_or_eq (stop : WaveRun V → Prop) [DecidablePred stop] (fuel : ℕ)
    (c : Configuration V) :
    stop (runWavesUntil G stop fuel c) ∨
      runWavesUntil G stop fuel c = (waves G c fuel, (wave G)^[fuel] c) := by
  induction fuel with
  | zero => exact .inr rfl
  | succ n ih =>
    rw [runWavesUntil, Function.iterate_succ_apply', ← runWavesUntil, waveStep]
    by_cases hs : stop (runWavesUntil G stop n c)
    · simp [hs]
    · have h := ih.resolve_left hs
      rw [h] at hs ⊢
      simp [hs, waves_succ, Function.iterate_succ_apply']

variable [DecidableEq V]

/-- **Soundness of runs.** The waves of a run form a legal firing sequence from `c`. -/
theorem legal_runWavesUntil (stop : WaveRun V → Prop) [DecidablePred stop] (fuel : ℕ)
    (c : Configuration V) : Legal G c (sequenceOfWaves (runWavesUntil G stop fuel c).1) := by
  obtain ⟨k, -, h⟩ := runWavesUntil_eq (G := G) stop fuel c
  rw [h]
  exact legal_sequenceOfWaves c k

/-- The waves of a run end in the configuration it reached. -/
@[simp] theorem fireAll_runWavesUntil (stop : WaveRun V → Prop) [DecidablePred stop] (fuel : ℕ)
    (c : Configuration V) :
    fireAll G c (sequenceOfWaves (runWavesUntil G stop fuel c).1) =
      (runWavesUntil G stop fuel c).2 := by
  obtain ⟨k, -, h⟩ := runWavesUntil_eq (G := G) stop fuel c
  simp [h]

/-- **Soundness of `runWaves`.** When it reports a stable configuration, its waves stabilize
`c`. -/
theorem stabilizes_of_runWaves {fuel : ℕ} {c : Configuration V}
    (h : Stable G (runWaves G fuel c).2) :
    Stabilizes G c (sequenceOfWaves (runWaves G fuel c).1) :=
  ⟨legal_runWavesUntil _ fuel c, by rwa [runWaves, fireAll_runWavesUntil]⟩

/-- **Soundness of the engine's test.** When `runWavesUntilAllFired` reports that every vertex has
fired, its waves form a legal firing sequence in which every vertex fires. -/
theorem legal_of_runWavesUntilAllFired {fuel : ℕ} {c : Configuration V}
    (h : EveryVertexFired (runWavesUntilAllFired G fuel c).1) :
    Legal G c (sequenceOfWaves (runWavesUntilAllFired G fuel c).1) ∧
      ∀ v, v ∈ sequenceOfWaves (runWavesUntilAllFired G fuel c).1 :=
  ⟨legal_runWavesUntil _ fuel c, fun v => mem_sequenceOfWaves.mpr (h v)⟩

/-! ## The engine's test terminates -/

omit [DecidableEq V] in
/-- The firing sequence of the first `n + 1` waves extends that of the first `n`. -/
theorem sequenceOfWaves_waves_succ (c : Configuration V) (n : ℕ) :
    sequenceOfWaves (waves G c (n + 1)) =
      sequenceOfWaves (waves G c n) ++ (unstableSet G ((wave G)^[n] c)).toList := by
  simp [waves_succ]

/-- If no wave reaches a stable configuration, waves go on forever, and on a connected graph some
number of waves fires every vertex. -/
theorem exists_everyVertexFired (hG : G.Connected) {c : Configuration V}
    (h : ∀ n, ¬ Stable G ((wave G)^[n] c)) : ∃ n, EveryVertexFired (waves G c n) := by
  set L : ℕ → List V := fun n => sequenceOfWaves (waves G c n)
  have hpre {m n : ℕ} (hmn : m ≤ n) : L m <+: L n := by
    induction n, hmn using Nat.le_induction with
    | base => exact List.prefix_rfl
    | succ n _ ih =>
      exact ih.trans (by simp only [L, sequenceOfWaves_waves_succ]; exact List.prefix_append _ _)
  -- Each wave fires some vertex, so `n` waves fire at least `n` times.
  have hlen (n : ℕ) : n ≤ (L n).length := by
    induction n with
    | zero => simp
    | succ n ih =>
      have := card_pos.mpr (ne_empty_iff_nonempty.mp (mt unstableSet_eq_empty.mp (h n)))
      simp only [L, sequenceOfWaves_waves_succ, List.length_append, length_toList] at ih ⊢
      omega
  -- The infinite sequence of firings of all the waves.
  let s (k : ℕ) : V := (L (k + 1))[k]'(hlen (k + 1))
  have hs (n : ℕ) : (List.range n).map s = (L n).take n :=
    List.ext_getElem (by simp [hlen n]) fun i h₁ h₂ => by
      simp only [List.length_map, List.length_range] at h₁
      simp [s, (hpre (show i + 1 ≤ n by omega)).getElem]
  have hl (n : ℕ) : Legal G c ((List.range n).map s) := by
    have := legal_sequenceOfWaves (G := G) c n
    rw [← List.take_append_drop n (sequenceOfWaves _), legal_append] at this
    exact hs n ▸ this.1
  obtain ⟨n, hn⟩ := exists_forall_mem_range_map hG hl
  exact ⟨n, fun v => mem_sequenceOfWaves.mp (List.mem_of_mem_take (hs n ▸ hn v))⟩

/-- **The engine's test terminates.** On a connected graph, firing in waves reaches a stable
configuration or fires every vertex, after finitely many waves. -/
theorem exists_runWavesUntilAllFired (hG : G.Connected) (c : Configuration V) :
    ∃ fuel, Stable G (runWavesUntilAllFired G fuel c).2 ∨
      EveryVertexFired (runWavesUntilAllFired G fuel c).1 := by
  suffices ∃ n, Stable G ((wave G)^[n] c) ∨ EveryVertexFired (waves G c n) by
    obtain ⟨n, hn⟩ := this
    refine ⟨n, (runWavesUntil_stop_or_eq (G := G) (fun p => Stable G p.2 ∨ EveryVertexFired p.1)
      n c).elim id fun h => ?_⟩
    rwa [runWavesUntilAllFired, h]
  by_cases h : ∃ n, Stable G ((wave G)^[n] c)
  · exact h.imp fun _ => .inl
  · exact (exists_everyVertexFired hG (not_exists.mp h)).imp fun _ => .inr

end ChainReaction

/-! ## Examples -/

namespace ChainReaction

open SimpleGraph

/-! ### The hypotheses of `legal_of_nodup` and `fire_comm`

On the path `0 — 1 — 2`, a chip at an end can fire once but not twice, and firing the middle
vertex before it is unstable loses a chip, so that the order matters. -/

example : Legal P₃ ![1, 0, 1] [0, 2] ∧ Legal P₃ ![1, 0, 1] [2, 0] := by decide
example : ¬ Legal P₃ ![1, 0, 0] [0, 0] := by decide
example : fireAll P₃ ![1, 1, 0] [0, 1] ≠ fireAll P₃ ![1, 1, 0] [1, 0] := by decide

/-! ### Waves on the 3 × 3 grid

Corners have threshold two, edge cells three and the centre four. Start with four chips in the
corner `(0, 0)` and two in each of its neighbours. The first wave fires the corner alone, the
second fires the corner and both its neighbours, and the third fires the corner again: the corner
fires in three consecutive waves, and the result is stable. -/

/-- Four chips in a corner of the 3 × 3 grid, and two in each of its neighbours. -/
private def cornerPile : Configuration (Fin 3 × Fin 3) := fun x =>
  if x = (0, 0) then 4 else if x = (0, 1) ∨ x = (1, 0) then 2 else 0

example : unstableSet (grid 3 3) cornerPile = {(0, 0)} := by decide
example : unstableSet (grid 3 3) (wave (grid 3 3) cornerPile) = {(0, 0), (0, 1), (1, 0)} := by
  decide
-- The wave agrees with firing its vertices (`fireAll_eq_wave`).
example : wave (grid 3 3) cornerPile = fireAll (grid 3 3) cornerPile [(0, 0)] := by decide

example : (runWaves (grid 3 3) 10 cornerPile).1 = [{(0, 0)}, {(0, 0), (0, 1), (1, 0)}, {(0, 0)}] ∧
    Stable (grid 3 3) (runWaves (grid 3 3) 10 cornerPile).2 := by
  decide

example :
    Stabilizes (grid 3 3) cornerPile (sequenceOfWaves (runWaves (grid 3 3) 10 cornerPile).1) :=
  stabilizes_of_runWaves (by decide)

/-! ### Every vertex fires

Sixteen chips at the centre spread in five waves until every vertex has fired. -/

/-- Sixteen chips at the centre of the 3 × 3 grid. -/
private def centrePile : Configuration (Fin 3 × Fin 3) := fun x => if x = (1, 1) then 16 else 0

example : (runWavesUntilAllFired (grid 3 3) 10 centrePile).1.length = 5 ∧
    EveryVertexFired (runWavesUntilAllFired (grid 3 3) 10 centrePile).1 := by
  decide

-- A stable configuration on the 3 × 3 grid holds at most fifteen chips, so `runWaves` does not
-- reach one: soundness needs its report.
example : ¬ Stable (grid 3 3) (runWaves (grid 3 3) 6 centrePile).2 := by decide

example : Legal (grid 3 3) centrePile
      (sequenceOfWaves (runWavesUntilAllFired (grid 3 3) 10 centrePile).1) ∧
    ∀ v, v ∈ sequenceOfWaves (runWavesUntilAllFired (grid 3 3) 10 centrePile).1 :=
  legal_of_runWavesUntilAllFired (by decide)

/-! ### Beyond connected graphs

On two disjoint copies of `K₂` (`twoK₂`), one chip passes back and forth in the first copy. The
waves alternate between `{0}` and `{1}` forever: they never reach a stable configuration, and
never fire `2`. So the engine's test runs out of fuel, however much it has: its termination,
`exists_runWavesUntilAllFired`, needs a connected graph. -/

example (fuel : ℕ) : ¬ Stable twoK₂ (runWavesUntilAllFired twoK₂ fuel ![1, 0, 0, 0]).2 ∧
    ¬ EveryVertexFired (runWavesUntilAllFired twoK₂ fuel ![1, 0, 0, 0]).1 := by
  -- The waves alternate between one chip at `0` and one chip at `1`.
  have hcyc (k : ℕ) : (wave twoK₂)^[k] ![1, 0, 0, 0] = ![1, 0, 0, 0] ∨
      (wave twoK₂)^[k] ![1, 0, 0, 0] = ![0, 1, 0, 0] := by
    induction k with
    | zero => exact .inl rfl
    | succ k ih =>
      rw [Function.iterate_succ_apply']
      rcases ih with h | h <;> rw [h] <;> decide
  obtain ⟨k, -, h⟩ := runWavesUntil_eq (G := twoK₂)
    (fun p => Stable twoK₂ p.2 ∨ EveryVertexFired p.1) fuel ![1, 0, 0, 0]
  rw [runWavesUntilAllFired, h]
  dsimp only
  refine ⟨by rcases hcyc k with h | h <;> rw [h] <;> decide, fun hall => ?_⟩
  obtain ⟨w, hw, h2⟩ := hall 2
  obtain ⟨j, -, rfl⟩ := List.mem_map.mp hw
  rcases hcyc j with h | h <;> rw [h] at h2 <;> revert h2 <;> decide

end ChainReaction
