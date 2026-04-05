use std::rc::Rc;

use thiserror::Error;

use crate::{
    cons,
    secd::OpCode,
    value::{Value, ValueError},
};

#[macro_export]
macro_rules! err {
    ($args:expr) => {
        return Err($args)
    };
}

/// Represents the variables inside the environment
#[derive(Debug, Clone)]
struct Environment {
    map: Vec<Vec<String>>,
}

impl Environment {
    /// Create an empty environment
    pub fn new() -> Self {
        Self {
            map: vec![Vec::new()],
        }
    }

    /// Adds a new variable name to the current scope
    pub fn add(&mut self, name: &str) {
        self.map
            .last_mut()
            .expect("Environment map doesn't have a root environment")
            .push(name.to_string());
    }

    /// Add a new scope
    pub fn push(&mut self) {
        self.map.push(Vec::new());
    }

    /// Remove the current scope
    pub fn pop(&mut self) {
        self.map.pop();
    }

    /// Find the variable indexes inside the environment
    pub fn find(&self, name: &str) -> Option<(i64, i64)> {
        self.map
            .iter()
            .rev()
            .enumerate()
            .find_map(|(scope_index, scope)| {
                let var_index = scope
                    .iter()
                    .rev()
                    .enumerate()
                    .find_map(|(var_index, var)| (var == name).then_some(var_index));

                var_index.map(|var_index| {
                    (
                        i64::try_from(scope_index).expect("Scope index is too large for i64"),
                        i64::try_from(var_index).expect("Variable index is too large for i64"),
                    )
                })
            })
    }
}

type CompileResult = Result<(), CompileError>;

/// Compiler that compiles a given Lisp expression (as a Value)
/// into a Value representing code that can be
/// fed into the SECD VM
#[derive(Debug, Clone)]
pub struct Compiler {
    env: Environment,
    code: Vec<Rc<Value>>,
}

impl Compiler {
    pub fn new() -> Self {
        Self {
            env: Environment::new(),
            code: vec![Rc::new(Value::Nil)],
        }
    }

    /// Returns the result of the compilation
    pub fn finish(&self) -> Rc<Value> {
        self.code
            .last()
            .expect("Root code environment missing")
            .clone()
    }

    /// Adds a new Value to the top of the code stack
    fn add(&mut self, value: impl Into<Value>) {
        let extended_env = Rc::new(Value::Cons {
            car: Rc::new(value.into()).into(),
            cdr: self
                .code
                .last()
                .expect("Missing root code block")
                .clone()
                .into(),
        });

        let last_env = self.code.last_mut().expect("Missing root code block");
        *last_env = extended_env;
    }

    /// Adds a new Value wrapped in Rc to the top of the code stack
    fn add_rc(&mut self, value: impl Into<Rc<Value>>) {
        let extended_env = Rc::new(Value::Cons {
            car: value.into().into(),
            cdr: self
                .code
                .last()
                .expect("Missing root code block")
                .clone()
                .into(),
        });

        let last_env = self.code.last_mut().expect("Missing root code block");
        *last_env = extended_env;
    }

    /// Creates a basic block
    /// (well something that is somewhat similar to a basic block,
    /// it's used for compiling functions/closures/...)
    fn begin_block(&mut self) {
        self.code.push(Rc::new(Value::Nil));
    }

    /// End the basic block and insert it into
    /// the parent basic block
    fn end_block(&mut self) {
        let last = self.code.pop().expect("Missing root code block");
        self.add_rc(last);
    }

    /// Compile a Lisp expression into the SECD bytecode
    /// (a Value that can be consumed by the SECD VM)
    pub fn compile(&mut self, value: &Rc<Value>) -> CompileResult {
        match value.as_ref() {
            Value::Integer(int) => self.compile_integer(*int),
            Value::Symbol(symb) => self.compile_symbol(symb)?,
            Value::Cons { car, cdr } => {
                self.compile_cons(&car.borrow().clone(), &cdr.borrow().clone())?;
            }
            Value::Nil => self.compile_nil(),
            Value::Op(_) => err!(CompileError::OpCodeCompilation),
        }

        Ok(())
    }

    fn compile_integer(&mut self, num: i64) {
        self.add(num);
        self.add(OpCode::LDC);
    }

    fn compile_symbol(&mut self, symbol: &str) -> CompileResult {
        let (i1, i2) = self
            .env
            .find(symbol)
            .ok_or_else(|| CompileError::UnknownVariable(symbol.to_string()))?;

        self.add(cons!(i1, i2));
        self.add(OpCode::LD);
        Ok(())
    }

    fn compile_cons(&mut self, car: &Rc<Value>, cdr: &Rc<Value>) -> CompileResult {
        if let Value::Symbol(symbol) = car.as_ref() {
            // Cons starts with a symbol so it's either
            //  - a keyword
            //  - a function call
            self.compile_cons_symbol(symbol, cdr)
        } else {
            // Probably a lambda call
            self.add(OpCode::AP);
            self.compile(car)?;
            self.compile_args(cdr)
        }
    }

    fn compile_cons_symbol(&mut self, symbol: &String, cdr: &Rc<Value>) -> CompileResult {
        match symbol.as_ref() {
            "quote" => self.compile_quote(cdr)?,
            "cons" => self.compile_binary(OpCode::CONS, cdr)?,
            "car" => self.compile_unary(OpCode::CAR, cdr)?,
            "cdr" => self.compile_unary(OpCode::CDR, cdr)?,
            "consp" => self.compile_unary(OpCode::CONSP, cdr)?,
            "+" => self.compile_binary(OpCode::ADD, cdr)?,
            "-" => self.compile_binary(OpCode::SUB, cdr)?,
            "*" => self.compile_binary(OpCode::MUL, cdr)?,
            "/" => self.compile_binary(OpCode::DIV, cdr)?,
            "eq" | "=" => self.compile_binary(OpCode::EQ, cdr)?,
            "<" => self.compile_binary(OpCode::LT, cdr)?,
            ">" => self.compile_binary(OpCode::GT, cdr)?,
            "print" => self.compile_print(cdr)?,
            "read" => self.add(OpCode::READ),
            "progn" => self.compile_progn(cdr)?,
            "if" => self.compile_if(cdr)?,
            "lambda" => self.compile_lambda(cdr)?,
            "apply" => self.compile_apply(cdr)?,
            "defun" => self.compile_defun(cdr)?,
            "let" => self.compile_let(cdr)?,
            "letrec" => self.compile_letrec(cdr)?,
            _ => {
                self.add(OpCode::AP);
                self.compile_symbol(symbol)?;
                self.compile_args(cdr)?;
            }
        }

        Ok(())
    }

    fn compile_quote(&mut self, args: &Rc<Value>) -> CompileResult {
        // TODO: Nicer?
        let arg = if let Value::Cons { car, cdr } = args.as_ref() {
            assert_eq!(cdr.borrow().as_ref(), &Value::Nil);
            car
        } else {
            err!(CompileError::ValueError(ValueError::Cons))
        };

        self.add_rc(arg.borrow().clone());
        self.add(OpCode::LDC);

        Ok(())
    }

    const fn check_args<T>(args: &[T], num: usize) -> CompileResult {
        if args.len() != num {
            err!(CompileError::WrongArgCount {
                expected: num,
                given: args.len()
            })
        }

        Ok(())
    }

    fn compile_print(&mut self, args: &Rc<Value>) -> CompileResult {
        let args: Vec<Rc<Value>> = args.as_ref().into();
        Self::check_args(&args, 1)?;

        // print expression returns Nil
        // since it has to return something
        // for progn to work correctly
        self.add(OpCode::NIL);
        self.add(OpCode::PRINT);
        self.compile(&args[0])?;
        Ok(())
    }

    fn compile_unary(&mut self, opcode: OpCode, args: &Rc<Value>) -> CompileResult {
        let args: Vec<Rc<Value>> = args.as_ref().into();
        Self::check_args(&args, 1)?;

        self.add(opcode);
        self.compile(&args[0])?;
        Ok(())
    }

    fn compile_binary(&mut self, opcode: OpCode, args: &Rc<Value>) -> CompileResult {
        let args: Vec<Rc<Value>> = args.as_ref().into();
        Self::check_args(&args, 2)?;

        self.add(opcode);
        self.compile(&args[0])?;
        self.compile(&args[1])?;
        Ok(())
    }

    fn compile_progn(&mut self, args: &Rc<Value>) -> CompileResult {
        let args: Vec<Rc<Value>> = args.as_ref().into();

        let mut expressions: Vec<Vec<Rc<Value>>> = Vec::with_capacity(args.len());

        for arg in &args {
            self.begin_block();
            self.compile(arg)?;

            // We have to compile in this order but insert the
            // required code in the reverse order
            let last = self.code.pop().expect("Root code block missing");
            expressions.push(last.as_ref().into());
        }

        for (i, expr) in expressions.iter().rev().enumerate() {
            if i != 0 {
                self.add(OpCode::POP);
            }

            for value in expr.iter().rev() {
                self.add_rc(value.clone());
            }
        }

        Ok(())
    }

    fn compile_if(&mut self, args: &Rc<Value>) -> CompileResult {
        let args: Vec<Rc<Value>> = args.as_ref().into();
        Self::check_args(&args, 3)?;

        self.begin_block();
        self.add(OpCode::JOIN);
        self.compile(&args[2])?;
        self.end_block();

        self.begin_block();
        self.add(OpCode::JOIN);
        self.compile(&args[1])?;
        self.end_block();

        self.add(OpCode::SEL);
        self.compile(&args[0])?;

        Ok(())
    }

    fn compile_closure(&mut self, args: &Rc<Value>, body: &Rc<Value>) -> CompileResult {
        self.env.push(); // Start of lambda environment
        for arg in args.as_ref() {
            let name: &String = arg.as_ref().try_into()?;
            self.env.add(name);
        }

        self.begin_block();
        self.add(OpCode::RTN);
        self.compile(body)?;
        self.end_block();

        self.env.pop(); // End of lambda environment

        self.add(OpCode::LDF);

        Ok(())
    }

    fn compile_lambda(&mut self, args: &Rc<Value>) -> CompileResult {
        let args: Vec<Rc<Value>> = args.as_ref().into();
        Self::check_args(&args, 2)?;

        self.compile_closure(&args[0], &args[1])?;
        Ok(())
    }

    fn compile_args(&mut self, args: &Rc<Value>) -> CompileResult {
        let args: Vec<Rc<Value>> = args.as_ref().into();

        for arg in args.iter().rev() {
            self.add(OpCode::CONS);
            self.compile(arg)?;
        }
        self.add(OpCode::NIL);

        Ok(())
    }

    fn compile_apply(&mut self, args: &Rc<Value>) -> CompileResult {
        let args: Vec<Rc<Value>> = args.as_ref().into();
        Self::check_args(&args, 2)?;

        let function = &args[0];
        let args = &args[1];

        self.add(OpCode::AP);
        self.compile(function)?;
        self.compile_args(args)?;

        Ok(())
    }

    fn compile_defun(&mut self, args: &Rc<Value>) -> CompileResult {
        if self.env.map.len() > 1 {
            err!(CompileError::LocalDefun)
        }

        let args: Vec<Rc<Value>> = args.as_ref().into_iter().collect();
        Self::check_args(&args, 3)?;

        let name: &String = args[0].as_ref().try_into()?;
        self.env.add(name);

        self.add(OpCode::NIL);
        self.add(OpCode::DEFUN);
        self.compile_closure(&args[1], &args[2])?;
        Ok(())
    }

    fn compile_let(&mut self, args: &Rc<Value>) -> CompileResult {
        let args: Vec<Rc<Value>> = args.as_ref().into_iter().collect();
        Self::check_args(&args, 3)?;

        let arg_names = &args[0];
        let arg_values = &args[1];
        let body = &args[2];

        self.add(OpCode::AP);
        self.compile_closure(arg_names, body)?;
        self.compile_args(arg_values)?;

        Ok(())
    }

    fn compile_letrec(&mut self, args: &Rc<Value>) -> CompileResult {
        let args: Vec<Rc<Value>> = args.as_ref().into_iter().collect();
        Self::check_args(&args, 3)?;

        let arg_names = &args[0];
        let arg_values = &args[1];
        let body = &args[2];

        self.env.push();
        for arg in arg_names.as_ref() {
            let name: &String = arg.as_ref().try_into()?;
            self.env.add(name);
        }

        self.add(OpCode::RAP);
        self.compile_closure(arg_names, body)?;
        self.compile_args(arg_values)?;
        self.env.pop();
        self.add(OpCode::DUM);

        Ok(())
    }

    fn compile_nil(&mut self) {
        self.add(OpCode::NIL);
    }
}

#[derive(Error, Debug, Clone, PartialEq, Eq)]
pub enum CompileError {
    #[error("Unknown variable {}", .0)]
    UnknownVariable(String),
    #[error("Wrong number of arguments! Expected {expected} but gotten {given}")]
    WrongArgCount { expected: usize, given: usize },
    #[error("Tried to compile an OpCode!")]
    OpCodeCompilation,
    #[error("Tried to use non-global defun!")]
    LocalDefun,
    #[error("Tried to acces the wrong value type")]
    ValueError(#[from] ValueError),
}

#[cfg(test)]
mod compiler_tests {
    use super::*;
    use crate::{cons, lisp_one, list, symbol};

    fn compile_input(input: Value) -> Result<Value, CompileError> {
        let mut compiler = Compiler::new();
        let rc = Rc::new(input);
        compiler.compile(&rc)?;
        Ok(compiler.finish().as_ref().clone())
    }

    #[test]
    fn test_integer() {
        let input = lisp_one!("5").unwrap();
        let compiled = compile_input(input).unwrap();

        let expected = list!(OpCode::LDC, 5);

        assert_eq!(compiled, expected);
    }

    #[test]
    fn test_binary_op_add() {
        let input = lisp_one!("(+ 1 2)").unwrap();
        let compiled = compile_input(input).unwrap();

        let expected = list!(OpCode::LDC, 2, OpCode::LDC, 1, OpCode::ADD);

        assert_eq!(compiled, expected);
    }

    #[test]
    fn test_binary_op_nested() {
        let input = lisp_one!("(- (+ 1 2) 3)").unwrap();
        let compiled = compile_input(input).unwrap();

        let expected = list!(
            OpCode::LDC,
            3,
            OpCode::LDC,
            2,
            OpCode::LDC,
            1,
            OpCode::ADD,
            OpCode::SUB,
        );

        assert_eq!(compiled, expected);
    }

    #[test]
    fn test_symbol_lookup() {
        let input = symbol!("b");
        let rc = Rc::new(input);

        let mut compiler = Compiler::new();
        compiler.env.add("a");
        compiler.env.add("b");
        compiler.compile(&rc).unwrap();

        let expected = list!(OpCode::LD, cons!(0, 0));
        assert_eq!(compiler.finish(), expected.into());
    }

    #[test]
    fn test_symbol_lookup_nested_scope() {
        let input = symbol!("x");
        let rc = Rc::new(input);

        let mut compiler = Compiler::new();
        compiler.env.add("x");
        compiler.env.push();
        compiler.env.add("y");
        compiler.env.add("z");

        compiler.compile(&rc).unwrap();

        let expected = list!(OpCode::LD, cons!(1, 0));
        assert_eq!(compiler.finish(), expected.into());
    }

    #[test]
    fn test_quote() {
        let quoted = list!(1, 2);
        let input = list!(symbol!("quote"), quoted.clone());

        let compiled = compile_input(input).unwrap();

        let expected = list!(OpCode::LDC, quoted);
        assert_eq!(compiled, expected);
    }

    #[test]
    fn test_cons_primitive() {
        let input = lisp_one!("(cons 1 2)").unwrap();
        let compiled = compile_input(input).unwrap();

        let expected = list!(OpCode::LDC, 2, OpCode::LDC, 1, OpCode::CONS);
        assert_eq!(compiled, expected);
    }

    #[test]
    fn test_print() {
        let input = lisp_one!("(print 12)").unwrap();
        let compiled = compile_input(input).unwrap();

        let expected = list!(OpCode::LDC, 12, OpCode::PRINT, OpCode::NIL);
        assert_eq!(compiled, expected);
    }

    #[test]
    fn test_complex_cons() {
        let input = lisp_one!("(cons 1 (- (* 2 3) 4))").unwrap();
        let compiled = compile_input(input).unwrap();

        let expected = list!(
            OpCode::LDC,
            4,
            OpCode::LDC,
            3,
            OpCode::LDC,
            2,
            OpCode::MUL,
            OpCode::SUB,
            OpCode::LDC,
            1,
            OpCode::CONS
        );

        assert_eq!(compiled, expected);
    }

    #[test]
    fn test_if() {
        let input = lisp_one!("(if 0 1 2)").unwrap();
        let compiled = compile_input(input).unwrap();

        let then_branch = list!(OpCode::LDC, 1, OpCode::JOIN);
        let else_branch = list!(OpCode::LDC, 2, OpCode::JOIN);

        let expected = list!(OpCode::LDC, 0, OpCode::SEL, then_branch, else_branch);
        assert_eq!(compiled, expected);
    }

    #[test]
    fn test_lambda() {
        // (lambda (args) body)
        let input = lisp_one!("(lambda (x y) (+ x y))").unwrap();
        let compiled = compile_input(input).unwrap();

        let body_code = list!(
            OpCode::LD,
            cons!(0, 0), // LD y
            OpCode::LD,
            cons!(0, 1), // LD x
            OpCode::ADD,
            OpCode::RTN
        );

        let expected = list!(OpCode::LDF, body_code);

        assert_eq!(compiled, expected);
    }

    #[test]
    fn test_let() {
        // (let (names) (values) body)
        let input = lisp_one!("(let (x y) (1 2) (+ x y))").unwrap();
        let compiled = compile_input(input).unwrap();

        let body_code = list!(
            OpCode::LD,
            cons!(0, 0), // LD y
            OpCode::LD,
            cons!(0, 1), // LD x
            OpCode::ADD,
            OpCode::RTN
        );

        let expected = list!(
            OpCode::NIL,
            OpCode::LDC,
            1,
            OpCode::CONS,
            OpCode::LDC,
            2,
            OpCode::CONS,
            OpCode::LDF,
            body_code,
            OpCode::AP
        );

        assert_eq!(compiled, expected);
    }

    #[test]
    fn test_defun() {
        // (defun name (args) body)
        let input = lisp_one!("(defun cadr (lst) (car (cdr lst)))").unwrap();
        let compiled = compile_input(input).unwrap();

        let function_body = list!(
            OpCode::LD,
            cons!(0, 0), // LD lst
            OpCode::CDR,
            OpCode::CAR,
            OpCode::RTN
        );

        let expected = list!(OpCode::LDF, function_body, OpCode::DEFUN, OpCode::NIL);

        assert_eq!(compiled, expected);
    }

    #[test]
    fn test_progn() {
        let input = lisp_one!("(progn (+ 1 2) 4)").unwrap();
        let compiled = compile_input(input).unwrap();

        let expected = list!(
            OpCode::LDC,
            2,
            OpCode::LDC,
            1,
            OpCode::ADD,
            OpCode::POP,
            OpCode::LDC,
            4
        );

        assert_eq!(compiled, expected);
    }

    #[test]
    fn test_letrec_factorial() {
        let input = lisp_one!(
            "
            (letrec
                (fact)
                ((lambda (n) (if (eq n 0) 1 (* n (fact (- n 1))))))
                (fact 10)
            )
        "
        )
        .unwrap();

        let compiled = compile_input(input).unwrap();

        let then_branch = list!(OpCode::LDC, 1, OpCode::JOIN);
        let else_branch = list!(
            OpCode::NIL,
            OpCode::LDC,
            1,
            OpCode::LD,
            cons!(0, 0), // LD n
            OpCode::SUB,
            OpCode::CONS,
            OpCode::LD,
            cons!(1, 0), // LD fact (outer environment where the reference to lambda is defined)
            OpCode::AP,
            OpCode::LD,
            cons!(0, 0), // LD n
            OpCode::MUL,
            OpCode::JOIN
        );

        let lambda_body = list!(
            OpCode::LDC,
            0,
            OpCode::LD,
            cons!(0, 0), // LD n (we're in the lambda environment)
            OpCode::EQ,
            OpCode::SEL,
            then_branch,
            else_branch,
            OpCode::RTN
        );

        let letrec_body = list!(
            OpCode::NIL,
            OpCode::LDC,
            10,
            OpCode::CONS,
            OpCode::LD,
            cons!(0, 0), // LD fact (we're in the letrec environment)
            OpCode::AP,
            OpCode::RTN
        );

        let expected = list!(
            OpCode::DUM,
            OpCode::NIL,
            OpCode::LDF,
            lambda_body,
            OpCode::CONS,
            OpCode::LDF,
            letrec_body,
            OpCode::RAP
        );

        assert_eq!(compiled, expected);
    }
}
