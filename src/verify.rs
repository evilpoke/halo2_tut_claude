// Reads the proof files written by src/prove.rs and verifies them.
//
//      cargo run --release --bin verify

use std::fs;

use fibonaccidemo::{example1, example2};
use halo2_proofs::{
    pasta::{EqAffine, Fp},
    plonk::{keygen_vk, verify_proof, Circuit, SingleVerifier},
    poly::commitment::Params,
    transcript::{Blake2bRead, Challenge255},
};

// Has to be the same k as in prove.rs
const K: u32 = 4;


// public_input is the statement we want to have proven. It is chosen here by the verifier
// and deliberately not read from the file of the prover.
fn verify<C: Circuit<Fp>>(circuit: C, public_input: &[Fp], path: &str) -> bool {

    let proof = fs::read(path)
        .unwrap_or_else(|e| panic!("could not read {path} ({e}), run the prove script first"));

    // This version of halo2 cannot write the verifying key to a file,
    // so we derive it again from the circuit. No witness is needed for that.
    let params: Params<EqAffine> = Params::new(K);
    let vk = keygen_vk(&params, &circuit).expect("keygen_vk failed");

    let strategy = SingleVerifier::new(&params);
    let mut transcript = Blake2bRead::<_, _, Challenge255<_>>::init(&proof[..]);

    match verify_proof(&params, &vk, strategy, &[&[public_input]], &mut transcript) {
        Ok(()) => {
            println!("{path}: valid");
            true
        }
        Err(e) => {
            println!("{path}: INVALID ({e:?})");
            false
        }
    }
}


fn main() {
    let a = Fp::from(1);
    let b = Fp::from(1);
    let out = Fp::from(55);

    // MyCircuit::default() is the circuit without a witness (a and b are None)
    let ok1 = verify(example1::MyCircuit::default(), &[], "example1.proof");
    let ok2 = verify(example2::MyCircuit::default(), &[a, b, out], "example2.proof");

    if !(ok1 && ok2) {
        std::process::exit(1);
    }
}
