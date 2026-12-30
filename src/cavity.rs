// SPDX-License-Identifier: MIT OR Apache-2.0
//! In-memory temperature and running state for the single virtual oven cavity.
use op::OperationalStateEnum as State;
use rs_matter::{
    dm::{
        clusters::decl::{
            globals::{
                ErrorStateStructBuilder, OperationalStateStructArrayBuilder,
                OperationalStateStructBuilder,
            },
            oven_cavity_operational_state as op, temperature_control as temp,
        },
        ArrayAttributeRead, Cluster, Dataver, InvokeContext, ReadContext,
    },
    error::{Error, ErrorCode},
    tlv::{Nullable, NullableBuilder, TLVBuilderParent, Utf8StrArrayBuilder, Utf8StrBuilder},
    with,
};
use std::cell::Cell;

pub const TEMP:Cluster<'static>=temp::FULL_CLUSTER.with_features(temp::Feature::TEMPERATURE_NUMBER.bits())
    .with_attrs(with!(required; temp::AttributeId::TemperatureSetpoint | temp::AttributeId::MinTemperature | temp::AttributeId::MaxTemperature));
pub const STATUS: Cluster<'static> = op::FULL_CLUSTER.with_attrs(with!(required));

pub struct Temperature(pub Dataver, pub Cell<i16>);
impl Temperature {
    fn set(&self, value: i16) -> Result<bool, Error> {
        if !(4000..=10000).contains(&value) {
            return Err(ErrorCode::ConstraintError.into());
        }
        Ok(self.1.replace(value) != value)
    }
}
impl temp::ClusterHandler for Temperature {
    const CLUSTER: Cluster<'static> = TEMP;
    fn dataver(&self) -> u32 {
        self.0.get()
    }
    fn dataver_changed(&self) {
        self.0.changed();
    }
    fn temperature_setpoint(&self, _: impl ReadContext) -> Result<i16, Error> {
        Ok(self.1.get())
    }
    fn min_temperature(&self, _: impl ReadContext) -> Result<i16, Error> {
        Ok(4000)
    }
    fn max_temperature(&self, _: impl ReadContext) -> Result<i16, Error> {
        Ok(10000)
    }
    fn handle_set_temperature(
        &self,
        ctx: impl InvokeContext,
        req: temp::SetTemperatureRequest<'_>,
    ) -> Result<(), Error> {
        if req.target_temperature_level()?.is_some() {
            return Err(ErrorCode::ConstraintError.into());
        }
        let value = req
            .target_temperature()?
            .ok_or(ErrorCode::ConstraintError)?;
        if self.set(value)? {
            println!("Virtual target: {} °C", value as f32 / 100.);
            ctx.notify_own_attr_changed(temp::AttributeId::TemperatureSetpoint as _);
        }
        Ok(())
    }
}

pub struct Operation(pub Dataver, pub Cell<bool>);
const STATES: [State; 3] = [State::Stopped, State::Running, State::VError];
impl Operation {
    fn transition<P: TLVBuilderParent>(
        &self,
        ctx: impl InvokeContext,
        reply: op::OperationalCommandResponseBuilder<P>,
        running: bool,
    ) -> Result<P, Error> {
        if self.1.replace(running) != running {
            println!("Virtual running: {running}");
            ctx.notify_own_attr_changed(op::AttributeId::OperationalState as _);
        }
        Ok(reply
            .command_response_state()?
            .error_state_id(0)?
            .error_state_label(None)?
            .error_state_details(None)?
            .end()?
            .end()?)
    }
}
impl op::ClusterHandler for Operation {
    const CLUSTER: Cluster<'static> = STATUS;
    fn dataver(&self) -> u32 {
        self.0.get()
    }
    fn dataver_changed(&self) {
        self.0.changed();
    }
    fn phase_list<P: TLVBuilderParent>(
        &self,
        _: impl ReadContext,
        b: ArrayAttributeRead<NullableBuilder<P, Utf8StrArrayBuilder<P>>, Utf8StrBuilder<P>>,
    ) -> Result<P, Error> {
        match b {
            ArrayAttributeRead::ReadAll(a) => Ok(a.null()?),
            ArrayAttributeRead::ReadNone(p) => Ok(p.null()?),
            _ => Err(ErrorCode::ConstraintError.into()),
        }
    }
    fn current_phase(&self, _: impl ReadContext) -> Result<Nullable<u8>, Error> {
        Ok(Nullable::none())
    }
    fn operational_state_list<P: TLVBuilderParent>(
        &self,
        _: impl ReadContext,
        b: ArrayAttributeRead<
            OperationalStateStructArrayBuilder<P>,
            OperationalStateStructBuilder<P>,
        >,
    ) -> Result<P, Error> {
        Ok(match b {
            ArrayAttributeRead::ReadAll(mut a) => {
                for s in STATES {
                    a = a
                        .push()?
                        .operational_state_id(s as u8)?
                        .operational_state_label(None)?
                        .end()?;
                }
                a.end()?
            }
            ArrayAttributeRead::ReadOne(i, a) => {
                let s = STATES.get(i as usize).ok_or(ErrorCode::ConstraintError)?;
                a.operational_state_id(*s as u8)?
                    .operational_state_label(None)?
                    .end()?
            }
            ArrayAttributeRead::ReadNone(p) => p.end()?,
        })
    }
    fn operational_state(&self, _: impl ReadContext) -> Result<State, Error> {
        Ok(if self.1.get() {
            State::Running
        } else {
            State::Stopped
        })
    }
    fn operational_error<P: TLVBuilderParent>(
        &self,
        _: impl ReadContext,
        b: ErrorStateStructBuilder<P>,
    ) -> Result<P, Error> {
        Ok(b.error_state_id(0)?
            .error_state_label(None)?
            .error_state_details(None)?
            .end()?)
    }
    fn handle_start<P: TLVBuilderParent>(
        &self,
        c: impl InvokeContext,
        r: op::OperationalCommandResponseBuilder<P>,
    ) -> Result<P, Error> {
        self.transition(c, r, true)
    }
    fn handle_stop<P: TLVBuilderParent>(
        &self,
        c: impl InvokeContext,
        r: op::OperationalCommandResponseBuilder<P>,
    ) -> Result<P, Error> {
        self.transition(c, r, false)
    }
}
#[test]
fn rejects_out_of_range_without_mutation() {
    let t = Temperature(Dataver::new(0), Cell::new(9300));
    assert!(t.set(9600).unwrap());
    assert!(t.set(10001).is_err());
    assert_eq!(t.1.get(), 9600);
}
