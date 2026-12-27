//! What Python says when a program cannot be read, in its own words: the AI reads them.

use super::{
    ast::{Constant, E, Ex, Than},
    make::{Act, Got, e, many},
    parse::{Parser, Read},
    text,
};

type Gives = Read<Option<Got>>;

#[derive(Clone, Copy, PartialEq)]
enum Target {
    Star,
    For,
    Delete,
}

/// The first part of a target that is none.
fn no_target(one: &E, what: Target) -> Option<E> {
    match &one.what {
        Ex::List(all) | Ex::Tuple(all) => all.iter().find_map(|one| no_target(one, what)),
        Ex::Starred(_) if what == Target::Delete => Some(one.clone()),
        Ex::Starred(inner) => no_target(inner, what),
        Ex::Compare(first, more) if what == Target::For => match more.first() {
            Some((Than::In, _)) => no_target(first, what),
            _ => None,
        },
        Ex::Name(_) | Ex::Subscript(..) | Ex::Attribute(..) => None,
        _ => Some(one.clone()),
    }
}

fn target(p: &Parser, got: &Got, what: Target) -> Gives {
    let Some(one) = no_target(&e(got), what) else {
        return Ok(None);
    };
    let how = if what == Target::Delete {
        "delete"
    } else {
        "assign to"
    };
    p.wrong(one.line, format!("cannot {how} {}", one.called()))
}

/// Nothing stands in the block of this statement.
fn indent(p: &Parser, got: &Got, what: &str) -> Gives {
    let line = p.line(got);
    p.wrong_last(format!(
        "expected an indented block after {what} on line {line}"
    ))
}

/// A complaint about the word that comes next.
fn next(p: &mut Parser, why: &str) -> Gives {
    p.fill()?;
    p.wrong(p.tokens[p.mark].line, why)
}

fn is_old_command(got: &Got) -> bool {
    matches!(got, Got::E(one) if matches!(&one.what, Ex::Name(name) if matches!(&**name, "print" | "exec")))
}

fn number(p: &mut Parser, start: usize, g: &[Got], real: bool) -> Gives {
    let said = p.said(&g[0]);
    let n = text::number(p, &said)?;
    if matches!(n, Constant::Imaginary(_)) == real {
        let what = if real { "real" } else { "imaginary" };
        return p.wrong(
            p.tokens[start].line,
            format!("{what} number required in complex literal"),
        );
    }
    Ok(Some(Got::Yes))
}

pub fn real(p: &mut Parser, start: usize, g: &[Got]) -> Gives {
    number(p, start, g, true)
}

pub fn imaginary(p: &mut Parser, start: usize, g: &[Got]) -> Gives {
    number(p, start, g, false)
}

/// A complaint about the first thing that has a name.
macro_rules! at {
    ($why:expr) => {
        |p, _, g| p.wrong(p.line(&g[0]), $why)
    };
}

macro_rules! last {
    ($why:expr) => {
        |p, _, _| p.wrong_last($why)
    };
}

macro_rules! next {
    ($why:expr) => {
        |p, _, _| next(p, $why)
    };
}

macro_rules! block {
    ($what:expr) => {
        |p, _, g| indent(p, &g[0], $what)
    };
}

pub fn act(name: &str) -> Act {
    match name {
        "bad_comma" => |p, _, g| {
            if is_old_command(&g[0]) || p.tokens[p.mark - 1].level == 0 {
                return Ok(None);
            }
            p.wrong(
                p.line(&g[0]),
                "invalid syntax. Perhaps you forgot a comma?",
            )
        },
        "bad_print" => |p, _, g| {
            let name = p.said(&g[0]);
            if !matches!(&*name, "print" | "exec") {
                return Ok(None);
            }
            p.wrong(
                p.line(&g[0]),
                format!("Missing parentheses in call to '{name}'. Did you mean {name}(...)?"),
            )
        },
        "bad_else" => at!("expected 'else' after 'if' expression"),
        "bad_lambda_in_text" => {
            at!("f-string: lambda expressions are not allowed without parentheses")
        }
        "bad_maybe_equal" => {
            at!("invalid syntax. Maybe you meant '==' or ':=' instead of '='?")
        }
        "bad_walrus" => |p, _, g| {
            let one = e(&g[0]);
            let what = one.called();
            p.wrong(
                one.line,
                format!("cannot use assignment expressions with {what}"),
            )
        },
        "bad_assign_here" => |p, _, g| {
            let one = e(&g[0]);
            p.wrong(
                one.line,
                format!(
                    "cannot assign to {} here. Maybe you meant '==' instead of '='?",
                    one.called()
                ),
            )
        },
        "bad_assign_word" => |p, _, g| {
            let word = p.said(&g[0]);
            p.wrong(p.line(&g[0]), format!("cannot assign to {word}"))
        },
        "bad_keyword" => {
            at!("expression cannot contain assignment, perhaps you meant \"==\"?")
        }
        "bad_assign_unpacking" => at!("cannot assign to keyword argument unpacking"),
        "bad_assign_star" => at!("cannot assign to iterable argument unpacking"),
        "bad_unpacking_order" => |p, _, g| {
            p.wrong(
                p.line(&g[g.len() - 1]),
                "iterable argument unpacking follows keyword argument unpacking",
            )
        },
        "bad_order" => |p, _, g| {
            let Got::Args(all) = &g[0] else {
                return Ok(None);
            };
            let more = if all.1.iter().any(|one| one.name.is_none()) {
                " unpacking"
            } else {
                ""
            };
            p.wrong_last(format!(
                "positional argument follows keyword argument{more}"
            ))
        },
        "bad_gen" => at!("Generator expression must be parenthesized"),
        "bad_gen_in_call" => |p, _, g| {
            let Got::Args(all) = &g[0] else {
                return Ok(None);
            };
            match &all.0[..] {
                [_, .., last] => {
                    p.wrong(last.line, "Generator expression must be parenthesized")
                }
                _ => Ok(None),
            }
        },
        "bad_annotated" => |p, _, g| {
            let one = e(&g[0]);
            let what = one.called();
            p.wrong(
                one.line,
                format!("only single target (not {what}) can be annotated"),
            )
        },
        "bad_annotated_tuple" => at!("only single target (not tuple) can be annotated"),
        "bad_annotation" => at!("illegal target for annotation"),
        "bad_target" => |p, _, g| target(p, &g[0], Target::Star),
        "bad_for_target" => |p, _, g| target(p, &g[0], Target::For),
        "bad_delete" => |p, _, g| target(p, &g[0], Target::Delete),
        "bad_target_yield" => at!("assignment to yield expression not possible"),
        "bad_augmented" => |p, _, g| {
            let one = e(&g[0]);
            let what = one.called();
            p.wrong(
                one.line,
                format!("'{what}' is an illegal expression for augmented assignment"),
            )
        },
        "bad_star_in_comprehension" => {
            at!("iterable unpacking cannot be used in comprehension")
        }
        "bad_parentheses" => {
            at!("did you forget parentheses around the comprehension target?")
        }
        "bad_dict_comprehension" => at!("dict unpacking cannot be used in dict comprehension"),
        "bad_slash_first" => at!("at least one argument must precede /"),
        "bad_slash_twice" => at!("/ may appear only once"),
        "bad_slash_late" => at!("/ must be ahead of *"),
        "bad_slash_star" => at!("expected comma between / and *"),
        "bad_no_default" => {
            at!("parameter without a default follows parameter with a default")
        }
        "bad_parenthesized" => at!("Function parameters cannot be parenthesized"),
        "bad_parenthesized_lambda" => {
            at!("Lambda expression parameters cannot be parenthesized")
        }
        "bad_no_value" => at!("expected default value expression"),
        "bad_bare_star" | "bad_bare_star_lambda" => at!("named arguments must follow bare *"),
        "bad_star_default" => at!("var-positional argument cannot have default value"),
        "bad_star_twice" => at!("* argument may appear only once"),
        "bad_kwds_default" => at!("var-keyword argument cannot have default value"),
        "bad_after_kwds" => at!("arguments cannot follow var-keyword argument"),
        "bad_no_in" => last!("'in' expected after for-loop variables"),
        "bad_star_here" => at!("cannot use starred expression here"),
        "bad_double_star_here" => at!("cannot use double starred expression here"),
        "bad_import_from" => at!("Did you mean to use 'from ... import ...' instead?"),
        "bad_import_nothing" => at!("Expected one or more names after 'import'"),
        "bad_import_comma" => {
            last!("trailing comma not allowed without surrounding parentheses")
        }
        "bad_colon" => last!("expected ':'"),
        "bad_block" => last!("expected an indented block"),
        "bad_no_except" => last!("expected 'except' or 'finally' block"),
        "bad_except_mix" => {
            at!("cannot have both 'except' and 'except*' on the same 'try'")
        }
        "bad_except_tuple" => at!("multiple exception types must be parenthesized"),
        "bad_except_nothing" => last!("expected one or more exception types"),
        "bad_wildcard" => at!("cannot use '_' as a target"),
        "bad_pattern_target" => |p, _, g| {
            let one = e(&g[0]);
            let what = one.called();
            p.wrong(one.line, format!("cannot use {what} as pattern target"))
        },
        "bad_pattern_order" => last!("positional patterns follow keyword patterns"),
        "bad_no_type" => at!("Type parameter list cannot be empty"),
        "bad_bound_tuple" => |p, _, g| bound(p, g, "TypeVarTuple"),
        "bad_bound_spec" => |p, _, g| bound(p, g, "ParamSpec"),
        "bad_star_value" => at!("cannot use a starred expression in a dictionary value"),
        "bad_no_dict_value" => at!("expression expected after dictionary key and ':'"),
        "bad_no_dict_colon" => at!("':' expected after dictionary key"),
        "bad_text_empty" => |p, _, g| {
            let sign = p.said(&g[0]);
            p.wrong(
                p.line(&g[0]),
                format!("f-string: valid expression required before '{sign}'"),
            )
        },
        "bad_text_expression" => next!("f-string: expecting a valid expression after '{'"),
        "bad_text_behind" => next!("f-string: expecting '=', or '!', or ':', or '}'"),
        "bad_text_behind_equal" => next!("f-string: expecting '!', or ':', or '}'"),
        "bad_text_behind_conversion" => next!("f-string: expecting ':' or '}'"),
        "bad_text_format" => next!("f-string: expecting '}', or format specs"),
        "bad_text_end" => next!("f-string: expecting '}'"),
        "bad_text_no_conversion" => next!("f-string: missing conversion character"),
        "bad_text_conversion" => next!("f-string: invalid conversion character"),
        "bad_not" => at!("'not' after an operator must be parenthesized"),
        "bad_indent_with" => block!("'with' statement"),
        "bad_indent_try" => block!("'try' statement"),
        "bad_indent_finally" => block!("'finally' statement"),
        "bad_indent_except" => block!("'except' statement"),
        "bad_indent_except_star" => block!("'except*' statement"),
        "bad_indent_match" => block!("'match' statement"),
        "bad_indent_case" => block!("'case' statement"),
        "bad_indent_if" => block!("'if' statement"),
        "bad_indent_elif" => block!("'elif' statement"),
        "bad_indent_else" => block!("'else' statement"),
        "bad_indent_while" => block!("'while' statement"),
        "bad_indent_for" => block!("'for' statement"),
        "bad_indent_def" => block!("function definition"),
        "bad_indent_class" => block!("class definition"),
        name => unreachable!("the grammar asks for an action {name} that there is not"),
    }
}

fn bound(p: &Parser, g: &[Got], what: &str) -> Gives {
    let how = if matches!(e(&g[1]).what, Ex::Tuple(_)) {
        "constraints"
    } else {
        "bound"
    };
    p.wrong(p.line(&g[0]), format!("cannot use {how} with {what}"))
}

/// The last of several.
pub fn last(got: &Got) -> Option<&Got> {
    many(got).last()
}
