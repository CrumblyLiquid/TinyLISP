use crate::scanner::Scanner;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Token {
    BracketLeft,
    BracketRight,
    Integer(i64),
    Symbol(String),
    Comment(String),
    Tick,
    Dot,
}

/// Processes the input stream into specific lexical Tokens
pub struct Lexer<'s> {
    scanner: Scanner<'s>,
    lookahead: Option<Token>,
    pub skip_comments: bool,
}

impl<'s> Lexer<'s> {
    pub fn new(string: &'s str) -> Self {
        Lexer {
            scanner: Scanner::new(string),
            lookahead: None,
            skip_comments: true,
        }
    }

    /// Gives the next Token (if available)
    /// from the input stream
    pub fn next(&mut self) -> Option<Token> {
        if let Some(token) = self.lookahead.take() {
            return Some(token);
        }

        // Skip whitespaces
        self.scanner.eat_whitespace();

        // Skip comments
        while self.skip_comments && self.scanner.eat_if_c(';') {
            self.scanner.eat_line();
            self.scanner.eat_whitespace();
        }

        // This is kinda weird as I don't use the character match
        // itself but if I matched `self.scanner.next()`
        // I would have to join the first character and the rest
        // for the Symbol option which is more inefficient (I think?)
        match self.scanner.peek()? {
            _ if self.scanner.eat_if_c('(') => Some(Token::BracketLeft),
            _ if self.scanner.eat_if_c(')') => Some(Token::BracketRight),
            _ if self.scanner.eat_if_c('\'') => Some(Token::Tick),
            _ if self.scanner.eat_if_c('.') => Some(Token::Dot),
            // Comments
            _ if !self.skip_comments && self.scanner.eat_if_c(';') => {
                Some(Token::Comment(self.scanner.eat_line()))
            }
            // Integers
            c if c.is_ascii_digit() => Some(Token::Integer(
                self.scanner
                    .eat_while(|c| c.is_ascii_digit())
                    .parse::<i64>()
                    .expect("Failed to parse a number from only ascii digits"),
            )),
            // Symbols
            // Assuming that a symbol can be basically anything
            // as tinyLISP doesn't provide any formal grammar def   inition
            // so I'm just making it up as I go
            _ => Some(Token::Symbol(
                self.scanner
                    .eat_until(|c| c.is_whitespace() || "()\'.;".contains(c)),
            )),
        }
    }

    /// Peek at the next Token without consuming it
    pub fn peek(&mut self) -> Option<&Token> {
        if self.lookahead.is_none() {
            self.lookahead = self.next();
        }

        self.lookahead.as_ref()
    }
}
