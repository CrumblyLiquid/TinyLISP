use thiserror::Error;

use crate::{
    cons,
    lexer::{Lexer, Token},
    list, symbol,
    value::Value,
};

/// Parses string into a list of LISP Values
pub struct Parser<'s> {
    lexer: Lexer<'s>,
}

impl<'s> Parser<'s> {
    pub fn new(string: &'s str) -> Self {
        Parser {
            lexer: Lexer::new(string),
        }
    }

    /// Tries to match the exact Token given
    fn match_exact(&mut self, token: Token) -> Result<Token, ParserError> {
        match self.lexer.next() {
            None => Err(ParserError::Missing),
            Some(next_token) if next_token == token => Ok(next_token),
            next => Err(ParserError::Expected(token, next)),
        }
    }

    /// Advances the Lexer only if the Token supplied matches
    /// and returns if it matched (and thus advanced)
    fn match_if(&mut self, token: &Token) -> bool {
        match self.lexer.peek() {
            Some(next) if next == token => {
                self.lexer.next();
                true
            }
            _ => false,
        }
    }

    /// Parses a tinyLISP program
    pub fn parse_program(&mut self) -> Result<Value, ParserError> {
        let program = self.parse()?;
        Ok(cons!(symbol!("progn"), program))
    }

    /// Parses a tinyLISP program
    pub fn parse(&mut self) -> Result<Value, ParserError> {
        let mut nodes = Vec::new();

        while self.lexer.peek().is_some() {
            nodes.push(self.sexpr()?);
        }

        Ok(nodes.into())
    }

    /// Parses one S-Expression
    pub fn sexpr(&mut self) -> Result<Value, ParserError> {
        let token = self.lexer.next().ok_or(ParserError::Missing)?;

        let expr = match token {
            Token::Integer(i) => Value::Integer(i),
            Token::Symbol(s) => match s.as_ref() {
                // True
                "t" => Value::Integer(1),
                // Empty list
                "nil" => Value::Nil,
                _ => Value::Symbol(s),
            },
            Token::Tick => list!(symbol!("quote"), self.sexpr()?),
            Token::BracketLeft => self.list_body()?,
            t => return Err(ParserError::Unexpected(t)),
        };

        Ok(expr)
    }

    /// Parses the rest of list expression
    fn list_body(&mut self) -> Result<Value, ParserError> {
        // Special case for an empty list
        if self.match_if(&Token::BracketRight) {
            return Ok(Value::Nil);
        }

        // We know there's at least one item in this list
        let mut nodes = Vec::new();

        let first = self.sexpr()?;

        let next_token = self.lexer.peek().ok_or(ParserError::Missing)?;
        if next_token == &Token::Dot {
            // Cons shortcut: (first . second) -> (cons first second)
            self.match_exact(Token::Dot)?;
            // Expression after dot
            let second = self.sexpr()?;
            // Closing bracket
            self.match_exact(Token::BracketRight)?;

            return Ok(list!(symbol!("cons"), first, second));
        }

        // Rest of the items in the list
        nodes.push(first);

        while let Some(token) = self.lexer.peek()
            && token != &Token::BracketRight
        {
            nodes.push(self.sexpr()?);
        }

        self.match_exact(Token::BracketRight)?;

        Ok(nodes.into())
    }
}

/// Helper macro to parse any string into a Value
#[macro_export]
macro_rules! lisp {
    ($input:literal) => {{
        let mut parser = $crate::parser::Parser::new($input);
        parser.parse()
    }};

    ($fmt:literal, $($arg:tt)*) => {{
        let source = format!($fmt, $($arg)*);
        let mut parser = $crate::parser::Parser::new(&source);
        parser.parse()
    }};
}

#[macro_export]
macro_rules! lisp_one {
    ($input:literal) => {{
        let mut parser = $crate::parser::Parser::new($input);
        parser.sexpr()
    }};

    ($fmt:literal, $($arg:tt)*) => {{
        let source = format!($fmt, $($arg)*);
        let mut parser = $crate::parser::Parser::new(&source);
        parser.sexpr()
    }};
}

#[derive(Error, Debug, Clone, PartialEq, Eq)]
pub enum ParserError {
    #[error("Unexpected token: {0:?}")]
    Unexpected(Token),
    #[error("Expected {0:?} but got {1:?}")]
    Expected(Token, Option<Token>),
    #[error("Expected a token but didn't get one.")]
    Missing,
}

#[cfg(test)]
mod parser_tests {
    use super::*;
    use crate::list;

    #[test]
    fn test_integer() {
        let res = lisp!("123").unwrap();

        let expected = list!(Value::Integer(123));
        assert_eq!(res, expected);
    }

    #[test]
    fn test_special() {
        let res = lisp!("t nil eda").unwrap();
        let expected = list!(Value::Integer(1), Value::Nil, symbol!("eda"));
        assert_eq!(res, expected);
    }

    #[test]
    fn test_tick() {
        let res = lisp!("'eda").unwrap();
        let expected = list!(list!(symbol!("quote"), symbol!("eda")));
        assert_eq!(res, expected);
    }

    #[test]
    fn test_list() {
        let res = lisp!("(1 2 3)").unwrap();
        let expected = list!(list!(
            Value::Integer(1),
            Value::Integer(2),
            Value::Integer(3)
        ));
        assert_eq!(res, expected);
    }

    #[test]
    fn test_dot() {
        let res = lisp!("(1 . 2)").unwrap();
        let expected = list!(list!(symbol!("cons"), Value::Integer(1), Value::Integer(2)));
        assert_eq!(res, expected);
    }

    #[test]
    fn test_nested() {
        let res = lisp!("(defun square (x y) (* x y))").unwrap();
        let expected_body = list!(list!(
            symbol!("defun"),
            symbol!("square"),
            list!(symbol!("x"), symbol!("y")),
            list!(symbol!("*"), symbol!("x"), symbol!("y"))
        ));
        assert_eq!(res, expected_body);
    }

    #[test]
    fn test_empty() {
        let res = lisp!("").unwrap();
        let expected = list!();
        assert_eq!(res, expected);
    }

    #[test]
    fn test_missing_paren() {
        let res = lisp!("(1 2");
        match res {
            Err(ParserError::Missing) => {}
            r => panic!("Expected ParserError::Missing, got {:?}", r),
        }
    }
}
