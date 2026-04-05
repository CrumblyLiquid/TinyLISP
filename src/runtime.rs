use std::rc::Rc;

use thiserror::Error;

use crate::{
    compiler::{CompileError, Compiler},
    parser::{Parser, ParserError},
    secd::{SecdError, SecdMachine},
    value::Value,
};

pub struct Runtime {}

impl Runtime {
    /// Parse the program into a Lisp Value
    pub fn parse(program: &str) -> Result<Rc<Value>, RuntimeError> {
        let mut parser = Parser::new(program);
        let parsed_program = parser.parse_program()?;
        Ok(parsed_program.into())
    }

    /// Compile the program into a Lisp Value
    pub fn compile(program: &Rc<Value>) -> Result<Rc<Value>, RuntimeError> {
        let mut compiler = Compiler::new();
        compiler.compile(program)?;

        Ok(compiler.finish())
    }

    /// Execute the compiled program and return the top value from the stack
    /// as its result
    pub fn execute(program: &Rc<Value>) -> Result<Rc<Value>, RuntimeError> {
        let mut machine = SecdMachine::new(program);
        machine.run()?;

        let result = machine.result().ok_or(RuntimeError::NoResult)?;
        Ok(result)
    }

    /// Try to run a `TinyLISP` program
    pub fn run(program: &str) -> Result<Rc<Value>, RuntimeError> {
        let parsed = Self::parse(program)?;
        let compiled = Self::compile(&parsed)?;
        let result = Self::execute(&compiled)?;
        Ok(result)
    }
}

#[derive(Error, Debug)]
pub enum RuntimeError {
    #[error("Parsing error: {}", .0)]
    Parser(#[from] ParserError),
    #[error("Compiling error: {}", .0)]
    Compiler(#[from] CompileError),
    #[error("Secd execution error: {}", .0)]
    Secd(#[from] SecdError),
    #[error("No result has been returned!")]
    NoResult,
}
