// Creates a real proof for example1 and example2 and writes each one to a file.
// The proofs are checked by the other script: src/verify.rs
//
//      cargo run --release --bin prove

use std::fs;

use fibonaccidemo::{example1, example2};
use halo2_proofs::{
    pasta::{EqAffine, Fp},
    plonk::{create_proof, keygen_pk, keygen_vk, Circuit},
    poly::commitment::Params,
    transcript::{Blake2bWrite, Challenge255},
};
use rand_core::OsRng;

// Same k as in the examples: the table has 2^k rows. verify.rs must use the same value.
const K: u32 = 4;


// public_input is the content of the (single) instance column
fn prove<C: Circuit<Fp>>(circuit: C, public_input: &[Fp], path: &str) {

    // 1. Public parameters. This is the IPA version of halo2, so there is no trusted setup:
    //    the verifier derives exactly the same params from k.
    let params: Params<EqAffine> = Params::new(K);

    // 2. Keys. They only depend on the shape of the circuit, not on the witness.
    let vk = keygen_vk(&params, &circuit).expect("keygen_vk failed");
    let pk = keygen_pk(&params, vk, &circuit).expect("keygen_pk failed");

    // 3. The proof. The transcript collects the proof bytes (and does Fiat-Shamir with Blake2b).
    //    instances is indexed as [circuit][instance column][row]
    let mut transcript = Blake2bWrite::<_, _, Challenge255<_>>::init(vec![]);
    create_proof(&params, &pk, &[circuit], &[&[public_input]], OsRng, &mut transcript)
        .expect("create_proof failed");
    let proof = transcript.finalize();

    // 4. Write it to disk
    fs::write(path, &proof).expect("could not write the proof file");
    println!("{path}: wrote {} bytes", proof.len());
}


fn main() {
    let a = Fp::from(1);
    let b = Fp::from(1);
    let out = Fp::from(55);

    // example1 declares an instance column but never uses it, so that column is empty
    let circuit = example1::MyCircuit { a: Some(a), b: Some(b) };
    prove(circuit, &[], "example1.proof");

    // example2 reads a and b from the instance column, and exposes the output there
    let circuit = example2::MyCircuit { a: Some(a), b: Some(b) };
    prove(circuit, &[a, b, out], "example2.proof");
}
