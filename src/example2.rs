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


// Defines the configuration of all the columns, and all of the column definitions
// Will be incrementally populated and passed around
#[derive(Debug, Clone)]
pub struct FibonacciConfig{
    pub advice: Column<Advice>,
    pub instance: Column<Instance>,  // now just using one column. this one column
    pub selector: Selector,
}

#[derive(Debug, Clone)]
struct FibonacciChip<F: Field> {
    config: FibonacciConfig,
    _marker: PhantomData<F>

    // In rust, when you have a struct that is generic over a type parameter (here F),
    // but the type parameter is not referenced in a field of the struct,
    // you have to use PhantomData to virtually reference the type parameter,
    // so that the compiler can track it.  Otherwise it would give an error. - Jason
    // This is the result of using unsafe rust. I think i can ignore the _marker

}

// helper struct
#[derive(Debug, Clone)]
struct ACell<F: Field>(AssignedCell<F,F>);  // < only has one


impl<F: Field> FibonacciChip<F> {
    
    // just the default constructor
    fn create_a_fibconfig(config: FibonacciConfig) -> Self {
        Self {
            config: config,
            _marker: PhantomData,
        }
    }


    // this configure method for this chip will by convention do:
    // 
    // CREATE THE GATE on all rows (this means that within a gate, we query the advice and selector and put then in relation to each other) 
    // 
    fn configure_our_fibo_chip(
        meta: &mut ConstraintSystem<F>, 
        advice: Column<Advice>, 
        instance: Column<Instance>, // again, it can be shared among different columns/(chips?)
        selector: Selector

    ) -> FibonacciConfig {
        
        
        let col_a = advice;

        // enable_equality has some cost, so we only want to define it on rows where we need copy constraints
        meta.enable_equality(col_a);
        meta.enable_equality(instance); // we need to check equality, such that we can prove that the output 

        // gate. this will be applied over all rows?
        meta.create_gate("add", |meta| {
            //
            // col_a |  selector
            //   a   |     s
            //   b   |
            //   c   |
            
            let s = meta.query_selector(selector);  // selectors are always selected by default at Rotation::cur()
            let a = meta.query_advice(col_a, Rotation::cur());
            let b = meta.query_advice(col_a, Rotation::next());
            let c = meta.query_advice(col_a, Rotation(2));

            vec![s * (a + b - c)]
        });

        FibonacciConfig { 
            advice: col_a,
            instance, 
            selector, 
        }


    }


    // this creates a region
    // the region created here is filled
    fn assign_first_row(&self, 
        mut layouter: impl Layouter<F>, 
        nrows: usize,
    ) -> Result<AssignedCell<F, F>, Error> 
    {
        
        layouter.assign_region( 
            || "entire table",

            // we fill a region here with plaintext values
            // this filling happens with assign_advice

            |mut region| {
                
                self.config.selector.enable(&mut region, 1)?;  // we enable at selector from the start
                //self.config.selector.enable(&mut region, 0)?;
                
                //let mut aval = a.map_or(Value::unknown(), Value::known);
                //let mut bval = b.map_or(Value::unknown(), Value::known);
                //let cval = c.map_or(Value::unknown(), Value::known);

                let mut a_cell = region.assign_advice_from_instance(  // includes a copy constraint from the instance column
                    || "1",
                    self.config.instance,   //SRC:  col , row
                    0,
                    self.config.advice,     //TARGET: col , row
                    0
                )?;
                
                let mut b_cell = region.assign_advice_from_instance(  // includes a copy constraint from the instance column
                    || "1",
                    self.config.instance,    //SRC:  col , row
                    1,
                    self.config.advice,      //TARGET: col , row
                    1                       
                )?;
                
                //let mut prev_a = a_cell;
                //let mut prev_b = b_cell;

                for row in 2..nrows {

                    if row < nrows - 2 {
                        self.config.selector.enable(&mut region, row)?;
                    }

                    let cval = a_cell.value().and_then(|a| {
                        b_cell.value().map(|b| *a + *b)
                    });
                    

                    let c_cell = region.assign_advice(
                        || "advice",
                        self.config.advice, 
                        row, 
                        || cval)?;
                    
                    a_cell = b_cell;
                    b_cell = c_cell;
                }


            
            Ok(b_cell)
            })
    }


    fn notanassign_make_public(&self, mut layouter: impl Layouter<F>, cell: &AssignedCell<F,F>, row:usize)
    -> Result<(), Error>{
        
        layouter.constrain_instance(cell.cell(), self.config.instance, row)
        
    }


}


#[derive(Default)]
pub struct MyCircuit<F>{   // the circuit is mathematically uniquely defined by a and b
    pub a: Option<F>, 
    pub b: Option<F>,
}

/*
For reasons of abstraction we do


    |----------------
    |  MyCircuit    |---->   | FibonacciChip|
    |---------------|

    And not:

        MyCircuit = FibonacciChip

*/

impl<F: Field> Circuit<F> for MyCircuit<F>{
    type Config = FibonacciConfig;
    type FloorPlanner = SimpleFloorPlanner;

    // Circuit without witnesses, called only during key generation
    // TODO: not entirely clear what happens under the hood
    fn without_witnesses(&self) -> Self {
        Self::default()
    }
    
    // initializes the columns and defines the CSP: 
    //      The constraints in &mut ConstraintSystem are set such that we check row-wise and wire-constraints

    // - called once during key gen
    // - is supposed to return the Config which includes the config of all chips
    fn configure(meta: &mut ConstraintSystem<F>) -> Self::Config {

        
        // be able to reuse the columns  ?!?!
        let col_a = meta.advice_column();
        //let col_b = meta.advice_column();
        //let col_c = meta.advice_column();
        let selector = meta.selector();  // we initialize a selector column here
        let instance = meta.instance_column();
        
        
        // just the config of the only chip
        FibonacciChip::configure_our_fibo_chip(meta, col_a, instance, selector)    
    }

    // makes the actual circuit
    // 

    fn synthesize(&self, config: Self::Config, mut layouter: impl Layouter<F>) -> Result<(), Error> {
        
        let chip = FibonacciChip::create_a_fibconfig(config);
        
        // this will assign the values in the columns:
        // for the first row:...
        let mut outputcell = chip.assign_first_row(
            layouter.namespace(|| "entire table"),
            10
        )?;

        chip.notanassign_make_public(layouter.namespace(|| "out"), &outputcell, 2)?;  // we still use the index=2 (so third row) for the expected output
        

        Ok(())



    }



}


mod tests {
    use super::*;

    #[cfg(feature = "dev-graph")]
    #[test]
    fn print(){
        let k = 4;
        let a = Fp::from(1);
        let b = Fp::from(1);
        let out = Fp::from(55); //expected 
        
        let circuit = MyCircuit {
            a: Some(a),
            b: Some(b),
        };

        let mut public_input = vec![a, b, out];

        // This prover is faster and 'fake', but is mostly a devtool for debugging
        let prover = MockProver::run(k, &circuit, vec![public_input.clone()]).unwrap();

        prover.assert_satisfied();

        //public_input[2] += Fp::one();
        //let prover = MockProver::run(k, &circuit, vec![public_input.clone()]).unwrap();

        use plotters::prelude::*;

        let root = BitMapBackend::new("fib-2—layout.png", (1024, 7680)).into_drawing_area();
        //root.fiti(&WHITE).unwrap();
        let root1 = root.titled("Fib 2 Layout", ("sans—serif", 60)).unwrap();
        let circuit: MyCircuit<Fp> = MyCircuit { a: None, b: None };
        halo2_proofs::dev::CircuitLayout::default()
            .render(4, &circuit, &root1)
            .unwrap(); 

        //prover.assert_satisfied();
        // test with with
        // cargo test --all-features -- --nocapture print


    }
}

fn main(){

    let k = 4;
        let a = Fp::from(1);
        let b = Fp::from(1);
        let out = Fp::from(55); //expected 
        
        let circuit = MyCircuit {
            a: Some(a),
            b: Some(b),
        };

        let mut public_input = vec![a, b, out];

        // This prover is faster and 'fake', but is mostly a devtool for debugging
        let prover = MockProver::run(k, &circuit, vec![public_input.clone()]).unwrap();
        
        prover.assert_satisfied();


}

