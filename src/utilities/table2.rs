use std::marker::PhantomData;

use halo2_proofs::{
    circuit::{Layouter, Table, Value, layouter},
    plonk::{ConstraintSystem, Error, TableColumn},
};
use halo2_proofs::arithmetic::Field;


use crate::utilities::table2;


// A lookup table which contains all values up to RANGE excluding
// This table furthermore uses tags. Each row is tagged by an index 'k' 
// with 'k' being the number of bits of the respective element in the value column


/// The lookup table is tagged by `num_bits` to give a strict range check.
///
///        value     |   q_lookup  |  table_num_bits  |  table_value  |
///       -------------------------------------------------------------
///          v_0     |      0      |        1         |       0       |
///          v_1     |      1      |        1         |       1       |
///          ...     |     ...     |        2         |       2       |
///          ...     |     ...     |        2         |       3       |
///          ...     |     ...     |        3         |       4       |
///
/// We use a K-bit lookup table, that is tagged 1..=K, where the tag `i` marks an `i`-bit value.
///
/// 
/// In this table2 chip, we just have the lookup part
/// 
/// 

#[derive(Debug, Clone)]
pub struct RangeTableConfig<F: Field, const NUM_BITS: usize, const RANGE: usize> {
    pub value: TableColumn, //all the raw values 
    pub numbits : TableColumn,
    pub _marker: PhantomData<F>,
}

pub struct RangeTableChip<F: Field, const NUM_BITS: usize, const RANGE: usize> {
    pub config: RangeTableConfig<F, NUM_BITS, RANGE>,
    pub _marker: PhantomData<F>,

}

impl<F: Field + From<u64>, const NUM_BITS: usize, const RANGE: usize> RangeTableChip<F, NUM_BITS, RANGE> {

    pub fn construct(config: RangeTableConfig<F, NUM_BITS, RANGE>) -> Self {

        Self { 
            config: config,
            _marker: PhantomData,
        }

    }

    pub fn configure(meta: &mut ConstraintSystem<F>) -> RangeTableConfig<F, NUM_BITS, RANGE> {
        
        // create additional column
        let value = meta.lookup_table_column();
        let numbits = meta.lookup_table_column();

        RangeTableConfig { 
            value: value, 
            numbits: numbits,
            _marker: PhantomData 
        }
    }   

    pub fn load_LUtable(&self, layouter: &mut impl Layouter<F>) -> Result<(), Error> {
        // not returning a cell now
         
        layouter.assign_table(
            || "standard table LU", 
            |mut kappa:Table<'_, F>| {

                let mut offset = 0;

                // base (start condition)
                kappa.assign_cell(
                    || "assign num_bits",
                        self.config.numbits,
                        offset,
                        || Value::known(F::ONE),
                    )?;

                kappa.assign_cell(
                    || "assign num_bits",
                        self.config.value,
                        offset,
                        || Value::known(F::ZERO),
                    )?;
                    
                for numbits in 1..NUM_BITS {
                     
                    for value in 1<<(numbits-1) .. (1<<numbits) { // TODO: not sure why NUM_BITS and not numbits
                        
                        // assign numbits for all
                        kappa.assign_cell(
                            || "assign num bits", 
                            self.config.numbits, 
                            offset, 
                            || Value::known(F::from(numbits as u64)))?;
                        
                        // assign value
                        kappa.assign_cell(
                            || "assign num bits", 
                            self.config.value, 
                            offset, 
                            || Value::known(F::from(value as u64)))?;
                        
                        offset += 1;
                    }
                }

                Ok(())

            },
        )

    }

}





