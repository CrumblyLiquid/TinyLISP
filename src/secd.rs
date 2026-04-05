// Most of the documentation for opcodes was taken from
// https://dspace.cvut.cz/server/api/core/bitstreams/f03c2b8a-a7da-4992-b5b7-55deae57824a/content#chapter.3

use std::{cell::RefCell, io, rc::Rc};

use thiserror::Error;

use crate::{
    cons, err,
    value::{Value, ValueError},
};

/// `OpCodes` of the SECD VM
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(clippy::upper_case_acronyms)]
pub enum OpCode {
    /// `(S E (NIL . C) D) -> (([] . S) E C D)`
    NIL,
    /// `(S E (LDC . x . C) D) -> ((x . S) E C D)`
    LDC,
    /// `(S E (LD . (i1 . i2) . C) D) ->
    ///  (((find value in environment on indices i1 i2) . S) E C D)`
    LD,
    /// `((cond . S) E (SEL . branch1 . branch2 . C) D) ->
    ///  (S E branch1 (C . D)) or (S E branch2 (C . D))`
    SEL,
    /// `(S E (JOIN . C) (C' . D)) -> (S E C' D)`
    JOIN,
    /// `(S E (LDF . f . C) D) -> (((f . E) . S) E C D)`
    LDF,
    /// `(((f . e') . args . S) E (AP . C) D) -> ([] (args . e') f (S . E . C . D))`
    AP,
    /// `((x . S) E (RTN . C) (S' . E' . C' . D')) -> ((x . S') E' C' D')`
    RTN,
    /// `(S E (DUM . C) D) -> (S ([] . E) C D)`
    DUM,
    /// `(((f . ([] . E)) . args . S) ([] . E) (RAP . C) D) ->
    ///  ([] (setcar! (([] . E) args) . E) f (S . E . C . D))`
    RAP,
    /// `(((f . e'). S) E (DEFUN . C) D) -> (S ((f . e') . E) C D)`
    DEFUN,
    /// `((x . S) E (POP . C) D) -> (S E C D)`
    POP,

    /// `(( car . cdr . S) E (CONS . C) D) -> ((cons' . S) E C D)`
    CONS,
    /// `(( ( car . cdr ) . S) E (CAR . C) D) -> ((car . S) E C D)`
    CAR,
    /// `(( ( car . cdr ) . S) E (CDR . C) D) -> ((cdr . S) E C D)`
    CDR,
    /// `(( v . S) E (CONSP . C) D) -> ((r' . S) E C D)`
    CONSP,

    /// `(( a . b . S) E (ADD . C) D) -> ((a + b . S) E C D)`
    ADD,
    /// `(( a . b . S) E (SUB . C) D) -> ((a - b . S) E C D)`
    SUB,
    /// `(( a . b . S) E (MUL . C) D) -> ((a * b . S) E C D)`
    MUL,
    /// `(( a . b . S) E (DIV . C) D) -> ((a / b . S) E C D)`
    DIV,
    /// `(( a . b . S) E (EQ . C) D) -> ((1 . S) E C D) or ((0 . S) E C D)`
    EQ,
    /// `(( a . b . S) E (LT . C) D) -> ((1 . S) E C D) or ((0 . S) E C D)`
    LT,
    /// `(( a . b . S) E (GT . C) D) -> ((1 . S) E C D) or ((0 . S) E C D)`
    GT,

    /// `(( a . S) E (PRINT . C) D) -> (S E C D)`
    PRINT,
    /// `(S E (READ . C) D) -> ((v . S) E C D)`
    READ,
}

impl From<OpCode> for Value {
    fn from(val: OpCode) -> Self {
        Self::Op(val)
    }
}

impl<'a> TryInto<&'a OpCode> for &'a Value {
    type Error = ValueError;

    fn try_into(self) -> Result<&'a OpCode, Self::Error> {
        if let Value::Op(opcode) = self {
            Ok(opcode)
        } else {
            Err(ValueError::OpCode)
        }
    }
}

/// Represents a general register
#[derive(Debug, Clone)]
pub struct Register {
    pub value: Rc<Value>,
}

impl Register {
    pub fn new(content: Value) -> Self {
        Self {
            value: Rc::new(content),
        }
    }

    pub fn from(content: &Rc<Value>) -> Self {
        Self {
            value: content.clone(),
        }
    }

    /// Check if the register is empty
    pub fn empty(&self) -> bool {
        matches!(self.value.as_ref(), Value::Nil)
    }

    /// Push a new value on top of the register
    pub fn push(&mut self, rc: Rc<Value>) {
        let value = Value::Cons {
            car: rc.into(),
            cdr: self.value.clone().into(),
        };

        self.set(Rc::new(value));
    }

    /// Push a new value
    pub fn push_value<T>(&mut self, value: T)
    where
        T: Into<Value>,
    {
        self.push(value.into().into());
    }

    /// Pop the top value off of the register
    pub fn pop(&mut self) -> Result<Rc<Value>, SecdError> {
        let value = self.value.clone();
        let (car, cdr) = value
            .as_ref()
            .try_into()
            .map_err(|_| SecdError::FailedPop)?;

        self.value = cdr;
        Ok(car)
    }

    /// Pops integer off of the register or throws an error
    fn pop_int(&mut self) -> Result<i64, SecdError> {
        if let Value::Integer(val) = *self.pop()? {
            Ok(val)
        } else {
            err!(SecdError::ExpectedInteger)
        }
    }

    /// Set a whole new value,
    /// discarding any previous value
    pub fn set(&mut self, value: Rc<Value>) {
        self.value = value;
    }

    /// Dump the whole register
    /// replacing it with Nil
    pub fn dump(&mut self) -> Rc<Value> {
        let value: Rc<Value> = self.value.clone();
        self.set(Value::Nil.into());
        value
    }
}

/// The SECD virtual machine
#[derive(Debug, Clone)]
pub struct SecdMachine {
    pub stack: Register,
    pub environment: Register,
    pub code: Register,
    pub dump: Register,
}

type SecdResult = Result<(), SecdError>;
impl SecdMachine {
    /// Create a new SECD machine from a compiled code
    pub fn new(code: &Rc<Value>) -> Self {
        Self {
            stack: Register::new(Value::Nil),
            environment: Register::new(cons!(Value::Nil, Value::Nil)),
            code: Register::from(code),
            dump: Register::new(Value::Nil),
        }
    }

    /// Check if the SECD machine has any instructions left
    pub fn empty(&self) -> bool {
        self.code.empty()
    }

    /// Run the SECD machine until
    /// the code register is empty
    pub fn run(&mut self) -> SecdResult {
        while !self.empty() {
            self.step()?;
        }

        Ok(())
    }

    /// Get the result of the computation
    /// (whatever is on top of the stack register)
    /// or None if nothing is there (sad)
    pub fn result(&mut self) -> Option<Rc<Value>> {
        self.stack.pop().ok()
    }

    /// Execute one instruction from the code register
    pub fn step(&mut self) -> SecdResult {
        let code = self.code.pop()?;
        let instruction: &OpCode = code
            .as_ref()
            .try_into()
            .map_err(|_| SecdError::ExpectedOpcode)?;

        match instruction {
            OpCode::NIL => self.op_nil(),
            OpCode::LDC => self.op_ldc(),
            OpCode::LD => self.op_ld(),
            OpCode::SEL => self.op_sel(),
            OpCode::JOIN => self.op_join(),
            OpCode::LDF => self.op_ldf(),
            OpCode::AP => self.op_ap(),
            OpCode::RTN => self.op_rtn(),
            OpCode::DUM => self.op_dum(),
            OpCode::RAP => self.op_rap(),
            OpCode::DEFUN => self.op_defun(),
            OpCode::POP => self.op_pop(),
            OpCode::CONS => self.op_cons(),
            OpCode::CAR => self.op_car(),
            OpCode::CDR => self.op_cdr(),
            OpCode::CONSP => self.op_consp(),
            OpCode::ADD => self.op_add(),
            OpCode::SUB => self.op_sub(),
            OpCode::MUL => self.op_mul(),
            OpCode::DIV => self.op_div(),
            OpCode::EQ => self.op_eq(),
            OpCode::LT => self.op_lt(),
            OpCode::GT => self.op_gt(),
            OpCode::PRINT => self.op_print(),
            OpCode::READ => self.op_read(),
        }?;

        Ok(())
    }

    /// `(S E (NIL . C) D) -> (([] . S) E C D)`
    #[allow(clippy::unnecessary_wraps)]
    fn op_nil(&mut self) -> SecdResult {
        self.stack.push_value(Value::Nil);
        Ok(())
    }

    /// `(S E (LDC . x . C) D) -> ((x . S) E C D)`
    fn op_ldc(&mut self) -> SecdResult {
        let constant = self.code.pop()?;

        self.stack.push(constant);
        Ok(())
    }

    /// `(S E (LD . (i1 . i2) . C) D) ->
    ///  (((find value in environment on indices i1 i2) . S) E C D)`
    fn op_ld(&mut self) -> SecdResult {
        let cons = self.code.pop()?;

        // Extract both indexes
        let (car, cdr) = cons
            .as_ref()
            .try_into()
            .map_err(|_| SecdError::ExpectedCons)?;

        let (Value::Integer(i1), Value::Integer(i2)) = (car.as_ref(), cdr.as_ref()) else {
            err!(SecdError::ExpectedInteger)
        };

        // Get the correct scope
        let scope = self
            .environment
            .value
            .as_ref()
            .nth(*i1)
            .ok_or(SecdError::VariableMissing(*i1, *i2))?;

        // Get the correct value
        let value = scope
            .as_ref()
            .nth(*i2)
            .ok_or(SecdError::VariableMissing(*i1, *i2))?;

        self.stack.push(value);
        Ok(())
    }

    /// `((cond . S) E (SEL . branch1 . branch2 . C) D) ->
    ///  (S E branch1 (C . D)) or (S E branch2 (C . D))`
    fn op_sel(&mut self) -> SecdResult {
        let condition = self.stack.pop()?;
        let value = match *condition {
            Value::Integer(int) => int,
            Value::Nil => 0,
            _ => err!(SecdError::ExpectedInteger),
        };

        let branches = [self.code.pop()?, self.code.pop()?];
        let selected: usize = (value == 0).into();

        let old_code = self.code.dump();
        self.code.set(branches[selected].clone());
        self.dump.push(old_code);

        Ok(())
    }

    /// `(S E (JOIN . C) (C' . D)) -> (S E C' D)`
    fn op_join(&mut self) -> SecdResult {
        let new_code = self.dump.pop()?;
        self.code.set(new_code);
        Ok(())
    }

    /// `(S E (LDF . f . C) D) -> (((f . E) . S) E C D)`
    fn op_ldf(&mut self) -> SecdResult {
        let function = self.code.pop()?;
        let environment = self.environment.value.clone();

        self.stack.push_value(Value::Cons {
            car: function.into(),
            cdr: environment.into(),
        });
        Ok(())
    }

    /// `(((f . e') . args . S) E (AP . C) D) -> ([] (args . e') f (S . E . C . D))`
    fn op_ap(&mut self) -> SecdResult {
        let closure = self.stack.pop()?;

        let (function, function_environment): (Rc<Value>, Rc<Value>) = closure
            .as_ref()
            .try_into()
            .map_err(|_| SecdError::ExpectedCons)?;

        let args = self.stack.pop()?;

        let stack = self.stack.dump();
        let environment = self.environment.dump();
        let code = self.code.dump();

        self.dump.push(code);
        self.dump.push(environment);
        self.dump.push(stack);

        self.environment.set(function_environment);
        self.environment.push(args);
        self.code.set(function);

        Ok(())
    }

    /// `((x . S) E (RTN . C) (S' . E' . C' . D')) -> ((x . S') E' C' D')`
    fn op_rtn(&mut self) -> SecdResult {
        let stack = self.dump.pop()?;
        let environment = self.dump.pop()?;
        let code = self.dump.pop()?;
        let ret_value = self.stack.pop()?;

        self.stack.set(stack);
        self.environment.set(environment);
        self.code.set(code);

        self.stack.push(ret_value);
        Ok(())
    }

    /// `(S E (DUM . C) D) -> (S ([] . E) C D)`
    #[allow(clippy::unnecessary_wraps)]
    fn op_dum(&mut self) -> SecdResult {
        self.environment.push_value(Value::Nil);
        Ok(())
    }

    /// `(((f . ([] . E)) . args . S) ([] . E) (RAP . C) D) ->
    ///  ([] (setcar! (([] . E) args) . E) f (S . E . C . D))`
    fn op_rap(&mut self) -> SecdResult {
        let closure = self.stack.pop()?;
        let args = self.stack.pop()?;
        let _ = self.environment.pop()?;

        let stack = self.stack.dump();
        let code = self.code.dump();

        self.dump.push(code);
        self.dump.push(self.environment.value.clone());
        self.dump.push(stack);

        if let Value::Cons {
            car: function,
            cdr: environment,
        } = closure.as_ref()
        {
            self.code.set(function.borrow().clone());

            // Patch car
            if let Value::Cons { car, cdr: _ } = environment.borrow().as_ref() {
                if !matches!(car.borrow().as_ref(), &Value::Nil) {
                    err!(SecdError::ExpectedNil)
                }

                (*car.borrow_mut()) = args;
            } else {
                err!(SecdError::ExpectedCons);
            }

            self.environment.set(environment.borrow().clone());
        } else {
            err!(SecdError::ExpectedCons);
        }

        Ok(())
    }

    /// `(((f . e'). S) E (DEFUN . C) D) -> (S ((f . e') . E) C D)`
    fn op_defun(&mut self) -> SecdResult {
        let closure = self.stack.pop()?;

        // Make sure what we're pushing there is actually a closure
        // (perhaps should be an assert?)
        let (_, _) = closure
            .as_ref()
            .try_into()
            .map_err(|_| SecdError::ExpectedCons)?;

        self.stack.push_value(OpCode::NIL);

        // Patch the environment with our function
        // so it can be recursive
        if let Value::Cons {
            car: _,
            cdr: current_closure_env,
        } = closure.as_ref()
        {
            let top_scope = self.environment.pop()?;

            let new_scope = Value::Cons {
                car: RefCell::new(closure.clone()),
                cdr: RefCell::new(top_scope),
            };

            self.environment.push(new_scope.into());

            *current_closure_env.borrow_mut() = self.environment.value.clone();
        } else {
            return Err(SecdError::ExpectedCons);
        }

        Ok(())
    }

    /// `((x . S) E (POP . C) D) -> (S E C D)`
    fn op_pop(&mut self) -> SecdResult {
        self.stack.pop()?;
        Ok(())
    }

    /// `(( car . cdr . S) E (CONS . C) D) -> ((cons' . S) E C D)`
    fn op_cons(&mut self) -> SecdResult {
        let car = self.stack.pop()?;
        let cdr = self.stack.pop()?;

        self.stack.push_value(Value::Cons {
            car: car.into(),
            cdr: cdr.into(),
        });
        Ok(())
    }

    /// `(( ( car . cdr ) . S) E (CAR . C) D) -> ((car . S) E C D)`
    fn op_car(&mut self) -> SecdResult {
        let cons = self.stack.pop()?;

        let (car, _) = cons
            .as_ref()
            .try_into()
            .map_err(|_| SecdError::ExpectedCons)?;

        self.stack.push(car);

        Ok(())
    }

    /// `(( ( car . cdr ) . S) E (CDR . C) D) -> ((cdr . S) E C D)`
    fn op_cdr(&mut self) -> SecdResult {
        let cons = self.stack.pop()?;

        let (_, cdr) = cons
            .as_ref()
            .try_into()
            .map_err(|_| SecdError::ExpectedCons)?;

        self.stack.push(cdr);

        Ok(())
    }

    /// Returns true if object is of type cons; otherwise, returns false.
    /// `(( v . S) E (CONSP . C) D) -> ((r' . S) E C D)`
    fn op_consp(&mut self) -> SecdResult {
        let v = self.stack.pop()?;

        if matches!(v.as_ref(), Value::Cons { car: _, cdr: _ }) {
            self.stack.push_value(1);
        } else {
            self.stack.push_value(0);
        }

        Ok(())
    }

    fn op_math<F>(&mut self, operation: F) -> SecdResult
    where
        F: Fn(i64, i64) -> Result<i64, SecdError>,
    {
        let left = self.stack.pop_int()?;
        let right = self.stack.pop_int()?;

        let result = operation(left, right)?;
        self.stack.push_value(result);
        Ok(())
    }

    fn op_add(&mut self) -> SecdResult {
        self.op_math(|a, b| Ok(a + b))
    }

    fn op_sub(&mut self) -> SecdResult {
        self.op_math(|a, b| Ok(a - b))
    }

    fn op_mul(&mut self) -> SecdResult {
        self.op_math(|a, b| Ok(a * b))
    }

    fn op_div(&mut self) -> SecdResult {
        self.op_math(|a, b| {
            if b == 0 {
                Err(SecdError::DivisionByZero)
            } else {
                Ok(a / b)
            }
        })
    }

    fn op_eq(&mut self) -> SecdResult {
        let left = self.stack.pop()?;
        let right = self.stack.pop()?;

        self.stack.push_value(i64::from(left == right));
        Ok(())
    }

    fn op_lt(&mut self) -> SecdResult {
        self.op_math(|a, b| Ok(i64::from(a < b)))
    }

    fn op_gt(&mut self) -> SecdResult {
        self.op_math(|a, b| Ok(i64::from(a > b)))
    }

    fn op_print(&mut self) -> SecdResult {
        let value = self.stack.pop_int()?;
        println!("{value}");
        Ok(())
    }

    fn op_read(&mut self) -> SecdResult {
        let mut buf = String::new();
        let stdin = io::stdin();
        stdin
            .read_line(&mut buf)
            .map_err(|_| SecdError::StdinError)?;

        let num: i64 = buf.trim_end().parse().map_err(|_| SecdError::StdinError)?;
        self.stack.push_value(num);
        Ok(())
    }
}

#[derive(Error, Debug)]
pub enum SecdError {
    #[error("Variable at ({}, {}) missing", .0, .1)]
    VariableMissing(i64, i64),
    #[error("Expeced a cons cell")]
    ExpectedCons,
    #[error("Expeced an integer")]
    ExpectedInteger,
    #[error("Expeced a Nil")]
    ExpectedNil,
    #[error("Expeced an OpCode in the code register")]
    ExpectedOpcode,
    #[error("Division by zero")]
    DivisionByZero,
    #[error("Trie to pop a Value from a register but didn't find a Cons")]
    FailedPop,
    #[error("Failed to read number from stdin")]
    StdinError,
}

#[cfg(test)]
mod machine_tests {
    use super::*;
    use crate::{
        lisp, lisp_one,
        runtime::{Runtime, RuntimeError},
    };

    fn eval(input: Value) -> Result<Value, RuntimeError> {
        let input = Rc::new(input);
        let program = Runtime::compile(&input)?;
        let result = Runtime::execute(&program)?;
        Ok(result.as_ref().clone())
    }

    #[test]
    fn test_machine_integer() {
        let input = lisp_one!("0").unwrap();
        let result = eval(input).unwrap();
        assert_eq!(result, Value::Integer(0));

        let input = lisp_one!("123").unwrap();
        let result = eval(input).unwrap();
        assert_eq!(result, Value::Integer(123));
    }

    #[test]
    fn test_machine_arithmetic() {
        let input = lisp_one!("(- (+ 1 2) 3)").unwrap();
        let result = eval(input).unwrap();
        assert_eq!(result, Value::Integer(0));

        let input = lisp_one!("(- 0 123)").unwrap();
        let result = eval(input).unwrap();
        assert_eq!(result, Value::Integer(-123));

        let input = lisp_one!("(/ (* 5 4) 2)").unwrap();
        let result = eval(input).unwrap();
        assert_eq!(result, Value::Integer(10));
    }

    #[test]
    fn test_comparison() {
        let input = lisp_one!("(eq 5 5)").unwrap();
        assert_eq!(eval(input).unwrap(), Value::Integer(1));

        let input = lisp_one!("(eq 5 6)").unwrap();
        assert_eq!(eval(input).unwrap(), Value::Integer(0));

        let input = lisp_one!("(< 5 6)").unwrap();
        assert_eq!(eval(input).unwrap(), Value::Integer(1));

        let input = lisp_one!("(> 5 6)").unwrap();
        assert_eq!(eval(input).unwrap(), Value::Integer(0));

        let input = lisp_one!("(> (- 0 8) 6)").unwrap();
        assert_eq!(eval(input).unwrap(), Value::Integer(0));
    }

    #[test]
    fn test_cons_car_cdr() {
        let input = lisp_one!("(car (cdr (cons 1 (2 . 3))))").unwrap();
        let result = eval(input).unwrap();
        assert_eq!(result, Value::Integer(2));
    }

    #[test]
    fn test_consp() {
        let input = lisp_one!("(consp (1 . 2))").unwrap();
        let result = eval(input).unwrap();
        assert_eq!(result, Value::Integer(1));

        let input = lisp_one!("(consp 5)").unwrap();
        let result = eval(input).unwrap();
        assert_eq!(result, Value::Integer(0));

        let input = lisp_one!("(consp nil)").unwrap();
        let result = eval(input).unwrap();
        assert_eq!(result, Value::Integer(0));
    }

    #[test]
    fn test_if_else() {
        let input = lisp_one!("(if 1 1 0)").unwrap();
        assert_eq!(eval(input).unwrap(), Value::Integer(1));

        let input = lisp_one!("(if 0 0 1)").unwrap();
        assert_eq!(eval(input).unwrap(), Value::Integer(1));
    }

    #[test]
    fn test_lambda_application() {
        let input = lisp_one!("((lambda (x y) (+ x y)) 3 2)").unwrap();
        let result = eval(input).unwrap();
        assert_eq!(result, Value::Integer(5));
    }

    #[test]
    fn test_let() {
        let input = lisp_one!("(let (x y) (3 2) (+ x y))").unwrap();
        let result = eval(input).unwrap();
        assert_eq!(result, Value::Integer(5));
    }

    #[test]
    fn test_nested_let() {
        let input = lisp_one!("(let (x) (3) (let (y) (2) (+ x y)))").unwrap();
        let result = eval(input).unwrap();
        assert_eq!(result, Value::Integer(5));
    }

    #[test]
    fn test_progn() {
        let input = lisp_one!("(progn 1 2 3)").unwrap();
        let result = eval(input).unwrap();
        assert_eq!(result, Value::Integer(3));
    }

    #[test]
    fn test_recursion() {
        let input = lisp_one!(
            "
            (letrec (fact)
                ((lambda (n)
                    (if (eq n 0)
                        1
                        (* n (fact (- n 1))))))
                (fact 5))
            "
        )
        .unwrap();

        let result = eval(input).unwrap();
        assert_eq!(result, Value::Integer(120));
    }

    #[test]
    fn test_defun_recursion() {
        let input = lisp!(
            "
            progn
            (defun fact (n) ( if (= n 0) 1 (* n (fact (- n 1))) ) )
            (fact 5)
            "
        )
        .unwrap();

        let result = eval(input).unwrap();
        assert_eq!(result, Value::Integer(120));
    }

    #[test]
    fn test_boolean_logic() {
        let input = lisp!(
            "
            progn
                (defun not (x) (if x nil t))
                (defun and (x y) (if x (if y t nil) nil))
                (defun or (x y) (if x t (if y t nil)))
                (and (not nil) (or nil t))
            "
        )
        .unwrap();

        let result = eval(input).unwrap();
        assert_eq!(result, Value::Integer(1));
    }

    #[test]
    fn test_predicates() {
        let input = lisp!(
            "
            progn
                (defun null (x) (eq x nil))
                (defun atom (x) (if (consp x) nil t))
                (if (atom 5) (if (atom (cons 1 2)) 0 1) 0)
            "
        )
        .unwrap();

        let result = eval(input).unwrap();
        assert_eq!(result, Value::Integer(1));
    }

    #[test]
    fn test_list_length() {
        let input = lisp!(
            "
            progn
                (defun null (x) (eq x nil))
                (defun length (x) (if (null x) 0 (+ 1 (length (cdr x)))))
                (length '(10 20 30 40 50))
            "
        )
        .unwrap();

        let result = eval(input).unwrap();
        assert_eq!(result, Value::Integer(5));
    }

    #[test]
    fn test_fibonacci() {
        let input = lisp!(
            "
            progn
                (defun fib (n)
                    (if (eq n 0)
                        1
                        (if (eq n 1)
                            1
                            (+ (fib (- n 1)) (fib (- n 2)))
                        )
                    )
                )

                (fib 6)
            "
        )
        .unwrap();

        let result = eval(input).unwrap();
        assert_eq!(result, Value::Integer(13));
    }
}
