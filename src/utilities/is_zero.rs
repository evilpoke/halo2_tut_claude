use halo2_proofs::{circuit::*, plonk::*, poly::Rotation};
use halo2_proofs::arithmetic::Field;


#[derive(Clone, Debug)]
pub struct IsZeroConfig<F> {
    pub value_inv: Column<Advice>,
    pub is_zero_expr: Expression<F>,
}

impl<F: Field> IsZeroConfig<F> {
    pub fn expr(&self) -> Expression<F> {
        self.is_zero_expr.clone()
    }
}

pub struct IsZeroChip<F: Field> {
    config: IsZeroConfig<F>,
}

impl<F: Field> IsZeroChip<F> {
    pub fn construct(config: IsZeroConfig<F>) -> Self {
        IsZeroChip { config }
    }

    // constraining for every row
    pub fn configure_this_zerochip(
        meta: &mut ConstraintSystem<F>,
        q_enable: impl FnOnce(&mut VirtualCells<'_, F>) -> Expression<F>,
        value:    impl FnOnce(&mut VirtualCells<'_, F>) -> Expression<F>,  // values are not fixed yet. So we pass these functions that will evaluate to a Value in dependence of the current ConstraintSystem (that we of course also pass with meta)
        value_inv: Column<Advice>,
    ) -> IsZeroConfig<F> {
        let mut is_zero_expr = Expression::Constant(F::ZERO);

        meta.create_gate("is_zero", |meta: &mut VirtualCells<'_, F>| {
            // 
            // valid | value |  value_inv |  1 - value * value_inv | value * (1 - value* value_inv)
            // ------+-------+------------+------------------------+-------------------------------
            //  yes  |   x   |    1/x     |         0              |  0
            //  no   |   x   |    0       |         1              |  x
            //  yes  |   0   |    0       |         1              |  0
            //  yes  |   0   |    y       |         1              |  0
            //  
            let value = value(meta);                // is then an expression
            let q_enable = q_enable(meta);          // is then an expression
            let value_inv = meta.query_advice(value_inv, Rotation::cur());
            //      ^^____is also an expression

            is_zero_expr = Expression::Constant(F::ONE) - value.clone() * value_inv;
            //                  ^^                          ^^              ^^
            //                    \__________________________\_______________\__using expressions
            //                                                                  to build another expression

            vec![q_enable * value * is_zero_expr.clone()]
        });

        //Constraints::with_selector(selector, constraints)

        IsZeroConfig {
            value_inv,
            is_zero_expr,  // << putting an expression here in the config. This expression is dependent on 
                           //   constant determined at CSP build time and on correlations determined at CSP build time. These correlations are the lambda value(meta) and q_enable(meta) that will output an expression depending on the actual values in the columns. These will be filled in assignment (synthesis time) 
        }
    }

    pub fn assign(
        &self,
        region: &mut Region<'_, F>,
        offset: usize,
        value: Value<F>,
    ) -> Result<(), Error> {

        let value_inv = value.map(|value| value.invert().unwrap_or(F::ZERO));  //zero()));

        region.assign_advice(|| "value inv", self.config.value_inv, offset, || value_inv)?;
        Ok(())
    }
}