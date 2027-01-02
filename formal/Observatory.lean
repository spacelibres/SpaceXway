import Mathlib.Data.Nat.Basic

/- Arithmetic specifications. These proofs do not assert equivalence of compiled Rust. -/
namespace Observatory

-- The host envelope and the fixed header plus checksum leave exactly n IQ bytes.
theorem frame_size (n : ℕ) : 5 + (8 + (52 + n + 4)) = n + 69 := by omega
theorem frame_bounds (capacity record : ℕ)
    (hmin : 64 ≤ record) (hmax : record + 5 ≤ capacity) :
    13 + 52 ≤ record + 5 - 4 ∧ record + 5 - 4 ≤ capacity ∧
    (record + 5 - 4) - (13 + 52) = record - 64 := by omega

theorem sector_split (cell : ℕ) (h : cell < 268435456) :
    cell / 256 < 1048576 ∧ cell % 256 < 256 ∧
    256 * (cell / 256) + cell % 256 = cell :=
  ⟨by omega, Nat.mod_lt _ (by decide), Nat.div_add_mod _ _⟩

theorem nr_cell (hi lo : ℕ) (a : hi < 16) (b : lo < 4294967296) :
    hi * 4294967296 + lo < 68719476736 := by omega

theorem timestamp_scale (c : ℕ) :
    let scaled := (c * 160 + 120) / 240
    scaled * 240 ≤ c * 160 + 120 ∧ c * 160 ≤ scaled * 240 + 120 := by
  dsimp
  omega

theorem slot_bounds (t : ℕ) :
    (t / 600) * 600 ≤ t ∧ t < (t / 600 + 1) * 600 := by omega

end Observatory
#print axioms Observatory.sector_split
#print axioms Observatory.frame_bounds
#print axioms Observatory.nr_cell
#print axioms Observatory.timestamp_scale
#print axioms Observatory.slot_bounds
#print axioms Observatory.frame_size
namespace Observatory
-- TS 38.211 physical-layer identity reconstructed after PSS and SSS search.
theorem nr_identity (n1 n2 : ℕ) (a : n1 < 336) (b : n2 < 3) :
    3 * n1 + n2 < 1008 ∧ (3 * n1 + n2) / 3 = n1 ∧ (3 * n1 + n2) % 3 = n2 := by omega

theorem lte_identity (n1 n2 : ℕ) (a : n1 < 168) (b : n2 < 3) :
    3 * n1 + n2 < 504 ∧ (3 * n1 + n2) / 3 = n1 ∧ (3 * n1 + n2) % 3 = n2 := by omega

-- MSB in the broadcast MIB, low two bits from the PBCH frame position.
theorem frame_number (msb phase : ℕ) (a : msb < 256) (b : phase < 4) :
    4 * msb + phase < 1024 ∧ (4 * msb + phase) / 4 = msb ∧
    (4 * msb + phase) % 4 = phase := by omega

-- Squaring a nonnegative integral amplitude preserves distinguishability.
theorem equal_power (a b : ℕ) (h : a ^ 2 = b ^ 2) : a = b :=
  Nat.pow_left_injective (by decide : 2 ≠ 0) h
end Observatory
#print axioms Observatory.nr_identity
#print axioms Observatory.lte_identity
#print axioms Observatory.frame_number
#print axioms Observatory.equal_power
namespace Observatory

-- The LTE frame counter wraps without changing even/odd scheduling.
theorem even_after_wrap (n : ℕ) : (n % 1024) % 2 = n % 2 := by omega
theorem next_even (n : ℕ) : (n + n % 2) % 2 = 0 ∧ n + n % 2 ≤ n + 1 := by omega

-- Positive 16.16 fixed-point period split used by the TB command.
theorem period_split (t : ℕ) (lo : 6387200 ≤ t / 65536)
    (hi : t / 65536 ≤ 6412800) :
    t / 65536 * 65536 + t % 65536 = t ∧
    t % 65536 < 65536 ∧ 0 < t / 65536 ∧ t / 65536 < 4294967296 := by omega

theorem phase_fits (ticks period : ℕ) (lo : 6387200 ≤ period)
    (hi : period ≤ 6412800) :
    ticks % period < period ∧ ticks % period < 4294967296 := by
  have h := Nat.mod_lt ticks (show 0 < period by omega)
  omega

theorem accepted_ratio (received requested : ℕ) :
    received * 5 ≥ requested * 4 ↔ (requested * 4 + 4) / 5 ≤ received := by omega

-- stationPage in Listen to Space accepts a public report for exactly
-- 900,000 ms from its closing time. The upper endpoint is excluded.
theorem public_window (closed expires now : ℕ) (stamp : expires = closed + 900000) :
    (closed ≤ now ∧ now < expires) ↔
    (closed ≤ now ∧ now - closed < 15 * 60 * 1000) := by omega

-- Each Gaia record stores two 24-bit coordinates, an i16 magnitude and a colour.
theorem gaia_record_bounds (i n : ℕ) (valid : i < n) :
    9 * i + 8 < 9 * n ∧ (9 * i + 8) / 9 = i := by omega

theorem gaia_u24 (lo mid hi : ℕ) (a : lo < 256) (b : mid < 256) (c : hi < 256) :
    lo + 256 * mid + 65536 * hi ≤ 16777215 := by omega

-- The viewer retains eight bytes and expands the colour to three channels.
theorem gaia_colour_bounds (i n channel : ℕ) (valid : i < n) (rgb : channel < 3) :
    3 * i + channel < 3 * n ∧
    11 * i + 8 + channel < 11 * n ∧ (11 * i + 8 + channel) / 11 = i := by omega

-- Row-major addressing leaves the next offset within the same level's sentinel.
theorem gaia_tile_bounds (w h x y base : ℕ) (hx : x < w) (hy : y < h) :
    base + y * w + x + 1 ≤ base + h * w := by
  have step := Nat.mul_le_mul_right w (show y + 1 ≤ h from hy)
  rw [Nat.succ_mul] at step
  omega

-- The ADC accepts at most 4096 12-bit samples. One more valid sample
-- preserves the running sum bound and cannot overflow a u32.
theorem xiao_adc_step (n s x : ℕ) (hn : n < 4096)
    (hs : s ≤ n * 4095) (hx : x ≤ 4095) :
    s + x ≤ (n + 1) * 4095 ∧ s + x < 2 ^ 32 := by omega

-- A station may expose a live interval only before the three-second timeout.
theorem heartbeat_expired (seen now : ℕ) (stale : seen + 3000 ≤ now) :
    ¬ (now - seen < 3000) := by omega

theorem direct_commit (old made : ℕ) (nonempty : old < made)
    (cache : made - old ≤ 33) (limit : made ≤ 2048) :
    made - (old+1) ≤ 32 ∧ (old+1)*32 ≤ 65536 ∧ old*32 < (old+1)*32 := by omega

end Observatory
#print axioms Observatory.heartbeat_expired
#print axioms Observatory.direct_commit
#print axioms Observatory.xiao_adc_step
#print axioms Observatory.gaia_tile_bounds
#print axioms Observatory.gaia_colour_bounds
#print axioms Observatory.gaia_record_bounds
#print axioms Observatory.gaia_u24
#print axioms Observatory.even_after_wrap
#print axioms Observatory.next_even
#print axioms Observatory.period_split
#print axioms Observatory.phase_fits
#print axioms Observatory.accepted_ratio
#print axioms Observatory.public_window
