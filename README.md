# TinyLISP Interpreter

TinyLISP is an implementation of a very small Lisp-like language.

## Features

- Translation and interpretation of basic TinyLISP constructs
- Support for all basic SECD instructions
- Support for the recursive application instruction (`RAP`)

## Libraries Used

The entire program is written in [Rust](https://rust-lang.org/)
and uses the [clap](https://docs.rs/clap/latest/clap/) library
for CLI handling
and [thiserror](https://docs.rs/thiserror/latest/thiserror/)
for simplifying internal error management.

## Compilation

The program uses the [`cargo`](https://doc.rust-lang.org/cargo/)
utility for compiling, testing, and running.

It can be compiled using `cargo build` or `cargo build --release`.
The result can then be found in `target/{debug,release}`
under the name `tinylisp`.

## Running

The program can process input either from standard input
or from a file using the `-f`/`--file` flag.

The program can operate in 3 modes:

- Parse
    - `tinylisp parse ...`
    - Parses the input into a Value and effectively displays the program's AST
- Compile
    - `tinylisp compile ...`
    - Compiles the input into a Value whose contents represent bytecode for the SECD virtual machine
- Run
    - `tinylisp run ...`
    - Runs the given program and after execution finishes, prints the value on top of the stack

*Note:
Value is a structure used to represent everything in the program
(from the program's AST to the internal state of the SECD VM registers)*

*Note 2:
The program can be run either directly
or indirectly via `cargo run -- ...` — e.g. `cargo run -- run -f tests/temp.rl`*

## Testing

All tests are run collectively using
`cargo test` or `cargo test <specific test name>`.
