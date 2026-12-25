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
    pub advice: [Column<Advice>; 3],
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
    // - configure the passed in advice columns (because it will be reused; the columns are created outside)
    // - enable equalitiy
    // - create gates on it
    //
    fn configure_our_fibo_chip(
        meta: &mut ConstraintSystem<F>, 
        advice: [Column<Advice>; 3], 
        //instance: Column<Instance>, // again, it can be shared among different columns/(chips?)
        selector: Selector

    ) -> FibonacciConfig {
        
        let col_a = advice[0];
        let col_b = advice[1];
        let col_c = advice[2];
        
        // enable_equality has some cost, so we only want to define it on rows where we need copy constraints
        meta.enable_equality(col_a);
        meta.enable_equality(col_b);
        meta.enable_equality(col_c);
        //meta.enable_equality(instance); // we need to check equality, such that we can prove that the output 

        // gate. this will be applied over all rows
        meta.create_gate("add", |meta| {
            //
            // col_a | col_b | col_c | selector
            //   a      b        c       s
            //
            let s = meta.query_selector(selector);
            let a = meta.query_advice(col_a, Rotation::cur());
            let b = meta.query_advice(col_b, Rotation::cur());
            let c = meta.query_advice(col_c, Rotation::cur());
            vec![s * (a + b - c)]
        });

        FibonacciConfig { 
            advice: [col_a,col_b,col_c],
            //instance, 
            selector, 
        }


    }


    // this creates a region
    // the region created here is filled
    fn assign_first_row(&self, 
        mut layouter: impl Layouter<F>, 
        a: Option<F>, 
        b: Option<F>,
    ) -> Result<(AssignedCell<F, F>, AssignedCell<F, F>, AssignedCell<F, F>), Error> 
    {
        layouter.assign_region( 
            || "entire",

            // we fill a region here with plaintext values
            // this filling happens with assign_advice
            |mut region| {

                // TODO: remove this line?
                self.config.selector.enable(&mut region, 0)?;
                
                let aval = a.map_or(Value::unknown(), Value::known);
                let bval = b.map_or(Value::unknown(), Value::known);
                //let cval = c.map_or(Value::unknown(), Value::known);

                //let a_cell = region.assign_advice_from_instance(  // includes a copy constraint from the instance column
                //    || "1",
                //    self.config.instance,
                //    0,
                //    self.config.advice[0],
                //    0
                //)?;

                
                let a_cell = region.assign_advice(
                    || "a",
                    self.config.advice[0],
                    0,
                    || aval ,  //Value::known(b.ok_or(Error::Synthesis)) ,
                )?; //.map(ACell)?;
                
                
                let b_cell = region.assign_advice(
                    || "b",
                    self.config.advice[1],
                    0,
                    || bval ,
                )?;  //.map(|x:AssignedCell<Result<F, Error>, F>| ACell(x))?;
                
                // just plaintext addition
                let c_valu = a.and_then(|a| b.map(|b| a+b));
                let cvalval = c_valu.map_or(Value::unknown(), Value::known);

                let c_cell = region.assign_advice(
                    || "c",
                    self.config.advice[2],
                    0,
                    ||cvalval ,
                )?; //.map(|x| ACell(x))?;
            
            Ok((a_cell, b_cell, c_cell))
            })
    }

    fn assign_another_row(&self,  mut layouter: impl Layouter<F>,  prev_b: &AssignedCell<F, F>, prev_c: &AssignedCell<F,F>) -> Result<AssignedCell<F,F>, Error> {
        layouter.assign_region(|| "next row", 
        |mut region| {
            
            self.config.selector.enable(&mut region, 0)?;
            
            prev_b.copy_advice(
                ||"a", 
                &mut region, 
                self.config.advice[0], 
                0)?;

            prev_c.copy_advice(
                ||"b", 
                &mut region, 
                self.config.advice[1], 
                0)?;
             
            let cval = prev_b.value().and_then(|b|  prev_c.value().map(|c| *b + *c));
            //let cvalval = cval.map_or(Value::unknown(), Value::known);

            let c_cell = region.assign_advice(
                || "c", 
                self.config.advice[2], 
                0, 
                ||  cval,  //Value::known(cval.ok_or(Error::Synthesis)),
            )?;  //.map(|x| ACell(x))?;
            
            Ok(c_cell)
        }

        )
    }

    /*
    fn notanassign_make_public(&self, mut layouter: impl Layouter<F>, cell: &AssignedCell<F,F>, row:usize)  // TODO: was this the reason it fails if we add the instance column and don't properly set this up? What what exactly was missing there then
    -> Result<(), Error>{

        layouter.constrain_instance(cell.cell(), self.config.instance , row)
        
    } */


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
    // Is used in V1 during the first pass to "just find the shape" 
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
        let col_b = meta.advice_column();
        let col_c = meta.advice_column();
        let selector = meta.selector();  // we initialize a selector column here
        let instance = meta.instance_column();


        // just the config of the only chip
        FibonacciChip::configure_our_fibo_chip(meta, [col_a,col_b, col_c], selector)    
    }

    // makes the actual circuit
    // 

    fn synthesize(&self, config: Self::Config, mut layouter: impl Layouter<F>) -> Result<(), Error> {
        

        let chip = FibonacciChip::create_a_fibconfig(config);
        
        // this will assign the values in the columns:
        // for the first row:...
        let (prev_a,mut prev_b, mut prev_c) = chip.assign_first_row(
            layouter.namespace(|| "first row"),
            self.a,
            self.b,
        )?;


        // this is using a single column of the instance. 
        // This means that we use the row 0 and 1 for a and b input 
        // ... and 2 for claimed output  
        /*chip.notanassign_make_public(
            layouter.namespace(|| "private a"),
            &prev_a, 0)?;
        chip.notanassign_make_public(
            layouter.namespace(|| "private b"),
            &prev_b, 1)?;*/

        // .. and the following rows
        for _i in 3..10 {
            let ccell = chip.assign_another_row(
                layouter.namespace(||"next row"),
                &prev_a,
                &prev_b,
            )?;

            prev_b = prev_c;
            prev_c = ccell;
        }

        /*chip.notanassign_make_public(
                layouter.namespace(|| "out"), 
                &prev_c,
                2)?;
        */      

        Ok(())



    }


    
}


fn main(){
    // TODO: somehow messed this up somewhere
    let k = 4;
    let a = Fp::from(1);
    let b = Fp::from(1);
    let out = Fp::from(55); //expected 
     
    let circuit = MyCircuit {
        a: Some(a),
        b: Some(b),
    };

    //let mut public_input = vec![a, b, out];

    // This prover is faster and 'fake', but is mostly a devtool for debugging
    let prover = MockProver::run(k, &circuit, vec![vec![]]).unwrap();  // one (empty) instance column

    prover.assert_satisfied();

    //public_input[2] += Fp::one();
    //let prover = MockProver::run(k, &circuit, vec![public_input.clone()]).unwrap();

    //prover.assert_satisfied();


    
}


mod tests {
    use super::*;

    #[cfg(feature = "dev-graph")]
    #[test]
    fn print_01(){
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

        let root = BitMapBackend::new("fib-1—layout.png", (1024, 7680)).into_drawing_area();
        //root.fiti(&WHITE).unwrap();
        let root1 = root.titled("Fib 1 Layout", ("sans—serif", 60)).unwrap();
        let circuit: MyCircuit<Fp> = MyCircuit { a: None, b: None };
        halo2_proofs::dev::CircuitLayout::default()
            .render(4, &circuit, &root1)
            .unwrap(); 

        //prover.assert_satisfied();
        // test with with
        // cargo test --all-features -- --nocapture print


    }
}

