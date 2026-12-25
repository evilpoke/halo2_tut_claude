use crate::utilities::range_check::{};


use std::marker::PhantomData;
use std::ptr::addr_of;

use fibonaccidemo::utilities::table::{RangeTableChip, RangeTableConfig};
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
    q_range_check: Selector,
    q_lookup: Selector, 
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
    ) -> LUWrapperRangeCheckConfig<F,LOOKUP_RANGE, RANGE> {

        let q_range_check = meta.selector();
        let q_lookup = meta.complex_selector(); // Allocate a new complex selector that can appear anywhere within expressions. Is not drastically optimized by halo2 because it is a complex selector. Here, a selector term might then end up being non-binary (because other expressions and selectors are then build by it)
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

        // this is simply a CONTAINS check !! so we check if a value is just IN the "hardcoded" lookup 
        meta.lookup( |kappa| {
                // inside we can still do a selectoraccess
                let q_lookup = kappa.query_selector(q_lookup);
                let value =  kappa.query_advice(value, Rotation::cur());
                
                vec![ (q_lookup * value , table.value) ]  // TODO: understand what we do here!!
                //      ^^-__                 ^^ just the specialized LU column
                //           \__what we          we use
                //              are looking up 
            }
        );

        LUWrapperRangeCheckConfig {
            value: value,
            _marker: PhantomData,
            q_lookup: q_lookup,
            q_range_check: q_range_check,
            table: table,
        }

    }


    // assigning a value to [0,range]. This assigns this statement which is then proven/constrained with the config. This will prove that we have such a value that is constrainted. TODO: this can also hold as input just another more complicated expression
    pub fn master_assign_range(
        &self,
        mut layouter: impl Layouter<F>,
        value: Value<Assigned<F>>,
        range: usize,
    ) -> Result<AssignedCell<Assigned<F>, F>, Error> {

        if range < RANGE {

        }

        layouter.assign_region(
            || ""
            
            , assignment)

    }

    pub fn assign_simple(
        &self,
        mut layouter: impl Layouter<F>,
        value: Value<Assigned<F>>,
    ) -> Result<AssignedCell<Assigned<F>, F>, Error> {
        layouter.assign_region(
            || "using the brute force check",
            |mut region| {
                let offset = 0;
                self.config.q_range_check.enable(&mut region, offset);
                
                region.assign_advice(
                    || "value", 
                    self.config.value, 
                    offset, 
                    || {value})
            },
        )
    }

    pub fn assign_lookup(
        &self, 
        mut layouter: impl Layouter<F>,
        value: Value<Assigned<F>>,
    ) -> Result<AssignedCell<Assigned<F>, F>, Error> {

        layouter.assign_region(
            || "using lookup range check",
            |mut region| {
                let offset = 0;
                self.config.q_lookup.enable(&mut region, offset);
                
                region.assign_advice(
                    || "value", 
                    self.config.value, 
                    offset, 
                    || {value})
            },
        )
    }
    
}
