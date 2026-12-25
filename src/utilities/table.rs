use std::marker::PhantomData;

use halo2_proofs::{
    circuit::{Layouter, Table, Value, layouter},
    plonk::{ConstraintSystem, Error, TableColumn},
};
use halo2_proofs::arithmetic::Field;


// A lookup table which contains all values up to RANGE excluding


#[derive(Debug, Clone)]
pub struct RangeTableConfig<F: Field, const RANGE: usize> {
    pub value: TableColumn, // also an advice of some sorts
    pub _marker: PhantomData<F>,
}

pub struct RangeTableChip<F: Field, const RANGE: usize> {
    pub config: RangeTableConfig<F, RANGE>,
    pub _marker: PhantomData<F>,

}

impl<F: Field + From<u64>, const RANGE: usize> RangeTableChip<F, RANGE> {

    pub fn construct(config: RangeTableConfig<F, RANGE>) -> Self {

        Self {
            config: config,
            _marker: PhantomData,
        }

    }

    pub fn configure(meta: &mut ConstraintSystem<F>) -> RangeTableConfig<F, RANGE> {
        
        // create additional column
        let value = meta.lookup_table_column();
        
        RangeTableConfig { 
            value: value, 
            _marker: PhantomData 
        }
    }   

    pub fn load_LUtable(&self, layouter: &mut impl Layouter<F>) -> Result<(), Error> {
        // not returning a cell now

        layouter.assign_table(
            || "standard table LU", 
            |mut kappa:Table<'_, F>| {

                let mut offset = 0;

                for value in 0..RANGE {
                    // Assigns a fixed value to a table cell.
                    // Returns an error if the table cell has already been assigned to.
                    kappa.assign_cell(
                        || "number of bits", 
                        self.config.value, 
                        offset, 
                        || Value::known(F::from(value as u64)))?;
                    offset += 1;
                }
                Ok(())

            }
        )



    }

}





