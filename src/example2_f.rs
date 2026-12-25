use std::marker::PhantomData;

//use crate::utilities::is_zero::{IsZeroChip, IsZeroConfig};

use halo2_proofs::dev::MockProver;
use halo2_proofs::plonk::Error::Synthesis;
//use ff::{Field, PrimeField};
//use ff::{self, PrimeField}:PrimeField;
use halo2_proofs::{
    circuit::*,
    plonk::*,
    poly::Rotation,
    pasta::Fp
};
use halo2_proofs::arithmetic::Field;

use crate::utilities::is_zero::IsZeroConfig;
use crate::utilities::is_zero::IsZeroChip;


#[derive(Debug, Clone)]
struct AFConfig<F: Field> {
    selector: Selector,
    advice: [Column<Advice>; 3], // a, b c
    a_equals_b: IsZeroConfig<F>,
    output: Column<Advice>,
}

#[derive(Debug, Clone)]
struct AFChip<F: Field> {
    config: AFConfig<F>,
    _marker: PhantomData<F>,
}

impl<F: Field> AFChip<F> {

    pub fn create_a_af_config_construct(config: AFConfig<F>) -> Self {
        Self {
             config: config,
             _marker: PhantomData,
            //config, 
        }
    }

    pub fn configure_af(
        meta: &mut ConstraintSystem<F>,
        selector: Selector,
        a: Column<Advice>,
        b: Column<Advice>,
        c: Column<Advice>,
        output: Column<Advice>,
    ) -> AFConfig<F> {

        // in this config, we config another chip; the IsZeroChip. 
        let is_zero_advice_column = meta.advice_column();

        
        let a_equals_b = IsZeroChip::configure_this_zerochip(
            meta,
             |kapa:&mut VirtualCells<'_, F>| kapa.query_selector(selector), // a function that 
                |kapa2| {
                kapa2.query_advice(a, Rotation::cur()) - kapa2.query_advice(b, Rotation::cur())
            },
            is_zero_advice_column,
        );

        

        // now using this chip config to constrain that we perform the f function

        meta.create_gate("f(a,b,c) = (if a=b): {c} (else): {a-b}", 
            |kapa| {
                // we are again querying advices and selectors and putting them in relation to each other

                let ai = kapa.query_advice(a, Rotation::cur());
                let bi = kapa.query_advice(a, Rotation::cur());
                let ci = kapa.query_advice(a, Rotation::cur());
                let si = kapa.query_selector(selector);
                let outputi = kapa.query_advice(output, Rotation::cur());

                // if a=b:
                //     si * aqb * (out-ci)  =  si * (out-ci)   =  out - ci   = 0 iff. out=ci   CHECK (iff.)
                //     si * ( 1 - aqb) * (out- (ai-bi))  = (1-1) (out- (ai-bi)) = 0            CHECK (always)
                // if a!= b:
                //     si * 0 * (out-ci)  =  0                                               CHECK (always)
                //     si * ( 1 - aqb) * (out- (ai-bi)) = (1-0) * (out - (ai-bi)) = out - (ai-bi) = 0 if out == ai-bi CHECK (iff.)

                // we'd pass(=in rust: move) this multiple times in different locations. apparently instead of dealing with this with references we just clone it??
                vec![
                    si.clone() * (a_equals_b.expr() * (outputi.clone()-ci.clone())),
                    si.clone() * (Expression::Constant(F::ONE) - a_equals_b.expr()) * (outputi.clone() - (ai.clone()-bi.clone())),
                ]
            }
        );

        AFConfig { selector: selector, 
            advice: [a,b,c], 
            a_equals_b: a_equals_b, 
            output:output, 
        }
    }

    pub fn assign_the_afchip(
        &self,
        mut layouter: impl Layouter<F>, 
        aval: F,
        bval: F,
        cval: F,
    ) -> Result<AssignedCell<F, F>, Error>  {

        // so in the "self"config we already have an "expression"

        let is_zero_chip = IsZeroChip::construct(self.config.a_equals_b.clone());

        layouter.assign_region(
            || "f(a, b, c) = if a == b {c} else {a - b}",
            |mut region| {
                self.config.selector.enable(&mut region, 0)?;

                region.assign_advice(
                    || "a",
                    self.config.advice[0],
                    0,
                    || Value::known(aval)
                )?;

                region.assign_advice(
                    || "b",
                    self.config.advice[1],
                    0,
                    || Value::known(bval)
                )?;

                region.assign_advice(
                    || "c",
                    self.config.advice[2],
                    0,
                    || Value::known(cval)
                )?;
                
                // in plaintext, calc out
                let out = if aval == bval { cval } else { aval - bval };
                let outcell = region.assign_advice(
                    || "cout", 
                    self.config.output,
                    0, 
                    || Value::known(out));

                // is_zero_chip has already been constrained. Now we assign it with a value determined above
                is_zero_chip.assign(&mut region, 0, Value::known(aval - bval))?;
                
                // per default (because it is convenient) we output the out cell
                outcell
                
            },
        )
    }

}


#[derive(Default)]
struct MyAFCircuit<F> {
    a: F,
    b: F,
    c: F,
}


impl<F: Field> Circuit<F> for MyAFCircuit<F> {
    type Config = AFConfig<F>;

    type FloorPlanner = SimpleFloorPlanner;

    fn without_witnesses(&self) -> Self {
        Self::default()
    }

    // initializes the columns and defines the CSP: 
    //      The constraints in &mut ConstraintSystem are set such that we check row-wise and    wire-constraints
    fn configure(meta: &mut ConstraintSystem<F>) -> Self::Config {

        let selector = meta.selector();
        let a = meta.advice_column();
        let b = meta.advice_column();
        let c = meta.advice_column();
        let output = meta.advice_column();


        let configofafchip = AFChip::configure_af(
            meta, 
            selector,
            a,
            b,
            c,
            output,
        );

        configofafchip
    }

    fn synthesize(&self, config: Self::Config, layouter: impl Layouter<F>) -> Result<(), Error> {
        
        let chip: AFChip<F> = AFChip::create_a_af_config_construct(config);
        chip.assign_the_afchip(layouter, self.a, self.b, self.c)?;

        Ok(())
        

    }
}


pub fn main() {

    let circuit = MyAFCircuit {
        a: Fp::from(10),
        b: Fp::from(12),
        c: Fp::from(15),
    };

    let prover = MockProver::run(4, &circuit, vec![]).unwrap();
    prover.assert_satisfied();

}

