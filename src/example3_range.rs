use crate::utilities::range_check::{};


use std::marker::PhantomData;
use std::ptr::addr_of;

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
struct SimpleRangeCheckConfig<F: Field> {
    value: Column<Advice>, // to be checked
    q_range_check: Selector,
    _marker: PhantomData<F>,
}


impl<F: Field> SimpleRangeCheckConfig<F> {

    
    
}

#[derive(Debug, Clone)]
struct SimpleRangeCheckChip<F: Field>{
    config: SimpleRangeCheckConfig<F>,
    _marker: PhantomData<F>, // we don't need it actually but eh
}

impl<F: Field + From<u64>> SimpleRangeCheckChip<F> {

    fn construct(config: SimpleRangeCheckConfig<F>) -> Self {
        Self {
            config: config,
            _marker: PhantomData,
        }
    }

    fn configure(
        meta: &mut ConstraintSystem<F>,
        advices: [Column<Advice>; 1],
        selector: Selector,
    ) -> SimpleRangeCheckConfig<F>     
    //where halo2_proofs::plonk::Expression<F>: halo2_proofs::plonk::Expression<halo2_proofs::pasta::Fp>>
    
    {
        
        // no additional columns needed

        meta.create_gate("simple range check", |kappa| {

            let q = kappa.query_selector(selector);
            
            let value = kappa.query_advice(advices[0], Rotation::cur());

            // building a set of constraints:
            
            let megaexpr = (1..5).fold(value.clone(), |acc: Expression<F>,nextx:i32 | {
                acc * (Expression::Constant(F::from(nextx as u64)) - value.clone())
            });

            /*/
            let range_check = |range: usize, value: Expression<F>| {
                assert!(range > 0);
                (1..range).fold(value.clone(), |expr, i| {
                    expr * (Expression::Constant(F::from(i as u64)) - value.clone())
                })
            }; */

            //Constraints::with_selector(q, [("range check", range_check(RANGE, value))])  << more complex!! ffs
            
            // alternative:
            //Constraints::with_selector(selector, constraints)
            
            vec![megaexpr*q]
        });

        SimpleRangeCheckConfig { 
            value: advices[0], 
            q_range_check: selector, 
            _marker: PhantomData 
        }

    }
    

    fn assign_a_ranger(&self, mut layouter: impl Layouter<F>, a: F) -> Result<AssignedCell<F, F>, Error> {
        // again, returning a cell for convenience
        
        layouter.assign_region(
            || "assign a value", 
            |mut region| {
                let offset = 0;

                self.config.q_range_check.enable(&mut region, offset)?;

                region.assign_advice(
                    || "value for range", 
                    self.config.value, 
                    offset, 
                    ||Value::known(a))
            }
        )
    }

}



// IMPORTANT: derive default should only be used if your circuit consists only of witness values. But if the circuit also consists of structure information (like in example3_decompose) it contains some structural information. It needs to be know even when we generate without_witness (however only matters for the more modern V1 floorplanner)

#[derive(Default)]
struct MySimpleRangeCircuit<F>{   // the circuit is mathematically uniquely defined by a and b
    pub value: F,  //Value<Assigned<F>>, 
}

impl<F:Field + From<u64>> Circuit<F> for MySimpleRangeCircuit<F> {
    type Config = SimpleRangeCheckConfig<F>;

    type FloorPlanner = SimpleFloorPlanner;

    fn without_witnesses(&self) -> Self {
        Self::default()
    }

    fn configure(meta: &mut ConstraintSystem<F>) -> Self::Config {
        let singletestvaluecolumn = meta.advice_column();
        let selector = meta.selector();

        SimpleRangeCheckChip::configure(meta, [singletestvaluecolumn], selector)

    }

    fn synthesize(&self, config: Self::Config, layouter: impl Layouter<F>) -> Result<(), Error> {
        
        let chip = SimpleRangeCheckChip::construct(config);
        chip.assign_a_ranger(layouter, self.value);

        Ok(())



    }
} 


pub fn main(){

    let k = 4;  // these are the rows   
    let circ: MySimpleRangeCircuit<Fp> = MySimpleRangeCircuit {
        value: Fp::from(3)
    };
    
    let prover = MockProver::run(k, &circ, vec![]).unwrap();
    
}

#[cfg(test)]
mod tests {

    #[cfg(feature = "dev-graph")]
    #[test]
    fn testt() {

        use plotters::prelude::*;

        let root = BitMapBackend::new("range-check-1-layout.png", (1024, 3096)).into_drawing_area();
        root.fill(&WHITE).unwrap();
        let root = root
            .titled("Range Check 1 Layout", ("sans-serif", 60))
            .unwrap();

        let circuit = MySimpleRangeCircuit::<Fp, 8> {
            value: Value::unknown(),
        };
        halo2_proofs::dev::CircuitLayout::default()
            .render(3, &circuit, &root)
            .unwrap();

    }
}

/*

k = 9 to account for blinding row

lookup: you can look up arbitrary expressions, so also 
    vec![
         (q_lookup * value.square() , table.value)
        ]


 */