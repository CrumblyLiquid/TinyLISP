use std::{iter::Peekable, str::Chars};

pub struct Scanner<'s> {
    iter: Peekable<Chars<'s>>,
}

impl<'s> Scanner<'s> {
    pub fn new(string: &'s str) -> Self {
        Scanner {
            iter: string.chars().peekable(),
        }
    }

    /// Peek at the next character without consuming it
    pub fn peek(&mut self) -> Option<char> {
        self.iter.peek().copied()
    }

    /// Get the next character while consuming it
    pub fn next(&mut self) -> Option<char> {
        self.iter.next()
    }

    /// Consume the next character only if it matches
    /// our predicate
    pub fn eat_if(&mut self, pred: impl Fn(char) -> bool) -> bool {
        if let Some(c) = self.peek()
            && pred(c)
        {
            self.iter.next();
            true
        } else {
            false
        }
    }

    /// Consume the next character only if it matches
    /// the one we specified
    pub fn eat_if_c(&mut self, c: char) -> bool {
        self.eat_if(|g| g == c)
    }

    /// Eat characters while the predicate is true
    pub fn eat_while(&mut self, pred: impl Fn(char) -> bool) -> String {
        let mut eaten = String::new();

        while let Some(c) = self.peek()
            && pred(c)
        {
            eaten.push(c);
            self.next();
        }

        eaten
    }

    /// Eat characters until the predicate no longer is true
    /// (the character that doesn't match the predicate won't be eaten)
    pub fn eat_until(&mut self, pred: impl Fn(char) -> bool) -> String {
        self.eat_while(|c| !pred(c))
    }

    /// Eat character until it matches one with the predicate
    /// It includes the last character too
    pub fn eat_to(&mut self, pred: impl Fn(char) -> bool) -> String {
        let mut eaten = String::new();

        while let Some(c) = self.peek() {
            eaten.push(c);
            self.next();
            if pred(c) {
                break;
            }
        }

        eaten
    }

    /// Eats all whitespaces
    pub fn eat_whitespace(&mut self) {
        self.eat_while(char::is_whitespace);
    }

    /// Eats to the end of the line
    pub fn eat_line(&mut self) -> String {
        self.eat_to(|c| c == '\n')
    }
}
