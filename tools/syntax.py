"""The one junebug syntax: the literals of grammar/syntax.ebnf, spelled as written. `lex` stays empty in the
language itself. the token experiments pass an alternative `lex` to the formatter to price other spellings
(experiments/tokens.py); nothing else changes it."""

ENGLISH = {"indent": "  ", "comment": "--", "tight": False, "lex": {}}


def spell(syntax, lit):
    return syntax["lex"].get(lit, lit)
