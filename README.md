# From MockProver to a real proof: example1 and example2

`MockProver` only checks that a witness satisfies the constraints. It never creates a proof.
Here one script creates real proofs and writes them to files, and another script reads and verifies them.

| file | what it does |
|---|---|
| `src/example1.rs`, `src/example2.rs` | the circuits, their `main` still runs `MockProver` for debugging |
| `src/prove.rs` | writes `example1.proof` and `example2.proof` |
| `src/verify.rs` | reads both files and verifies them |

## What to install

1. Rust, through [rustup](https://rustup.rs). You need version **1.85 or newer** (stable is fine, no nightly needed).

   ```bash
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
   ```

   If you already have rustup:

   ```bash
   rustup update stable
   ```

2. A C linker, which Rust needs for every project. On Debian/Ubuntu it is in `build-essential`,
   on macOS you get it with `xcode-select --install`.

Cargo downloads everything else (`halo2_proofs`, `rand_core`, ...) on the first build.

## Run it

From the root of the repo:

```bash
cargo run --release --bin prove
```

```bash
cargo run --release --bin verify
```

The build prints a lot of warnings about unused code, you can ignore them. The output at the end is

```
example1.proof: wrote 1280 bytes
example2.proof: wrote 1120 bytes
```

and

```
example1.proof: valid
example2.proof: valid
```

`verify` exits with code 1 if a proof is invalid. To see that, change `out` in `src/verify.rs` to 56 and run it again.

To debug a circuit, run it with `MockProver` first. It tells you which constraint fails,
whereas `create_proof` does not complain about a wrong witness: you just get a proof that does not verify.

```bash
cargo run --release --bin example1
```

```bash
cargo run --release --bin example2
```

## How it works

`MockProver::run(k, &circuit, instances)` is replaced by these steps:

| step | prover (`prove.rs`) | verifier (`verify.rs`) |
|---|---|---|
| 1. public parameters | `Params::new(k)` | the same |
| 2. keys | `keygen_vk`, then `keygen_pk` | `keygen_vk` |
| 3. proof | `create_proof` into a `Blake2bWrite` transcript | `verify_proof` from a `Blake2bRead` transcript |
| 4. file | `fs::write` | `fs::read` (comes first here) |

- **No setup file.** This halo2 version (zcash, with IPA commitments on the Pasta curves) has no trusted setup.
  Both sides compute the same parameters from `k`. `k` has to match the one of the prover.
- **No key file.** `halo2_proofs` 0.3 cannot write the verifying key to a file, so the verifier derives it
  again from the circuit, using `MyCircuit::default()`, which has no witness. If the circuit changes, old proofs become invalid.
- **Public inputs are not in the proof file.** The verifier has to decide which statement it wants to check,
  so `verify.rs` has its own `[a, b, out]`.
- **Instances** are indexed as `[circuit][instance column][row]`. Example 1 declares an instance column without using it,
  so it gets one empty column (`&[&[&[]]]`). Passing no column at all gives `InvalidInstances`.

## What "valid" does not tell you yet

The proof system only enforces what the circuit constrains, and these two circuits constrain less than it looks like:

- **Example 1** has no public inputs, so the proof only says "I know some numbers that fit the circuit".
  The loop also passes `&prev_a, &prev_b` to `assign_another_row` instead of `&prev_b, &prev_c`,
  so it ends at 5 and not at the Fibonacci number 55.
- **Example 2** does not enable the selector on row 0 (that line is commented out in `assign_first_row`),
  so nothing forces row 2 to be `a + b`. A dishonest prover can pick row 2 freely and create a valid proof
  for a wrong output, e.g. 1, 1 -> 999. Enabling the selector on row 0 fixes this.

`MockProver` does not notice either of these, because the honest witness satisfies all the constraints that are there.

# Other examples


for example3_decompose

cargo test --release --all-features print_decompose_1