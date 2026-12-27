//! What runs a program, as the functions of the outside see it.

use crate::{
    calls::Args,
    value::{Do, Native, Stop, Value},
};

/// Asks whether the program may go on. The answer is why not.
pub type Alive<'a> = &'a mut dyn FnMut() -> Result<(), String>;

/// A program that runs. Every sense and hand gets it: to call what the program has given it, and to read values as Python does.
pub struct Run<'a> {
    alive: Alive<'a>,
}

impl Run<'_> {
    /// Stops here when the program is over: its time is up, or the user wants something.
    pub fn alive(&mut self) -> Do<()> {
        (self.alive)().map_err(Stop::halt)
    }

    /// Calls something with these values: a function of the program, one of the outside, a type.
    pub fn call(&mut self, what: &Value, args: Args) -> Do<Value> {
        match what {
            Value::Native(one) => match &**one {
                Native::Given { what, .. } => what(self, args),
                Native::Plain { what, .. } => what(self, args),
                Native::Bound { this, what, .. } => what(self, this, args),
                Native::Loose { .. } => todo!(),
            },
            _ => todo!(),
        }
    }

    /// `callable(value)`
    pub fn callable(&self, value: &Value) -> bool {
        matches!(
            value,
            Value::Function(_) | Value::Native(_) | Value::Kind(_)
        )
    }

    /// `bool(value)`: whether it counts as true.
    pub fn truth(&self, _value: &Value) -> bool {
        todo!()
    }

    /// `str(value)`
    pub fn text(&self, value: &Value) -> Do<String> {
        crate::show::text(value)
    }

    /// `repr(value)`
    pub fn repr(&self, value: &Value) -> Do<String> {
        crate::show::repr(value)
    }

    /// `float(value)`, with its complaints.
    pub fn float(&self, _value: &Value) -> Do<f64> {
        todo!()
    }

    /// `int(value)`, with its complaints.
    pub fn int(&self, _value: &Value) -> Do<i64> {
        todo!()
    }

    /// `list(value)`: everything that it gives, one after the other.
    pub fn list(&mut self, _value: &Value) -> Do<Vec<Value>> {
        todo!()
    }
}
