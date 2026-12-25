use crate::utilities::range_check::{};


use core::num;
use std::marker::PhantomData;
use std::ptr::addr_of;

use fibonaccidemo::utilities::table2::{RangeTableChip, RangeTableConfig};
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
use halo2curves::ff::PrimeField;

// WE ARE CHECKING IF A CERTAIN VALUE WITNESSED IN WITHIN A RANGE
// we do this simply by (x-1)(x-2)...

#[derive(Debug, Clone)]
struct LUWrapperRangeCheckConfig<F: Field, const LOOKUP_RANGE:usize, const RANGE: usize> {
    //
    value: Column<Advice>, // to be checked

    // selectors enabling the two available rangechecks
    q_range_check: Selector,
    q_lookup: Selector, 

    // tag column apparently stored here
    numbits: Column<Advice>,
    
    // table holding all the raw potential values + resp. numbit values 
    table: RangeTableConfig<F , LOOKUP_RANGE>,
    _marker: PhantomData<F>,
}

struct LUWrapperRangeCheckChip<F: Field, const LOOKUP_RANGE: usize, const RANGE: usize> {
    config: LUWrapperRangeCheckConfig<F,LOOKUP_RANGE, RANGE>,
    _marker: PhantomData<F>,
}


impl<F: Field + From<u64>, const LOOKUP_RANGE:usize, const RANGE: usize> LUWrapperRangeCheckChip<F, LOOKUP_RANGE, RANGE> {

    pub fn construct(config: LUWrapperRangeCheckConfig<F, LOOKUP_RANGE, RANGE>) -> LUWrapperRangeCheckChip<F, LOOKUP_RANGE, RANGE> {
        Self {
            config: config,
            _marker: PhantomData,
        }

    }

    pub fn configure(
        meta: &mut ConstraintSystem<F>, 
        value: Column<Advice>,
        numbits: Column<Advice>,
    ) -> LUWrapperRangeCheckConfig<F,LOOKUP_RANGE, RANGE> {

        let q_range_check = meta.selector();
        let q_lookup = meta.complex_selector(); // Allocate a new complex selector that can appear anywhere within expressions. Is not drastically optimized by halo2 because it is a complex selector. Here, a selector term might then end up being non-binary (because other expressions and selectors are then build by it) and we want to prevent that it is non-binary, hence complex_selector(). 
        let table = RangeTableChip::configure(meta);
        
        meta.create_gate("brute force range check", |kappa| {
            let q = kappa.query_selector(q_range_check);
            let value = kappa.query_advice(value, Rotation::cur());

            let range_check = |range: usize, value: Expression<F>| {
                assert!(range > 0);
                (1..range).fold(value.clone(), |acc, i| {
                    acc * (Expression::Constant(F::from(i as u64)) - value.clone())
                })
            };

            let bruteforce_expr = range_check(RANGE, value);
            Constraints::with_selector(q, [("brute force range", bruteforce_expr)] )
        });

        // lookup
        meta.lookup( |kappa| {

                let q_lookup = kappa.query_selector(q_lookup);
                let numbits = kappa.query_advice(numbits, Rotation::cur());
                let value =  kappa.query_advice(value, Rotation::cur());
                

                // we look up both the value and numbits. These have to be both correct (in parallel) 
                // This allows us to do a check with more granularity instead of just a "blanket"

                /*vec![ (q_lookup.clone() * value.clone()  , table.value)  , 
                      (q_lookup.clone() * numbits.clone(), table.numbits )
                ]*/

                // but when q_lookup = 0, then we lookup (0,0) but this entry does not exist. 
                //
                // TODO: Why not just also include 0,0 in the lookup? Having 0 bit is quite illogical, so 
                //       i assume that we now just want to practice a conditional access to this LUT
                //
                // so when we have q_lookup = 0, we need a default. We trust that this default is loaded.
                // default now shall be (1,0) ; however it is arbitrary
                
                // For that we need an inverted q_lookup
                let not_qlookup = Expression::Constant(F::ONE)  - q_lookup;
                let fallback_numbit = Expression::Constant(F::ONE);
                let fallback_value = Expression::Constant(F::ZERO); 

                // we now simply wrap the terms q_lookup.clone() * numbits.clone() and q_lookup.clone() * value.clone()
                let qlookupvalue_wrapped = q_lookup.clone() * value.clone() + not_qlookup.clone() * fallback_value.clone();
                let qlookupnumbit_wrapped = q_lookup.clone() * numbits.clone() + not_qlookup.clone() * fallback_numbit.clone();


                vec![ (qlookupvalue_wrapped.clone()  , table.value)  , 
                      (qlookupnumbit_wrapped.clone(), table.numbits )
                ]

            }
        );

        LUWrapperRangeCheckConfig {
            value: value,
            _marker: PhantomData,
            q_lookup: q_lookup,
            q_range_check: q_range_check,
            numbits: numbits,
            table: table,
        }

    }


   

    pub fn assign_lookup(
        &self, 
        mut layouter: impl Layouter<F>,
        value: Value<Assigned<F>>,
        numbits: Value<u8>,        // preprocessed number of bits of value
    ) -> Result< (AssignedCell<Assigned<F>, F> , AssignedCell<Assigned<F>, F>) , Error> {

        layouter.assign_region(
            || "using lookup range check",
            |mut region| {


                let offset = 0;
                self.config.q_lookup.enable(&mut region, offset);
                
                let numbits = numbits.map(|v| F::from(v as u64)); // performs an inner mapping (so the underlying value in Value<_> is transformed to Value<_'> )
                let numbit_cell = region.assign_advice(
                    || "value", 
                    self.config.numbits, 
                    offset, 
                    || numbits.into())?;
                
                let value_cell =  region.assign_advice(
                    || "input value",
                    self.config.value, 
                    offset, 
                    || value,
                )?;
                
                
                Ok( (numbit_cell, value_cell) )
            },
        )
    }
    
}


fn main() {

}