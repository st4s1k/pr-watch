//! `prw writing check <file>...`: each sentence over 25 words, the AI tells of the unslop rules a program can find
//! (each with its line and the rule's id), each he, she, him, his, her, hers, himself or herself, and the reading grade of a text, by the writing-std skill's rules. A sentence ends at a full stop, a question mark or an exclamation mark, and at a blank line, a
//! heading, a list item or a table cell; a colon or a semicolon does not end it. Front matter, HTML comments, code
//! blocks, block quotes and URLs are skipped; a name in backticks and a quote count as one word each. Exit 0 when no
//! sentence is over the limit and no tell or pronoun is left, 1 while one is, 2 when a file cannot be read.
mod blocks;
mod check;
mod json;
mod plain;
mod sentences;
mod tells;

pub use check::Check;
