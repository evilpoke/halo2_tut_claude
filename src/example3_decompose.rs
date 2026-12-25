use crate::utilities::range_check::{};


use core::num;
use std::marker::PhantomData;
use std::mem::take;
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
use halo2curves::ff::{PrimeField, PrimeFieldBits};



/// This gadget range-constrains an element witnessed in the circuit to be N bits.
///
/// Internally, this gadget uses the `range_check` helper, which provides a K-bit
/// lookup table.  TODO: Where is the K bit table used??
///
/// Given an element `value`, we use a running sum to break it into K-bit chunks.
/// Assume for now that N | K, and define C = N / K.
///
///     value = [b_0, b_1, ..., b_{N-1}]   (little-endian)
///           = c_0 + 2^K * c_1  + 2^{2K} * c_2 + ... + 2^{(C-1)K} * c_{C-1}
///
/// Initialise the running sum at
///                                 value = z_0.
///
/// Consequent terms of the running sum are z_{i+1} = (z_i - c_i) * 2^{-K}:
///
///                           z_1 = (z_0 - c_0) * 2^{-K}    repeatedly removing K lowest bits chunk and then shift
///                           z_2 = (z_1 - c_1) * 2^{-K}
///                              ...
///                       z_{C-1} = c_{C-1}
///                           z_C = (z_{C-1} - c_{C-1}) * 2^{-K}
///                               = 0
///
/// One configuration for this gadget could look like:
///
///     | running_sum |  q_decompose  |  table_value  |
///     -----------------------------------------------
///     |     z_0     |       1       |       0       | 
///     |     z_1     |       1       |       1       | (100-5) * 2^-3 = 11.87...
///     |     ...     |      ...      |      ...      |
///     |   z_{C-1}   |       1       |      ...      |
///     |     z_C     |       0       |      ...      |
///
/// Stretch task: use the tagged lookup table to constrain arbitrary bitlengths
/// (even non-multiples of K)



#[derive(Debug, Clone)]
struct DecomposeConfig<F: Field, const LOOKUP_RANGE: usize> {
    running_sum: Column<Advice>,

    // TODO: ?? "A selector to constrain the running sum by looking up the K-bit chunks"
    q_decompose: Selector,

    // TODO: why just K bit ? 
    table: RangeTableConfig<F, LOOKUP_RANGE>,  // this will simply load all the values from 0 to =LOOKUP_RANGE-1

    _marker: PhantomData<F>,

}


#[derive(Debug, Clone)]
struct DCOMRangeCheckChip<F: Field>{
    config: DecomposeConfig<F>,
    _marker: PhantomData<F>, // we don't need it actually but eh
}



impl<F: Field + From<u64> , const LOOKUP_RANGE: usize> DCOMRangeCheckChip<F, LOOKUP_RANGE> {

    pub fn construct(config: DecomposeConfig<F, LOOKUP_RANGE>) -> Self {
        Self {
            config: config,
            _marker: PhantomData,
        }
    }


    fn configure(
        meta: &mut ConstraintSystem<F>,
    ) -> SimpleRangeCheckConfig<F>         
    {
        
        // We will generate all the columns here

        let running_sum = meta.advice_column();
        let q_decompose = meta.complex_selector(); 
        // any selector that participates in the lookup should be a complex selector because we do not want it to be optimized selector combination optimisation => ensures that it always stays binary

        let table = RangeTableChip::configure(meta);

        // fixed column for z_C = 0
        let constant = meta.fixed_column(); // a "selector" is a binary fixed column, but a fixed column can hold any value. Just as with the selector, it is baked in at keygen
        meta.enable_constant(constant); // Will free up a spot 
        //meta.enable_equality(constant);   // << is already done in the step above  
        meta.enable_equality(running_sum);

        meta.lookup(
            |kappa | {
                // for all i it needs to hold that z_i * 2^K = z_i-1 - c_i-1
                //                                 c_i-1 = z_i-1 - z_i * 2^K 
                //                                       ^^-___ we need to derive this value
                // ==  constraining that chunk to be within k bits
                //
                // Note that the "for all i" here is over 0..C because we have C chunks
                //
                // derive the chunk c_i-1 = z_i-1 - z_i * 2^K from witnessed z_i , z_i+1

                let zi = kappa.query_advice(running_sum, Rotation::cur());
                let zip1 = kappa.query_advice(running_sum, Rotation::next());
                let q_decompose = kappa.query_selector(q_decompose);
                
                let lookup_num_bits = log2_ceil(LOOKUP_RANGE as u64);  // number of bits = K

                let chunk = zi - zip1 * F::from(1u64<<lookup_num_bits);
                
                // we would be done now, but we now need to again wrap it
                let not_q_decompose = Expression::Constant(F::ONE) - q_decompose.clone();
                let default_chunk =  Expression::Constant(F::ZERO) ;
                let wrapped_chunk = q_decompose*chunk + not_q_decompose * default_chunk;

                // we are searching for chunk (whether it is contained in the lookup. If it is, then alpha is good(?)
                vec![
                    (wrapped_chunk, table.value)
                ]
            }
        )
    }


    fn assign_master(
        &self, 
        mut layouter: impl Layouter<F>, 
        value: AssignedCell<Assigned<F>,F>,  // This is the standard return value of an assign functioncall? 
        num_bits: usize, // = N bits. This is the claim. WE CLAIM THAT value IS IN THAT RANGE!
    ) -> Result<AssignedCell<F, F>, Error> {
        // we assume there that we have witnessed this value somewhere else. So it is returned by another assign. 
        // We now check that this is within some range

        // 0. Copy the witnessed 'value'. It is now permutation-check-wise set to an equivalence
        // 1. Compute the running sum (z0 ,z1, ...) 
        // 2. Assign to the column
        // 3. set the selector to 1
        // 4. apparently a constrain HERE. so z_C needs to be 0


        // also in the synthesis phase apparently we can constrain things:
        // examples: 
        //  copy_advice(...)
        //  layouter.constrain_instance(cell.cell(), self.config.instance, row)
        // TODO: why? how does this fit in the picture where the configure() method actually does the constraining.
        //      i was under the impression, that assign does stuff where we allocate our plaintext computation to the advice columns and then have the prover prove that it holds the constraints

        // LOOKUP_RANGE = TODO: i think this is K
        let lookup_num_bits = log2_ceil(LOOKUP_RANGE as u64); // 

        layouter.assign_region(
            || "decompose", 
            |mut region| {

                // 0
                let mut offset = 0;
                // we write into the running_sum column
                let z0:AssignedCell<Assigned<F>, F> = value.copy_advice(
                    || "copy for init", 
                    &mut region, 
                    self.config.running_sum,  // destination column
                    offset)?; // will return the resulting destination cell
                offset += 1;
                // 1
                let running_sum = value.value().map(|&x| compute_running_sum(x, num_bits, lookup_num_bits));
                let running_sum_final = running_sum.transpose_vec(num_bits / lookup_num_bits);  
                //    note that                         num_bits/ lookup_num_bits  = C      
                
                // 2
                let mut catching_last_z = z0;
                for zi in running_sum_final.into_iter(){
                    // assigning C chunks, (TODO: each having K bits?!?!)
                    catching_last_z = region.assign_advice(||"assinging", self.config.running_sum, offset, || zi)?;
                    offset += 1;
                }

                // 3 
                for row in (0..(num_bits/ lookup_num_bits)) {
                    // for every chunk
                    self.config.q_decompose.enable(&mut region, row)?;    
                }

                // 4
                region.constrain_constant(catching_last_z, Expression::Constant(F::ZERO));
                //^^^ the above assumes that the circuit has a fixed column available where we can witness the "constant"
                // Returns an error if the cell is in a column where equality has not been enabled




            })


    } 




}


// compute z_1 ,...z_C from z_0
// written in plaintext
fn compute_running_sum<F: Field + PrimeFieldBits>(
        value: Assigned<F>,
        num_bits: usize,
        lookup_num_bits: usize
    ) -> Vec<Assigned<F>> {

        // convert to little endian
        let value: Vec<_> = value.evaluate()
                                            .to_le_bits()
                                            .iter()
                                            .by_vals()
                                            .take(num_bits)
                                            .collect();
        
        let mut z = value;
        let mut running_sum = vec![];
        for chunk in value.chunks(lookup_num_bits) {
            // chunk = c_i
            let chunk = Assigned::from(F::from(lebs2ip(chunk)));

            z = (z-chunk) * Assigned::from(F::from(1u64 << lookup_num_bits)).invert();
            running_sum.push(z);
        }

        running_sum

    }

impl<F: Field + From<u64> , const LOOKUP_RANGE: usize> DecomposeConfig<F, LOOKUP_RANGE> {


    fn construct(config: DecomposeConfig<F,LOOKUP_RANGE>) -> Self {
        Self {
            config: config,
            _marker: PhantomData,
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
    // TODO: adjust above code to fit the below test

    let k = 9;
    const NUM_BITS: usize = 8;
    const RANGE: usize = 256; // 8-bit value

    // Random u64 value
    let value: u64 = rand::random();
    let value = Value::known(Assigned::from(Fp::from(value)));

    let circuit = MyCircuit::<Fp, NUM_BITS, RANGE> {
        value,
        num_bits: 64,  // TODO: check that: this value 64 must be divisible by NUM_BITS! 
    };

    let prover = MockProver::run(k, &circuit, vec![]).unwrap();
    prover.assert_satisfied();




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