use std::{cell::RefCell, rc::Rc};

use thiserror::Error;

use crate::secd::OpCode;

/// A Lisp Value representing
/// basically everything in `TinyLISP`
///
/// The `Value` is extended with the option for an `OpCode`
/// and the SECD machine works directly with this `Value`
#[derive(Clone, PartialEq)]
pub enum Value {
    /// Number value
    Integer(i64),
    /// Any Lisp symbol
    Symbol(String),
    /// Cons cell
    Cons {
        /// First element
        car: RefCell<Rc<Self>>,
        /// Rest of the list
        cdr: RefCell<Rc<Self>>,
    },
    /// Empty list
    Nil,
    /// `OpCode` for use in compilation and then
    /// inside the SECD VM
    Op(OpCode),
}

impl Value {
    /// Get the nth item in the Cons chain
    /// (if it's long enough or is a Cons chain to begin with)
    pub fn nth(&self, n: i64) -> Option<Rc<Self>> {
        self.into_iter()
            .nth(usize::try_from(n).expect("Can't get nth element with negative index"))
    }
}

impl std::fmt::Debug for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Integer(n) => write!(f, "{n}"),
            Self::Symbol(s) => write!(f, "{s}"),
            Self::Op(op) => write!(f, "{op:?}"),
            Self::Nil => write!(f, "nil"),
            // Weird formatting for better readability while debugging
            Self::Cons { car, cdr } => {
                write!(f, "[")?;
                write!(f, " {:?}", car.borrow().as_ref())?;

                let mut current: Rc<Self> = cdr.borrow().clone();

                while let Self::Cons { car, cdr } = current.as_ref() {
                    write!(f, " {:?}", car.borrow().as_ref())?;

                    let next: Rc<Self> = cdr.borrow().clone();
                    current = next;
                }

                match current.as_ref() {
                    Self::Nil => write!(f, " ]"),
                    _ => write!(f, " . {current:?} ]"),
                }
            }
        }
    }
}

/// Helper macro for creating Cons cells
#[macro_export]
macro_rules! cons {
    ($car:expr, $cdr:expr) => {
        Value::Cons {
            car: std::cell::RefCell::new(std::rc::Rc::new($car.into())),
            cdr: std::cell::RefCell::new(std::rc::Rc::new($cdr.into())),
        }
    };
}

/// Helper macro for creating a List
/// out of Cons cells
#[macro_export]
macro_rules! list {
    () => {
        Value::Nil
    };
    ($head:expr $(, $tail:expr)* $(,)?) => {
        cons!($head, list!($($tail),*))
    };
}

#[macro_export]
macro_rules! symbol {
    ($str:expr) => {
        Value::Symbol($str.to_string())
    };
}

impl From<Vec<Self>> for Value {
    fn from(values: Vec<Self>) -> Self {
        values
            .into_iter()
            .rfold(Self::Nil, |acc, node| cons!(node, acc))
    }
}

/// Borrowing iterator for Values
pub struct ValueIter {
    /// Current Value (usually Cons cell) we're stopped at
    curr: Rc<Value>,
}

impl Iterator for ValueIter {
    type Item = Rc<Value>;

    fn next(&mut self) -> Option<Self::Item> {
        match self.curr.clone().as_ref() {
            Value::Cons { car, cdr } => {
                self.curr = cdr.borrow().clone();

                Some(car.borrow().clone())
            }
            _ => None,
        }
    }
}

impl IntoIterator for &Value {
    type Item = Rc<Value>;
    type IntoIter = ValueIter;

    fn into_iter(self) -> Self::IntoIter {
        Self::IntoIter {
            curr: Rc::new(self.clone()),
        }
    }
}

// Conversion stuff

impl From<String> for Value {
    fn from(value: String) -> Self {
        Self::Symbol(value)
    }
}

impl From<i64> for Value {
    fn from(value: i64) -> Self {
        Self::Integer(value)
    }
}

impl<'a> TryInto<&'a String> for &'a Value {
    type Error = ValueError;

    fn try_into(self) -> Result<&'a String, Self::Error> {
        if let Value::Symbol(symb) = self {
            Ok(symb)
        } else {
            Err(ValueError::Symbol)
        }
    }
}

impl TryInto<(Rc<Value>, Rc<Value>)> for &Value {
    type Error = ValueError;

    fn try_into(self) -> Result<(Rc<Value>, Rc<Value>), Self::Error> {
        if let Value::Cons { car, cdr } = self {
            Ok((car.borrow().clone(), cdr.borrow().clone()))
        } else {
            Err(ValueError::Cons)
        }
    }
}

impl From<&Value> for Vec<Rc<Value>> {
    fn from(val: &Value) -> Self {
        val.into_iter().collect()
    }
}

/// Error representing an error while trying to convert
/// Value into one of its types (Integer, Symbol, Cons cell, `OpCode`)
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum ValueError {
    #[error("Failed to convert Value to an Integer")]
    Integer,
    #[error("Failed to convert Value to a Symbol")]
    Symbol,
    #[error("Failed to convert Value to a Cons cell")]
    Cons,
    #[error("Failed to convert Value to an OpCode")]
    OpCode,
}

// Failed to write list! macro on the first try :/
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cons_macro() {
        let value_a = Value::Integer(1);
        let value_b = Value::Nil;

        let cons_native = Value::Cons {
            car: RefCell::new(Rc::new(value_a.clone())),
            cdr: RefCell::new(Rc::new(value_b.clone())),
        };

        let cons_macro = cons!(value_a, value_b);

        assert_eq!(cons_macro, cons_native);
    }

    #[test]
    fn test_list_macro() {
        let list_native = cons!(
            Value::Integer(1),
            cons!(Value::Integer(2), cons!(Value::Integer(3), Value::Nil))
        );

        let list_macro = list!(Value::Integer(1), Value::Integer(2), Value::Integer(3));

        assert_eq!(list_macro, list_native)
    }

    #[test]
    fn test_iteration() {
        let list = list!(Value::Integer(1), Value::Integer(2), Value::Integer(3));

        let mut iter = list.into_iter();

        assert_eq!(iter.next(), Some(Rc::new(Value::Integer(1))));
        assert_eq!(iter.next(), Some(Rc::new(Value::Integer(2))));
        assert_eq!(iter.next(), Some(Rc::new(Value::Integer(3))));
        assert_eq!(iter.next(), None);
    }
}
