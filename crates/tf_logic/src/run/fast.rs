//! Working out a maths tree from `crate::fast` while playing.

use super::{Code, Game, LogicError, MAX_RUNS_A_STEP, Task, arith};
use crate::fast::{Expr, Kind, N};
use crate::node::Value;
use crate::types::VarRef;
use crate::vocab::Op;

impl Game {
    /// `e` worked out, counting each box as one box run.
    pub(super) fn eval(
        &mut self,
        graph: &Code,
        task: &Task,
        e: &Expr,
        runs: &mut usize,
    ) -> Result<N, LogicError> {
        // Each box counts as the box itself would.
        let count = |me: &mut Self, runs: &mut usize, node| {
            *runs += 1;
            if *runs > MAX_RUNS_A_STEP {
                return Err(me.error_at(
                    graph,
                    task,
                    node,
                    "too many boxes ran in this chain in one step, so play paused.".into(),
                ));
            }
            Ok(())
        };
        Ok(match e {
            Expr::Typed(n) => *n,
            Expr::Index(node) => N::I(task.indices.get(node).copied().unwrap_or(0)),
            Expr::Constant(node, n) => {
                count(self, runs, *node)?;
                *n
            }
            Expr::Cast(want, inner) => match &**inner {
                // These come as values that may be of another type, such as
                // text into an int: cast as the value would be.
                Expr::Var(..) | Expr::Slow(..) | Expr::Input(..) => {
                    let v = self.eval_value(graph, task, inner, runs)?;
                    N::of(&v.cast(want.pin())).unwrap_or(N::F(0.0)).to(*want)
                }
                inner => self.eval(graph, task, inner, runs)?.to(*want),
            },
            Expr::Var(..) | Expr::Slow(..) | Expr::Input(..) => {
                let v = self.eval_value(graph, task, e, runs)?;
                N::of(&v).unwrap_or(N::F(0.0))
            }
            Expr::Arith(node, op, kind, a, b) => {
                count(self, runs, *node)?;
                let x = self.eval(graph, task, a, runs)?;
                let y = self.eval(graph, task, b, runs)?;
                match arith_n(*op, *kind, x, y) {
                    Ok(n) => n,
                    Err(m) => return Err(self.error_at(graph, task, *node, m)),
                }
            }
            Expr::Negate(node, kind, a) => {
                count(self, runs, *node)?;
                let x = self.eval(graph, task, a, runs)?;
                match arith_n(Op::Subtract, *kind, N::I(0).to(*kind), x) {
                    Ok(n) => n,
                    Err(m) => return Err(self.error_at(graph, task, *node, m)),
                }
            }
            Expr::Compare(node, op, kind, a, b) => {
                count(self, runs, *node)?;
                let x = self.eval(graph, task, a, runs)?;
                let y = self.eval(graph, task, b, runs)?;
                N::B(compare_n(*op, *kind, x, y))
            }
            Expr::Not(node, a) => {
                count(self, runs, *node)?;
                N::B(!self.eval(graph, task, a, runs)?.yes())
            }
            Expr::And(node, a, b) | Expr::Or(node, a, b) => {
                count(self, runs, *node)?;
                // Both sides are read, as the box reads both.
                let x = self.eval(graph, task, a, runs)?.yes();
                let y = self.eval(graph, task, b, runs)?.yes();
                N::B(if matches!(e, Expr::And(..)) {
                    x && y
                } else {
                    x || y
                })
            }
            Expr::Convert(node, out, a) => {
                count(self, runs, *node)?;
                self.eval(graph, task, a, runs)?.to(*out)
            }
        })
    }

    /// A step of a tree that is read the usual way, as a value.
    fn eval_value(
        &mut self,
        graph: &Code,
        task: &Task,
        e: &Expr,
        runs: &mut usize,
    ) -> Result<Value, LogicError> {
        Ok(match e {
            Expr::Var(node, r) => {
                *runs += 1;
                if *runs > MAX_RUNS_A_STEP {
                    return Err(self.error_at(
                        graph,
                        task,
                        *node,
                        "too many boxes ran in this chain in one step, so play paused.".into(),
                    ));
                }
                let found = match r {
                    VarRef::Field(at) => self.instances[task.instance].fields.get(*at).cloned(),
                    VarRef::Local(d) => task.locals.get(d).cloned(),
                };
                found.unwrap_or_else(|| {
                    let kind = graph.plan.box_kind(*node);
                    Value::default_for(kind).unwrap_or(Value::Number(0.0))
                })
            }
            Expr::Slow(node, pin) => self.value(graph, task, *node, *pin, runs)?,
            Expr::Input(node, pin) => self.input(graph, task, *node, *pin, runs)?,
            e => self.eval(graph, task, e, runs)?.value(),
        })
    }
}

/// `arith::arith` on plain numbers: the same answers and the same errors.
#[inline]
pub(super) fn arith_n(op: Op, kind: Kind, x: N, y: N) -> Result<N, String> {
    Ok(match kind {
        Kind::Int => {
            let (a, b) = (x.int(), y.int());
            match op {
                Op::Add => N::I(a.wrapping_add(b)),
                Op::Subtract => N::I(a.wrapping_sub(b)),
                Op::Multiply => N::I(a.wrapping_mul(b)),
                // Divide and Remainder have C#'s errors: let the usual maths
                // give them.
                _ => {
                    return arith::arith(op, kind.pin(), &x.value(), &y.value())
                        .map(|v| N::of(&v).unwrap_or(N::I(0)));
                }
            }
        }
        Kind::Float => {
            let (a, b) = (x.float(), y.float());
            N::F(match op {
                Op::Add => a + b,
                Op::Subtract => a - b,
                Op::Multiply => a * b,
                Op::Divide => a / b,
                Op::Remainder => a % b,
                _ => 0.0,
            })
        }
        Kind::Double => {
            let (a, b) = (x.to(Kind::Double), y.to(Kind::Double));
            let (N::D(a), N::D(b)) = (a, b) else {
                return Ok(N::D(0.0));
            };
            N::D(match op {
                Op::Add => a + b,
                Op::Subtract => a - b,
                Op::Multiply => a * b,
                Op::Divide => a / b,
                Op::Remainder => a % b,
                _ => 0.0,
            })
        }
        Kind::Bool => {
            return arith::arith(op, kind.pin(), &x.value(), &y.value())
                .map(|v| N::of(&v).unwrap_or(N::B(false)));
        }
    })
}

/// `arith::compare` on plain numbers.
fn compare_n(op: Op, kind: Kind, x: N, y: N) -> bool {
    arith::compare(op, kind.pin(), &x.value(), &y.value())
}

/// Put `n` in a variable's slot, in place when the slot already holds a
/// value of its type.
pub(super) fn store(slot: &mut Value, n: N) {
    match (&mut *slot, n) {
        (Value::Int(x), N::I(v)) => *x = v,
        (Value::Number(x), N::F(v)) => *x = v,
        (Value::Double(x), N::D(v)) => *x = v,
        (Value::YesNo(x), N::B(v)) => *x = v,
        (slot, n) => *slot = n.value(),
    }
}
