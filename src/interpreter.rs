use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::ast::{BinaryOp, CastType, Expr, Literal, LogicalOp, Stmt, TemplatePart, UnaryOp};

#[derive(Debug, Clone)]
pub struct RuntimeError {
    pub message: String,
    pub line: usize,
    pub col: usize,
}

impl RuntimeError {
    fn new(msg: impl Into<String>, line: usize, col: usize) -> Self {
        Self {
            message: msg.into(),
            line,
            col,
        }
    }
}

impl fmt::Display for RuntimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[line {}, col {}] {}", self.line, self.col, self.message)
    }
}

impl std::error::Error for RuntimeError {}

#[derive(Debug)]
enum Signal {
    Return(Value),
    Break { line: usize, col: usize },
    Continue { line: usize, col: usize },
    Error(RuntimeError),
}

impl From<RuntimeError> for Signal {
    fn from(e: RuntimeError) -> Self {
        Signal::Error(e)
    }
}

#[derive(Debug, Clone)]
pub enum Value {
    Number(f64),
    String(String),
    Bool(bool),
    Nil,
    List(Rc<RefCell<Vec<Value>>>),
    Dict(Rc<RefCell<Vec<(String, Value)>>>),
    Module(String),
    Function(Function),
    Native(NativeFn),
}

#[derive(Debug, Clone)]
pub struct Function {
    pub name: String,
    pub params: Vec<String>,
    pub body: Vec<Stmt>,
    pub closure: EnvRef,
}

type NativeFnImpl =
    dyn Fn(&mut Interpreter, Vec<Value>, usize, usize) -> Result<Value, RuntimeError>;

#[derive(Clone)]
pub struct NativeFn {
    pub name: String,
    /// `None` means variadic.
    pub arity: Option<usize>,
    pub func: Rc<NativeFnImpl>,
}

impl fmt::Debug for NativeFn {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "<native {}>", self.name)
    }
}

impl PartialEq for Value {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Value::Number(a), Value::Number(b)) => a == b,
            (Value::String(a), Value::String(b)) => a == b,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::Nil, Value::Nil) => true,
            (Value::List(a), Value::List(b)) => Rc::ptr_eq(a, b) || *a.borrow() == *b.borrow(),
            (Value::Dict(a), Value::Dict(b)) => Rc::ptr_eq(a, b) || *a.borrow() == *b.borrow(),
            (Value::Module(a), Value::Module(b)) => a == b,
            _ => false,
        }
    }
}

impl Value {
    pub fn stringify(&self) -> String {
        match self {
            Value::Number(n) => {
                if n.fract() == 0.0 {
                    let i = *n as i64;
                    if (i as f64) == *n {
                        return i.to_string();
                    }
                }
                n.to_string()
            }
            Value::String(s) => s.clone(),
            Value::Bool(b) => b.to_string(),
            Value::Nil => "nil".to_string(),
            Value::List(items) => {
                let parts: Vec<String> = items.borrow().iter().map(Value::stringify).collect();
                format!("[{}]", parts.join(", "))
            }
            Value::Dict(entries) => {
                let parts: Vec<String> = entries
                    .borrow()
                    .iter()
                    .map(|(k, v)| format!("{}: {}", k, v.stringify()))
                    .collect();
                format!("{{ {} }}", parts.join(", "))
            }
            Value::Module(name) => format!("<module {}>", name),
            Value::Function(f) => format!("<fn {}>", f.name),
            Value::Native(n) => format!("<native fn {}>", n.name),
        }
    }

    fn truthy(&self) -> bool {
        match self {
            Value::Nil => false,
            Value::Bool(b) => *b,
            Value::Number(n) => *n != 0.0,
            Value::String(s) => !s.is_empty(),
            Value::List(items) => !items.borrow().is_empty(),
            Value::Dict(entries) => !entries.borrow().is_empty(),
            _ => true,
        }
    }
}

#[derive(Debug)]
pub struct Environment {
    values: HashMap<String, Value>,
    parent: Option<EnvRef>,
}

pub type EnvRef = Rc<RefCell<Environment>>;
type DictRef = Rc<RefCell<Vec<(String, Value)>>>;

impl Environment {
    pub fn new(parent: Option<EnvRef>) -> EnvRef {
        Rc::new(RefCell::new(Self {
            values: HashMap::new(),
            parent,
        }))
    }

    fn define(env: &EnvRef, name: String, value: Value) {
        env.borrow_mut().values.insert(name, value);
    }

    fn get(env: &EnvRef, name: &str, line: usize, col: usize) -> Result<Value, RuntimeError> {
        if let Some(v) = env.borrow().values.get(name).cloned() {
            return Ok(v);
        }
        let parent = env.borrow().parent.clone();
        if let Some(p) = parent {
            return Environment::get(&p, name, line, col);
        }
        Err(RuntimeError::new(
            format!("Undefined variable '{}'", name),
            line,
            col,
        ))
    }

    fn assign(
        env: &EnvRef,
        name: &str,
        value: Value,
        line: usize,
        col: usize,
    ) -> Result<(), RuntimeError> {
        if env.borrow().values.contains_key(name) {
            env.borrow_mut().values.insert(name.to_string(), value);
            return Ok(());
        }
        let parent = env.borrow().parent.clone();
        if let Some(p) = parent {
            return Environment::assign(&p, name, value, line, col);
        }
        Err(RuntimeError::new(
            format!("Undefined variable '{}' (assign before declaration)", name),
            line,
            col,
        ))
    }

    fn exists(env: &EnvRef, name: &str) -> bool {
        if env.borrow().values.contains_key(name) {
            return true;
        }
        let parent = env.borrow().parent.clone();
        parent.is_some_and(|p| Environment::exists(&p, name))
    }

    fn snapshot(&self) -> Vec<(String, Value)> {
        self.values
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect()
    }
}

pub struct Interpreter {
    pub globals: EnvRef,
    env: EnvRef,
    last_tick: Rc<RefCell<Option<Instant>>>,
    sim_start: Instant,
    pins: Rc<RefCell<HashMap<i64, PinState>>>,
    script_args: Vec<String>,
    script_dir: Option<PathBuf>,
    module_depth: usize,
}

#[derive(Debug, Clone, Default)]
struct PinState {
    mode: String,
    digital: bool,
    analog: f64,
}

impl Interpreter {
    pub fn new() -> Self {
        Self::with_script_context(Vec::new(), None)
    }

    pub fn with_script_args(script_args: Vec<String>) -> Self {
        Self::with_script_context(script_args, None)
    }

    pub fn with_script_context(script_args: Vec<String>, script_dir: Option<PathBuf>) -> Self {
        let globals = Environment::new(None);
        let interp = Self {
            globals: globals.clone(),
            env: globals.clone(),
            last_tick: Rc::new(RefCell::new(None)),
            sim_start: Instant::now(),
            pins: Rc::new(RefCell::new(HashMap::new())),
            script_args,
            script_dir,
            module_depth: 0,
        };

        interp.define_native("say", None, |_i, args, _l, _c| {
            let line = args
                .iter()
                .map(Value::stringify)
                .collect::<Vec<_>>()
                .join(" ");
            println!("{}", line);
            Ok(Value::Nil)
        });

        interp.define_native("read", None, |_i, args, _l, _c| {
            if let Some(prompt) = args.first() {
                print!("{}", prompt.stringify());
                io::stdout().flush().ok();
            }
            let mut buf = String::new();
            match io::stdin().read_line(&mut buf) {
                Ok(0) => Ok(Value::Nil),
                Ok(_) => {
                    while buf.ends_with('\n') || buf.ends_with('\r') {
                        buf.pop();
                    }
                    Ok(Value::String(buf))
                }
                Err(e) => Err(RuntimeError::new(format!("Input error: {}", e), 0, 0)),
            }
        });

        interp.define_native("clock", Some(0), |_i, _args, _l, _c| {
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default();
            Ok(Value::Number(now.as_secs_f64()))
        });

        interp.define_native("len", Some(1), |_i, args, l, c| match &args[0] {
            Value::String(s) => Ok(Value::Number(s.chars().count() as f64)),
            Value::List(items) => Ok(Value::Number(items.borrow().len() as f64)),
            Value::Dict(entries) => Ok(Value::Number(entries.borrow().len() as f64)),
            _ => Err(RuntimeError::new(
                "len() expects a string, list or dict",
                l,
                c,
            )),
        });

        interp.define_native("range", None, |_i, args, l, c| {
            let (start, end, step) = match args.len() {
                1 => (
                    0.0,
                    expect_number(&args[0], "range() expects number(s)", l, c)?,
                    1.0,
                ),
                2 => (
                    expect_number(&args[0], "range() expects number(s)", l, c)?,
                    expect_number(&args[1], "range() expects number(s)", l, c)?,
                    1.0,
                ),
                3 => (
                    expect_number(&args[0], "range() expects number(s)", l, c)?,
                    expect_number(&args[1], "range() expects number(s)", l, c)?,
                    expect_number(&args[2], "range() expects number(s)", l, c)?,
                ),
                _ => return Err(RuntimeError::new("range() expects 1 to 3 arguments", l, c)),
            };
            if step == 0.0 || !step.is_finite() || !start.is_finite() || !end.is_finite() {
                return Err(RuntimeError::new(
                    "range() expects finite numbers and non-zero step",
                    l,
                    c,
                ));
            }
            let mut out = Vec::new();
            let mut i = start;
            if step > 0.0 {
                while i < end {
                    out.push(Value::Number(i));
                    i += step;
                }
            } else {
                while i > end {
                    out.push(Value::Number(i));
                    i += step;
                }
            }
            Ok(Value::List(Rc::new(RefCell::new(out))))
        });

        interp.define_native("sort", Some(1), |_i, args, l, c| match &args[0] {
            Value::List(items) => {
                let mut values = items.borrow().clone();
                values.sort_by(value_cmp);
                Ok(Value::List(Rc::new(RefCell::new(values))))
            }
            _ => Err(RuntimeError::new("sort() expects a list", l, c)),
        });

        interp.define_native("trim", Some(1), |_i, args, l, c| match &args[0] {
            Value::String(s) => Ok(Value::String(s.trim().to_string())),
            _ => Err(RuntimeError::new("trim() expects a string", l, c)),
        });
        interp.define_native("starts_with", Some(2), |_i, args, l, c| {
            let s = expect_string(&args[0], "starts_with() expects strings", l, c)?;
            let p = expect_string(&args[1], "starts_with() expects strings", l, c)?;
            Ok(Value::Bool(s.starts_with(&p)))
        });
        interp.define_native("ends_with", Some(2), |_i, args, l, c| {
            let s = expect_string(&args[0], "ends_with() expects strings", l, c)?;
            let p = expect_string(&args[1], "ends_with() expects strings", l, c)?;
            Ok(Value::Bool(s.ends_with(&p)))
        });

        interp.define_native("upper", Some(1), |_i, args, l, c| match &args[0] {
            Value::String(s) => Ok(Value::String(s.to_uppercase())),
            _ => Err(RuntimeError::new("upper() expects a string", l, c)),
        });

        interp.define_native("lower", Some(1), |_i, args, l, c| match &args[0] {
            Value::String(s) => Ok(Value::String(s.to_lowercase())),
            _ => Err(RuntimeError::new("lower() expects a string", l, c)),
        });

        // math
        interp.define_native("abs", Some(1), |_i, args, l, c| {
            let n = expect_number(&args[0], "abs() expects a number", l, c)?;
            Ok(Value::Number(n.abs()))
        });
        interp.define_native("min", Some(2), |_i, args, l, c| {
            let a = expect_number(&args[0], "min() expects numbers", l, c)?;
            let b = expect_number(&args[1], "min() expects numbers", l, c)?;
            Ok(Value::Number(a.min(b)))
        });
        interp.define_native("max", Some(2), |_i, args, l, c| {
            let a = expect_number(&args[0], "max() expects numbers", l, c)?;
            let b = expect_number(&args[1], "max() expects numbers", l, c)?;
            Ok(Value::Number(a.max(b)))
        });
        interp.define_native("floor", Some(1), |_i, args, l, c| {
            let n = expect_number(&args[0], "floor() expects a number", l, c)?;
            Ok(Value::Number(n.floor()))
        });
        interp.define_native("ceil", Some(1), |_i, args, l, c| {
            let n = expect_number(&args[0], "ceil() expects a number", l, c)?;
            Ok(Value::Number(n.ceil()))
        });
        interp.define_native("sqrt", Some(1), |_i, args, l, c| {
            let n = expect_number(&args[0], "sqrt() expects a number", l, c)?;
            if n < 0.0 {
                return Err(RuntimeError::new(
                    "sqrt() expects non-negative number",
                    l,
                    c,
                ));
            }
            Ok(Value::Number(n.sqrt()))
        });
        interp.define_native("round", Some(1), |_i, args, l, c| {
            let n = expect_number(&args[0], "round() expects a number", l, c)?;
            Ok(Value::Number(n.round()))
        });
        interp.define_native("pow", Some(2), |_i, args, l, c| {
            let a = expect_number(&args[0], "pow() expects numbers", l, c)?;
            let b = expect_number(&args[1], "pow() expects numbers", l, c)?;
            Ok(Value::Number(a.powf(b)))
        });
        interp.define_native("clamp", Some(3), |_i, args, l, c| {
            let v = expect_number(&args[0], "clamp() expects numbers", l, c)?;
            let lo = expect_number(&args[1], "clamp() expects numbers", l, c)?;
            let hi = expect_number(&args[2], "clamp() expects numbers", l, c)?;
            let (lo, hi) = if lo <= hi { (lo, hi) } else { (hi, lo) };
            Ok(Value::Number(v.max(lo).min(hi)))
        });
        interp.define_native("random", Some(2), |_i, args, l, c| {
            let a = expect_number(&args[0], "random() expects numbers", l, c)?;
            let b = expect_number(&args[1], "random() expects numbers", l, c)?;
            let (minv, maxv) = if a <= b { (a, b) } else { (b, a) };
            use rand::Rng;
            let mut rng = rand::thread_rng();
            if minv.fract() == 0.0 && maxv.fract() == 0.0 {
                let v = rng.gen_range((minv as i64)..=(maxv as i64));
                Ok(Value::Number(v as f64))
            } else {
                Ok(Value::Number(rng.gen_range(minv..=maxv)))
            }
        });

        // strings / lists
        interp.define_native("split", Some(2), |_i, args, l, c| {
            let s = expect_string(&args[0], "split() expects string", l, c)?;
            let sep = expect_string(&args[1], "split() expects separator string", l, c)?;
            let parts: Vec<Value> = if sep.is_empty() {
                s.chars().map(|ch| Value::String(ch.to_string())).collect()
            } else {
                s.split(&sep)
                    .map(|p| Value::String(p.to_string()))
                    .collect()
            };
            Ok(Value::List(Rc::new(RefCell::new(parts))))
        });
        interp.define_native("join", Some(2), |_i, args, l, c| {
            let items = expect_list(&args[0], "join() expects list", l, c)?;
            let sep = expect_string(&args[1], "join() expects separator string", l, c)?;
            let s = items
                .borrow()
                .iter()
                .map(Value::stringify)
                .collect::<Vec<_>>()
                .join(&sep);
            Ok(Value::String(s))
        });
        interp.define_native("replace", Some(3), |_i, args, l, c| {
            let s = expect_string(&args[0], "replace() expects string", l, c)?;
            let from = expect_string(&args[1], "replace() expects string", l, c)?;
            let to = expect_string(&args[2], "replace() expects string", l, c)?;
            Ok(Value::String(s.replace(&from, &to)))
        });
        interp.define_native("contains", Some(2), |_i, args, l, c| {
            match (&args[0], &args[1]) {
                (Value::String(s), Value::String(sub)) => Ok(Value::Bool(s.contains(sub))),
                (Value::List(items), v) => Ok(Value::Bool(items.borrow().iter().any(|x| x == v))),
                _ => Err(RuntimeError::new(
                    "contains() expects (string,string) or (list,value)",
                    l,
                    c,
                )),
            }
        });
        interp.define_native("reverse", Some(1), |_i, args, l, c| match &args[0] {
            Value::List(items) => {
                let mut v = items.borrow().clone();
                v.reverse();
                Ok(Value::List(Rc::new(RefCell::new(v))))
            }
            Value::String(s) => Ok(Value::String(s.chars().rev().collect())),
            _ => Err(RuntimeError::new(
                "reverse() expects a list or string",
                l,
                c,
            )),
        });
        interp.define_native("sum", Some(1), |_i, args, l, c| {
            let items = expect_list(&args[0], "sum() expects a list", l, c)?;
            let mut total = 0.0;
            for (i, v) in items.borrow().iter().enumerate() {
                total += expect_number(v, &format!("sum() item {} is not a number", i), l, c)?;
            }
            Ok(Value::Number(total))
        });
        interp.define_native("index_of", Some(2), |_i, args, l, c| {
            match (&args[0], &args[1]) {
                (Value::String(s), Value::String(needle)) => {
                    Ok(s.find(needle).map_or(Value::Nil, |pos| {
                        Value::Number(s[..pos].chars().count() as f64)
                    }))
                }
                (Value::List(items), needle) => {
                    let found = items.borrow().iter().position(|v| v == needle);
                    Ok(found.map_or(Value::Nil, |pos| Value::Number(pos as f64)))
                }
                _ => Err(RuntimeError::new(
                    "index_of() expects (string,string) or (list,value)",
                    l,
                    c,
                )),
            }
        });
        interp.define_native("slice", None, |_i, args, l, c| {
            if args.len() < 2 || args.len() > 3 {
                return Err(RuntimeError::new("slice() expects 2 or 3 arguments", l, c));
            }
            let start = expect_number(&args[1], "slice() index must be a number", l, c)?;
            let end = if args.len() == 3 {
                Some(expect_number(
                    &args[2],
                    "slice() index must be a number",
                    l,
                    c,
                )?)
            } else {
                None
            };
            let normalize = |idx: f64, len: usize| -> usize {
                if idx < 0.0 {
                    (len as f64 + idx).max(0.0) as usize
                } else {
                    (idx as usize).min(len)
                }
            };
            match &args[0] {
                Value::List(items) => {
                    let src = items.borrow().clone();
                    let s = normalize(start, src.len());
                    let e = normalize(end.unwrap_or(src.len() as f64), src.len()).max(s);
                    Ok(Value::List(Rc::new(RefCell::new(src[s..e].to_vec()))))
                }
                Value::String(sv) => {
                    let chars: Vec<char> = sv.chars().collect();
                    let s = normalize(start, chars.len());
                    let e = normalize(end.unwrap_or(chars.len() as f64), chars.len()).max(s);
                    Ok(Value::String(chars[s..e].iter().collect()))
                }
                _ => Err(RuntimeError::new("slice() expects a list or string", l, c)),
            }
        });
        // util
        interp.define_native("type", Some(1), |_i, args, _l, _c| {
            let t = match &args[0] {
                Value::Number(_) => "number",
                Value::String(_) => "string",
                Value::Bool(_) => "bool",
                Value::Nil => "nil",
                Value::List(_) => "list",
                Value::Dict(_) => "dict",
                Value::Module(_) => "module",
                Value::Function(_) | Value::Native(_) => "function",
            };
            Ok(Value::String(t.to_string()))
        });
        interp.define_native("keys", Some(1), |_i, args, l, c| {
            let d = expect_dict(&args[0], "keys() expects dict", l, c)?;
            let ks = d
                .borrow()
                .iter()
                .map(|(k, _)| Value::String(k.clone()))
                .collect();
            Ok(Value::List(Rc::new(RefCell::new(ks))))
        });
        interp.define_native("values", Some(1), |_i, args, l, c| {
            let d = expect_dict(&args[0], "values() expects dict", l, c)?;
            let vs = d.borrow().iter().map(|(_, v)| v.clone()).collect();
            Ok(Value::List(Rc::new(RefCell::new(vs))))
        });
        interp.define_native("has", Some(2), |_i, args, l, c| match &args[0] {
            Value::Dict(entries) => {
                let key = expect_string(&args[1], "has() expects a string key for dict", l, c)?;
                Ok(Value::Bool(entries.borrow().iter().any(|(k, _)| k == &key)))
            }
            Value::String(s) => {
                let sub = expect_string(&args[1], "has() expects a string for string", l, c)?;
                Ok(Value::Bool(s.contains(&sub)))
            }
            Value::List(items) => Ok(Value::Bool(items.borrow().iter().any(|v| v == &args[1]))),
            _ => Err(RuntimeError::new(
                "has() expects dict, string or list",
                l,
                c,
            )),
        });
        interp.define_native("delete", Some(2), |_i, args, l, c| {
            let d = expect_dict(&args[0], "delete() expects dict", l, c)?;
            let key = expect_string(&args[1], "delete() expects a string key", l, c)?;
            let mut entries = d.borrow_mut();
            let before = entries.len();
            entries.retain(|(k, _)| k != &key);
            Ok(Value::Bool(entries.len() < before))
        });
        interp.define_native("get", None, |_i, args, l, c| {
            if args.len() < 2 || args.len() > 3 {
                return Err(RuntimeError::new("get() expects 2 or 3 arguments", l, c));
            }
            let d = expect_dict(&args[0], "get() expects dict", l, c)?;
            let key = expect_string(&args[1], "get() expects a string key", l, c)?;
            let fallback = args.get(2).cloned().unwrap_or(Value::Nil);
            Ok(d.borrow()
                .iter()
                .find(|(k, _)| k == &key)
                .map(|(_, v)| v.clone())
                .unwrap_or(fallback))
        });

        // files
        interp.define_native("read_file", Some(1), |_i, args, l, c| {
            let path = expect_string(&args[0], "read_file() expects path string", l, c)?;
            let content = fs::read_to_string(&path)
                .map_err(|e| RuntimeError::new(format!("read_file('{}'): {}", path, e), l, c))?;
            Ok(Value::String(content))
        });
        interp.define_native("write_file", Some(2), |_i, args, l, c| {
            let path = expect_string(&args[0], "write_file() expects path string", l, c)?;
            let content = args[1].stringify();
            fs::write(&path, content)
                .map_err(|e| RuntimeError::new(format!("write_file('{}'): {}", path, e), l, c))?;
            Ok(Value::Nil)
        });
        interp.define_native("append_file", Some(2), |_i, args, l, c| {
            use std::io::Write;
            let path = expect_string(&args[0], "append_file() expects path string", l, c)?;
            let content = args[1].stringify();
            let mut f = fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&path)
                .map_err(|e| RuntimeError::new(format!("append_file('{}'): {}", path, e), l, c))?;
            f.write_all(content.as_bytes())
                .map_err(|e| RuntimeError::new(format!("append_file('{}'): {}", path, e), l, c))?;
            Ok(Value::Nil)
        });
        interp.define_native("file_exists", Some(1), |_i, args, l, c| {
            let path = expect_string(&args[0], "file_exists() expects path string", l, c)?;
            Ok(Value::Bool(std::path::Path::new(&path).exists()))
        });
        interp.define_native("remove_file", Some(1), |_i, args, l, c| {
            let path = expect_string(&args[0], "remove_file() expects path string", l, c)?;
            fs::remove_file(&path)
                .map_err(|e| RuntimeError::new(format!("remove_file('{}'): {}", path, e), l, c))?;
            Ok(Value::Nil)
        });
        interp.define_native("list_dir", Some(1), |_i, args, l, c| {
            let path = expect_string(&args[0], "list_dir() expects path string", l, c)?;
            let entries = fs::read_dir(&path)
                .map_err(|e| RuntimeError::new(format!("list_dir('{}'): {}", path, e), l, c))?
                .filter_map(|e| e.ok().and_then(|e| e.file_name().into_string().ok()))
                .map(Value::String)
                .collect();
            Ok(Value::List(Rc::new(RefCell::new(entries))))
        });

        // json
        interp.define_native("json_stringify", Some(1), |_i, args, l, c| {
            let json = value_to_json(&args[0], l, c)?;
            Ok(Value::String(json.to_string()))
        });
        interp.define_native("json_parse", Some(1), |_i, args, l, c| {
            let s = expect_string(&args[0], "json_parse() expects JSON string", l, c)?;
            let v: serde_json::Value = serde_json::from_str(&s)
                .map_err(|e| RuntimeError::new(format!("json_parse(): {}", e), l, c))?;
            Ok(json_to_value(v))
        });

        // higher-order
        interp.define_native("map", Some(2), |i, args, l, c| {
            let items = expect_list(&args[0], "map() expects list", l, c)?;
            let func = args[1].clone();
            let snapshot = items.borrow().clone();
            let mut out = Vec::new();
            for v in snapshot {
                out.push(
                    i.call_value(func.clone(), vec![v], l, c)
                        .map_err(|s| signal_to_runtime(s, l, c))?,
                );
            }
            Ok(Value::List(Rc::new(RefCell::new(out))))
        });
        interp.define_native("filter", Some(2), |i, args, l, c| {
            let items = expect_list(&args[0], "filter() expects list", l, c)?;
            let func = args[1].clone();
            let snapshot = items.borrow().clone();
            let mut out = Vec::new();
            for v in snapshot {
                let keep = i
                    .call_value(func.clone(), vec![v.clone()], l, c)
                    .map_err(|s| signal_to_runtime(s, l, c))?;
                if keep.truthy() {
                    out.push(v);
                }
            }
            Ok(Value::List(Rc::new(RefCell::new(out))))
        });
        interp.define_native("reduce", Some(3), |i, args, l, c| {
            let items = expect_list(&args[0], "reduce() expects list", l, c)?;
            let func = args[1].clone();
            let snapshot = items.borrow().clone();
            let mut acc = args[2].clone();
            for v in snapshot {
                acc = i
                    .call_value(func.clone(), vec![acc, v], l, c)
                    .map_err(|s| signal_to_runtime(s, l, c))?;
            }
            Ok(acc)
        });

        // time / esp32 sim
        interp.define_native("sleep", Some(1), |_i, args, l, c| {
            let ms = expect_number(&args[0], "sleep() expects milliseconds number", l, c)?;
            if ms < 0.0 {
                return Err(RuntimeError::new(
                    "sleep() expects non-negative milliseconds",
                    l,
                    c,
                ));
            }
            std::thread::sleep(Duration::from_millis(ms as u64));
            Ok(Value::Nil)
        });
        interp.define_native("now", Some(0), |_i, _a, _l, _c| {
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default();
            Ok(Value::Number(now.as_millis() as f64))
        });
        interp.define_native("args", Some(0), |i, _a, _l, _c| {
            let list = i.script_args.iter().cloned().map(Value::String).collect();
            Ok(Value::List(Rc::new(RefCell::new(list))))
        });
        interp.define_native("env", Some(1), |_i, args, l, c| {
            let key = expect_string(&args[0], "env() expects a string key", l, c)?;
            match std::env::var(&key) {
                Ok(v) => Ok(Value::String(v)),
                Err(_) => Ok(Value::Nil),
            }
        });
        interp.define_native("exit", None, |_i, args, l, c| {
            let code = match args.first() {
                None => 0,
                Some(v) => expect_number(v, "exit() expects numeric code", l, c)? as i32,
            };
            std::process::exit(code);
        });
        interp.define_native("assert", None, |_i, args, l, c| {
            let cond = args.first().is_some_and(Value::truthy);
            if cond {
                return Ok(Value::Bool(true));
            }
            let msg = if args.len() > 1 {
                args[1..]
                    .iter()
                    .map(Value::stringify)
                    .collect::<Vec<_>>()
                    .join(" ")
            } else {
                "assertion failed".to_string()
            };
            Err(RuntimeError::new(msg, l, c))
        });
        interp.define_native("delta_time", Some(0), |i, _a, _l, _c| {
            let mut last = i.last_tick.borrow_mut();
            let now = Instant::now();
            let dt = match *last {
                Some(prev) => now.duration_since(prev).as_secs_f64(),
                None => 0.0,
            };
            *last = Some(now);
            Ok(Value::Number(dt))
        });
        interp.define_native("millis", Some(0), |i, _a, _l, _c| {
            Ok(Value::Number(i.sim_start.elapsed().as_millis() as f64))
        });

        // esp32 simulation
        interp.define_native("pin_mode", Some(2), |i, args, l, c| {
            let pin = expect_int_pin(&args[0], l, c)?;
            let mode = expect_string(&args[1], "pin_mode() expects mode string", l, c)?;
            let mode_l = mode.to_lowercase();
            if mode_l != "input" && mode_l != "output" {
                return Err(RuntimeError::new(
                    "pin_mode() mode must be \"input\" or \"output\"",
                    l,
                    c,
                ));
            }
            let mut pins = i.pins.borrow_mut();
            let entry = pins.entry(pin).or_default();
            entry.mode = mode_l;
            Ok(Value::Nil)
        });
        interp.define_native("digital_write", Some(2), |i, args, l, c| {
            let pin = expect_int_pin(&args[0], l, c)?;
            let val = &args[1];
            let bit = match val {
                Value::Bool(b) => *b,
                Value::Number(n) => *n != 0.0,
                _ => {
                    return Err(RuntimeError::new(
                        "digital_write() expects bool or number value",
                        l,
                        c,
                    ));
                }
            };
            let mut pins = i.pins.borrow_mut();
            let entry = pins.entry(pin).or_default();
            if entry.mode.is_empty() {
                entry.mode = "output".to_string();
            }
            entry.digital = bit;
            Ok(Value::Nil)
        });
        interp.define_native("digital_read", Some(1), |i, args, l, c| {
            let pin = expect_int_pin(&args[0], l, c)?;
            let pins = i.pins.borrow();
            let bit = pins.get(&pin).map(|p| p.digital).unwrap_or(false);
            Ok(Value::Number(if bit { 1.0 } else { 0.0 }))
        });
        interp.define_native("analog_read", Some(1), |i, args, l, c| {
            let pin = expect_int_pin(&args[0], l, c)?;
            let pins = i.pins.borrow();
            let v = pins.get(&pin).map(|p| p.analog).unwrap_or(0.0);
            Ok(Value::Number(v))
        });
        interp.define_native("analog_write", Some(2), |i, args, l, c| {
            let pin = expect_int_pin(&args[0], l, c)?;
            let v = expect_number(&args[1], "analog_write() expects number value", l, c)?;
            let mut pins = i.pins.borrow_mut();
            let entry = pins.entry(pin).or_default();
            if entry.mode.is_empty() {
                entry.mode = "output".to_string();
            }
            entry.analog = v;
            Ok(Value::Nil)
        });

        // AI / LLM
        interp.define_native("ai_chat", None, |_i, args, l, c| ai_chat_impl(&args, l, c));

        // global json module value
        Environment::define(&interp.globals, "json".to_string(), json_module_value());
        Environment::define(&interp.globals, "esp32".to_string(), esp32_module_value());
        Environment::define(&interp.globals, "ai".to_string(), ai_module_value());
        for name in ["math", "string", "list", "dict", "fs", "sys", "time"] {
            Environment::define(
                &interp.globals,
                name.to_string(),
                stdlib_module_value(name, &interp.globals),
            );
        }

        interp
    }

    fn define_native<F>(&self, name: &str, arity: Option<usize>, func: F)
    where
        F: Fn(&mut Interpreter, Vec<Value>, usize, usize) -> Result<Value, RuntimeError> + 'static,
    {
        Environment::define(
            &self.globals,
            name.to_string(),
            Value::Native(NativeFn {
                name: name.to_string(),
                arity,
                func: Rc::new(func),
            }),
        );
    }

    pub fn interpret(&mut self, statements: &[Stmt]) -> Result<(), RuntimeError> {
        for stmt in statements {
            match self.execute(stmt) {
                Ok(()) => {}
                Err(Signal::Return(_)) => {
                    return Err(RuntimeError::new("Return outside function", 0, 0));
                }
                Err(Signal::Break { line, col }) => {
                    return Err(RuntimeError::new("Break outside loop", line, col));
                }
                Err(Signal::Continue { line, col }) => {
                    return Err(RuntimeError::new("Continue outside loop", line, col));
                }
                Err(Signal::Error(e)) => return Err(e),
            }
        }
        Ok(())
    }

    pub fn eval_expr_public(&mut self, expr: &Expr) -> Result<Value, RuntimeError> {
        self.eval_expr(expr).map_err(|s| match s {
            Signal::Error(e) => e,
            Signal::Return(_) => RuntimeError::new("Return outside function", 0, 0),
            Signal::Break { line, col } => RuntimeError::new("Break outside loop", line, col),
            Signal::Continue { line, col } => RuntimeError::new("Continue outside loop", line, col),
        })
    }

    fn execute(&mut self, stmt: &Stmt) -> Result<(), Signal> {
        match stmt {
            Stmt::Expr(expr) => {
                self.eval_expr(expr)?;
                Ok(())
            }
            Stmt::Say { expr, .. } => {
                let v = self.eval_expr(expr)?;
                println!("{}", v.stringify());
                Ok(())
            }
            Stmt::VarDecl {
                name,
                initializer,
                line,
                col,
            } => {
                let value = self.eval_expr(initializer)?;
                if Environment::exists(&self.env, name) {
                    Environment::assign(&self.env, name, value, *line, *col)?;
                } else {
                    Environment::define(&self.env, name.clone(), value);
                }
                Ok(())
            }
            Stmt::DefaultAssign {
                name,
                initializer,
                line,
                col,
            } => {
                let should_assign = match Environment::get(&self.env, name, *line, *col) {
                    Ok(Value::Nil) => true,
                    Ok(_) => false,
                    Err(_) => true,
                };
                if should_assign {
                    let value = self.eval_expr(initializer)?;
                    if Environment::exists(&self.env, name) {
                        Environment::assign(&self.env, name, value, *line, *col)?;
                    } else {
                        Environment::define(&self.env, name.clone(), value);
                    }
                }
                Ok(())
            }
            Stmt::If {
                condition,
                then_branch,
                else_branch,
                ..
            } => {
                let cond = self.eval_expr(condition)?;
                if cond.truthy() {
                    let block_env = Environment::new(Some(self.env.clone()));
                    self.execute_block(then_branch, block_env)?;
                } else if let Some(else_branch) = else_branch {
                    let block_env = Environment::new(Some(self.env.clone()));
                    self.execute_block(else_branch, block_env)?;
                }
                Ok(())
            }
            Stmt::While {
                condition, body, ..
            } => {
                loop {
                    let cond = self.eval_expr(condition)?;
                    if !cond.truthy() {
                        break;
                    }
                    let block_env = Environment::new(Some(self.env.clone()));
                    match self.execute_block(body, block_env) {
                        Ok(()) => {}
                        Err(Signal::Break { .. }) => break,
                        Err(Signal::Continue { .. }) => continue,
                        Err(s) => return Err(s),
                    }
                }
                Ok(())
            }
            Stmt::For {
                name,
                iterable,
                body,
                line,
                col,
            } => {
                let iter_val = self.eval_expr(iterable)?;
                let items = match iter_val {
                    Value::List(items) => items.borrow().clone(),
                    Value::Dict(entries) => entries
                        .borrow()
                        .iter()
                        .map(|(k, _)| Value::String(k.clone()))
                        .collect(),
                    Value::String(sv) => sv.chars().map(|c| Value::String(c.to_string())).collect(),
                    _ => {
                        return Err(Signal::Error(RuntimeError::new(
                            "for loop expects a list, dict or string",
                            *line,
                            *col,
                        )));
                    }
                };
                for item in items {
                    let block_env = Environment::new(Some(self.env.clone()));
                    Environment::define(&block_env, name.clone(), item);
                    match self.execute_block(body, block_env) {
                        Ok(()) => {}
                        Err(Signal::Break { .. }) => break,
                        Err(Signal::Continue { .. }) => continue,
                        Err(s) => return Err(s),
                    }
                }
                Ok(())
            }
            Stmt::Break { line, col } => Err(Signal::Break {
                line: *line,
                col: *col,
            }),
            Stmt::Continue { line, col } => Err(Signal::Continue {
                line: *line,
                col: *col,
            }),
            Stmt::Function {
                name, params, body, ..
            } => {
                let func = Value::Function(Function {
                    name: name.clone(),
                    params: params.clone(),
                    body: body.clone(),
                    closure: self.env.clone(),
                });
                Environment::define(&self.env, name.clone(), func);
                Ok(())
            }
            Stmt::Return { value, .. } => {
                let v = if let Some(expr) = value {
                    self.eval_expr(expr)?
                } else {
                    Value::Nil
                };
                Err(Signal::Return(v))
            }
            Stmt::Throw { expr, line, col } => {
                let v = self.eval_expr(expr)?;
                Err(Signal::Error(RuntimeError::new(v.stringify(), *line, *col)))
            }
            Stmt::Try {
                body,
                catch_name,
                catch_body,
                ..
            } => {
                let block_env = Environment::new(Some(self.env.clone()));
                match self.execute_block(body, block_env) {
                    Ok(()) => Ok(()),
                    Err(Signal::Error(e)) => {
                        let catch_env = Environment::new(Some(self.env.clone()));
                        if let Some(name) = catch_name {
                            Environment::define(&catch_env, name.clone(), Value::String(e.message));
                        }
                        self.execute_block(catch_body, catch_env)
                    }
                    Err(s) => Err(s),
                }
            }
            Stmt::Import {
                path,
                alias,
                selector,
                line,
                col,
            } => self.execute_import(path, alias.as_deref(), selector.as_deref(), *line, *col),
            Stmt::Use {
                module,
                selector,
                line,
                col,
            } => {
                if let Some(func_name) = selector {
                    if let Some(native) = module_member_native(module, func_name) {
                        Environment::define(&self.env, func_name.clone(), Value::Native(native));
                    } else if stdlib_members(module).contains(&func_name.as_str()) {
                        let found = self.globals.borrow().values.get(func_name).cloned();
                        if let Some(v) = found {
                            Environment::define(&self.env, func_name.clone(), v);
                        }
                    } else {
                        let full_name = format!("{}.{}", module, func_name);
                        let stub_name = full_name.clone();
                        Environment::define(
                            &self.env,
                            func_name.clone(),
                            Value::Native(NativeFn {
                                name: full_name,
                                arity: None,
                                func: Rc::new(move |_i, _args, l, c| {
                                    Err(RuntimeError::new(
                                        format!("'{}' is a stub (not implemented)", stub_name),
                                        l,
                                        c,
                                    ))
                                }),
                            }),
                        );
                    }
                } else {
                    let value = match module.as_str() {
                        "json" => json_module_value(),
                        "esp32" => esp32_module_value(),
                        "ai" => ai_module_value(),
                        "math" | "string" | "list" | "dict" | "fs" | "sys" | "time" => {
                            stdlib_module_value(module, &self.globals)
                        }
                        _ => Value::Module(module.clone()),
                    };
                    Environment::define(&self.env, module.clone(), value);
                }
                let _ = (line, col);
                Ok(())
            }
        }
    }

    fn execute_block(&mut self, statements: &[Stmt], env: EnvRef) -> Result<(), Signal> {
        let previous = self.env.clone();
        self.env = env;
        let mut result = Ok(());
        for stmt in statements {
            if let Err(s) = self.execute(stmt) {
                result = Err(s);
                break;
            }
        }
        self.env = previous;
        result
    }

    fn execute_import(
        &mut self,
        path: &str,
        alias: Option<&str>,
        selector: Option<&str>,
        line: usize,
        col: usize,
    ) -> Result<(), Signal> {
        if self.module_depth >= 16 {
            return Err(Signal::Error(RuntimeError::new(
                "module import depth exceeded (possible cycle)",
                line,
                col,
            )));
        }
        let resolved = {
            let p = Path::new(path);
            if p.is_absolute() {
                p.to_path_buf()
            } else {
                match &self.script_dir {
                    Some(dir) => dir.join(p),
                    None => p.to_path_buf(),
                }
            }
        };
        let source = fs::read_to_string(&resolved).map_err(|e| {
            Signal::Error(RuntimeError::new(
                format!("use '{}': {}", path, e),
                line,
                col,
            ))
        })?;
        let tokens = crate::lexer::Lexer::new(&source).tokenize().map_err(|e| {
            Signal::Error(RuntimeError::new(
                format!("use '{}': {}", path, e),
                line,
                col,
            ))
        })?;
        let program = crate::parser::Parser::new(tokens).parse().map_err(|e| {
            Signal::Error(RuntimeError::new(
                format!("use '{}': {}", path, e),
                line,
                col,
            ))
        })?;

        let child = Environment::new(Some(self.globals.clone()));
        let prev_env = self.env.clone();
        let prev_dir = self.script_dir.clone();
        self.script_dir = resolved.parent().map(|p| p.to_path_buf());
        self.module_depth += 1;
        let result = self.execute_block(&program, child.clone());
        self.module_depth -= 1;
        self.script_dir = prev_dir;
        self.env = prev_env;
        result?;

        let entries = child.borrow().snapshot();
        if let Some(name) = alias {
            Environment::define(
                &self.env,
                name.to_string(),
                Value::Dict(Rc::new(RefCell::new(entries))),
            );
        } else if let Some(symbol) = selector {
            let found = entries
                .into_iter()
                .find(|(k, _)| k == symbol)
                .map(|(_, v)| v);
            match found {
                Some(v) => Environment::define(&self.env, symbol.to_string(), v),
                None => {
                    return Err(Signal::Error(RuntimeError::new(
                        format!("use '{}' has no symbol '{}'", path, symbol),
                        line,
                        col,
                    )));
                }
            }
        } else {
            let stem = resolved
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("module");
            let mut name: String = stem
                .chars()
                .map(|c| {
                    if c.is_alphanumeric() || c == '_' {
                        c
                    } else {
                        '_'
                    }
                })
                .collect();
            if name.is_empty() || name.chars().next().is_some_and(|c| c.is_ascii_digit()) {
                name.insert(0, '_');
            }
            Environment::define(&self.env, name, Value::Dict(Rc::new(RefCell::new(entries))));
        }
        Ok(())
    }

    fn eval_expr(&mut self, expr: &Expr) -> Result<Value, Signal> {
        match expr {
            Expr::Literal(lit) => Ok(match lit {
                Literal::Number(n) => Value::Number(*n),
                Literal::String(s) => Value::String(s.clone()),
                Literal::Bool(b) => Value::Bool(*b),
                Literal::Nil => Value::Nil,
            }),
            Expr::Variable { name, line, col } => {
                Environment::get(&self.env, name, *line, *col).map_err(Signal::from)
            }
            Expr::Assign {
                name,
                value,
                line,
                col,
            } => {
                let v = self.eval_expr(value)?;
                if Environment::exists(&self.env, name) {
                    Environment::assign(&self.env, name, v.clone(), *line, *col)?;
                } else {
                    Environment::define(&self.env, name.clone(), v.clone());
                }
                Ok(v)
            }
            Expr::Template { parts, .. } => {
                let mut out = String::new();
                for part in parts {
                    match part {
                        TemplatePart::Text(s) => out.push_str(s),
                        TemplatePart::Expr(e) => out.push_str(&self.eval_expr(e)?.stringify()),
                    }
                }
                Ok(Value::String(out))
            }
            Expr::Unary {
                op,
                right,
                line,
                col,
            } => {
                let r = self.eval_expr(right)?;
                match op {
                    UnaryOp::Neg => match r {
                        Value::Number(n) => Ok(Value::Number(-n)),
                        _ => Err(Signal::Error(RuntimeError::new(
                            "Operand for '-' must be a number",
                            *line,
                            *col,
                        ))),
                    },
                    UnaryOp::Not => Ok(Value::Bool(!r.truthy())),
                }
            }
            Expr::Logical {
                left, op, right, ..
            } => {
                let l = self.eval_expr(left)?;
                match op {
                    LogicalOp::Or => {
                        if l.truthy() {
                            Ok(l)
                        } else {
                            self.eval_expr(right)
                        }
                    }
                    LogicalOp::And => {
                        if !l.truthy() {
                            Ok(l)
                        } else {
                            self.eval_expr(right)
                        }
                    }
                }
            }
            Expr::Binary {
                left,
                op,
                right,
                line,
                col,
            } => {
                let l = self.eval_expr(left)?;
                let r = self.eval_expr(right)?;
                self.eval_binary(*op, l, r, *line, *col)
                    .map_err(Signal::from)
            }
            Expr::Cast {
                object,
                target,
                line,
                col,
            } => {
                let v = self.eval_expr(object)?;
                match target {
                    CastType::String => Ok(Value::String(v.stringify())),
                    CastType::Num => match v {
                        Value::Number(n) => Ok(Value::Number(n)),
                        Value::String(s) => {
                            s.trim().parse::<f64>().map(Value::Number).map_err(|_| {
                                Signal::Error(RuntimeError::new(
                                    format!("Cannot convert {:?} to num", s),
                                    *line,
                                    *col,
                                ))
                            })
                        }
                        Value::Bool(b) => Ok(Value::Number(if b { 1.0 } else { 0.0 })),
                        Value::Nil => Ok(Value::Number(0.0)),
                        _ => Err(Signal::Error(RuntimeError::new(
                            "Cannot convert this value to num",
                            *line,
                            *col,
                        ))),
                    },
                }
            }
            Expr::List { elements, .. } => {
                let mut out = Vec::new();
                for e in elements {
                    out.push(self.eval_expr(e)?);
                }
                Ok(Value::List(Rc::new(RefCell::new(out))))
            }
            Expr::Dict { entries, .. } => {
                let mut out: Vec<(String, Value)> = Vec::new();
                for (key, value_expr) in entries {
                    let v = self.eval_expr(value_expr)?;
                    if let Some(slot) = out.iter_mut().find(|(k, _)| k == key) {
                        slot.1 = v;
                    } else {
                        out.push((key.clone(), v));
                    }
                }
                Ok(Value::Dict(Rc::new(RefCell::new(out))))
            }
            Expr::Index {
                object,
                index,
                line,
                col,
            } => {
                let obj = self.eval_expr(object)?;
                let idx = self.eval_expr(index)?;
                match (obj, idx) {
                    (Value::List(items), Value::Number(n)) => {
                        let i = self.index_from_number(n, items.borrow().len(), *line, *col)?;
                        Ok(items.borrow()[i].clone())
                    }
                    (Value::String(sv), Value::Number(n)) => {
                        let chars: Vec<char> = sv.chars().collect();
                        let i = self.index_from_number(n, chars.len(), *line, *col)?;
                        Ok(Value::String(chars[i].to_string()))
                    }
                    (Value::Dict(entries), Value::String(key)) => dict_get(&entries, &key)
                        .ok_or_else(|| {
                            Signal::Error(RuntimeError::new(
                                format!("No key '{}' in dict", key),
                                *line,
                                *col,
                            ))
                        }),
                    (Value::List(_), _) => Err(Signal::Error(RuntimeError::new(
                        "List index must be a number",
                        *line,
                        *col,
                    ))),
                    (Value::String(_), _) => Err(Signal::Error(RuntimeError::new(
                        "String index must be a number",
                        *line,
                        *col,
                    ))),
                    (Value::Dict(_), _) => Err(Signal::Error(RuntimeError::new(
                        "Dict index must be a string",
                        *line,
                        *col,
                    ))),
                    _ => Err(Signal::Error(RuntimeError::new(
                        "Only lists, strings and dicts support indexing",
                        *line,
                        *col,
                    ))),
                }
            }
            Expr::IndexAssign {
                object,
                index,
                value,
                line,
                col,
            } => {
                let obj = self.eval_expr(object)?;
                let idx = self.eval_expr(index)?;
                let val = self.eval_expr(value)?;
                match (obj, idx) {
                    (Value::List(items), Value::Number(n)) => {
                        let i = self.index_from_number(n, items.borrow().len(), *line, *col)?;
                        items.borrow_mut()[i] = val.clone();
                        Ok(val)
                    }
                    (Value::Dict(entries), Value::String(key)) => {
                        dict_set(&entries, key, val.clone());
                        Ok(val)
                    }
                    (Value::List(_), _) => Err(Signal::Error(RuntimeError::new(
                        "List index must be a number",
                        *line,
                        *col,
                    ))),
                    (Value::Dict(_), _) => Err(Signal::Error(RuntimeError::new(
                        "Dict index must be a string",
                        *line,
                        *col,
                    ))),
                    _ => Err(Signal::Error(RuntimeError::new(
                        "Index assignment is supported only for lists and dicts",
                        *line,
                        *col,
                    ))),
                }
            }
            Expr::Member {
                object,
                name,
                line,
                col,
            } => {
                let obj = self.eval_expr(object)?;
                match obj {
                    Value::Dict(entries) => dict_get(&entries, name).ok_or_else(|| {
                        Signal::Error(RuntimeError::new(
                            format!("No key '{}' in dict", name),
                            *line,
                            *col,
                        ))
                    }),
                    Value::Module(module) => {
                        if let Some(nf) = module_member_native(&module, name) {
                            Ok(Value::Native(nf))
                        } else {
                            let stub_name = format!("{}.{}", module, name);
                            Ok(Value::Native(NativeFn {
                                name: stub_name.clone(),
                                arity: None,
                                func: Rc::new(move |_i, _args, l, c| {
                                    Err(RuntimeError::new(
                                        format!("'{}' is a stub (not implemented)", stub_name),
                                        l,
                                        c,
                                    ))
                                }),
                            }))
                        }
                    }
                    _ => Err(Signal::Error(RuntimeError::new(
                        "'.' access works only on dicts and imported modules",
                        *line,
                        *col,
                    ))),
                }
            }
            Expr::MemberAssign {
                object,
                name,
                value,
                line,
                col,
            } => {
                let obj = self.eval_expr(object)?;
                let val = self.eval_expr(value)?;
                match obj {
                    Value::Dict(entries) => {
                        dict_set(&entries, name.clone(), val.clone());
                        Ok(val)
                    }
                    _ => Err(Signal::Error(RuntimeError::new(
                        "Member assignment is supported only for dicts",
                        *line,
                        *col,
                    ))),
                }
            }
            Expr::Push {
                object,
                value,
                line,
                col,
            } => {
                let obj = self.eval_expr(object)?;
                let val = self.eval_expr(value)?;
                match obj {
                    Value::List(items) => {
                        items.borrow_mut().push(val);
                        Ok(Value::List(items))
                    }
                    _ => Err(Signal::Error(RuntimeError::new(
                        "'<<' expects a list on the left",
                        *line,
                        *col,
                    ))),
                }
            }
            Expr::Pop { object, line, col } => {
                let obj = self.eval_expr(object)?;
                match obj {
                    Value::List(items) => items.borrow_mut().pop().ok_or_else(|| {
                        Signal::Error(RuntimeError::new("'>>' on an empty list", *line, *col))
                    }),
                    _ => Err(Signal::Error(RuntimeError::new(
                        "'>>' expects a list on the left",
                        *line,
                        *col,
                    ))),
                }
            }
            Expr::Try { expr, .. } => match self.eval_expr(expr) {
                Ok(v) => Ok(v),
                Err(Signal::Error(_)) => Ok(Value::Nil),
                Err(other) => Err(other),
            },
            Expr::Call {
                callee,
                args,
                line,
                col,
            } => {
                let callee_val = self.eval_expr(callee)?;
                let mut evaled = Vec::new();
                for a in args {
                    evaled.push(self.eval_expr(a)?);
                }
                self.call_value(callee_val, evaled, *line, *col)
            }
            Expr::Read { prompt, line, col } => {
                if let Some(p) = prompt {
                    let v = self.eval_expr(p)?;
                    print!("{}", v.stringify());
                    io::stdout().flush().ok();
                }
                let mut buf = String::new();
                match io::stdin().read_line(&mut buf) {
                    Ok(0) => Ok(Value::Nil),
                    Ok(_) => {
                        while buf.ends_with('\n') || buf.ends_with('\r') {
                            buf.pop();
                        }
                        Ok(Value::String(buf))
                    }
                    Err(e) => Err(Signal::Error(RuntimeError::new(
                        format!("Input error: {}", e),
                        *line,
                        *col,
                    ))),
                }
            }
        }
    }

    fn eval_binary(
        &self,
        op: BinaryOp,
        l: Value,
        r: Value,
        line: usize,
        col: usize,
    ) -> Result<Value, RuntimeError> {
        match op {
            BinaryOp::Add => match (l, r) {
                (Value::Number(a), Value::Number(b)) => Ok(Value::Number(a + b)),
                (Value::String(a), b) => Ok(Value::String(format!("{}{}", a, b.stringify()))),
                (a, Value::String(b)) => Ok(Value::String(format!("{}{}", a.stringify(), b))),
                _ => Err(RuntimeError::new(
                    "Operands for '+' must be numbers or strings",
                    line,
                    col,
                )),
            },
            BinaryOp::Sub => num_bin(l, r, line, col, |a, b| a - b, "-"),
            BinaryOp::Mul => num_bin(l, r, line, col, |a, b| a * b, "*"),
            BinaryOp::Div => {
                let (a, b) = as_nums(l, r, line, col, "/")?;
                if b == 0.0 {
                    return Err(RuntimeError::new("Division by zero", line, col));
                }
                Ok(Value::Number(a / b))
            }
            BinaryOp::Mod => {
                let (a, b) = as_nums(l, r, line, col, "%")?;
                if b == 0.0 {
                    return Err(RuntimeError::new("Modulo by zero", line, col));
                }
                Ok(Value::Number(a % b))
            }
            BinaryOp::Gt => {
                let (a, b) = as_nums(l, r, line, col, ">")?;
                Ok(Value::Bool(a > b))
            }
            BinaryOp::Ge => {
                let (a, b) = as_nums(l, r, line, col, ">=")?;
                Ok(Value::Bool(a >= b))
            }
            BinaryOp::Lt => {
                let (a, b) = as_nums(l, r, line, col, "<")?;
                Ok(Value::Bool(a < b))
            }
            BinaryOp::Le => {
                let (a, b) = as_nums(l, r, line, col, "<=")?;
                Ok(Value::Bool(a <= b))
            }
            BinaryOp::Eq => Ok(Value::Bool(l == r)),
            BinaryOp::Ne => Ok(Value::Bool(l != r)),
        }
    }

    fn index_from_number(
        &self,
        n: f64,
        len: usize,
        line: usize,
        col: usize,
    ) -> Result<usize, Signal> {
        if n.fract() != 0.0 {
            return Err(Signal::Error(RuntimeError::new(
                "Index must be an integer",
                line,
                col,
            )));
        }
        let idx_i = n as isize;
        let len_i = len as isize;
        let actual = if idx_i < 0 { len_i + idx_i } else { idx_i };
        if actual < 0 || actual >= len_i {
            return Err(Signal::Error(RuntimeError::new(
                format!("Index out of range: {}", idx_i),
                line,
                col,
            )));
        }
        Ok(actual as usize)
    }

    fn call_value(
        &mut self,
        callee: Value,
        args: Vec<Value>,
        line: usize,
        col: usize,
    ) -> Result<Value, Signal> {
        match callee {
            Value::Function(func) => {
                if args.len() != func.params.len() {
                    return Err(Signal::Error(RuntimeError::new(
                        format!(
                            "Function '{}' expected {} args but got {}",
                            func.name,
                            func.params.len(),
                            args.len()
                        ),
                        line,
                        col,
                    )));
                }
                let local = Environment::new(Some(func.closure.clone()));
                for (name, val) in func.params.iter().zip(args) {
                    Environment::define(&local, name.clone(), val);
                }
                match self.execute_block(&func.body, local) {
                    Ok(()) => Ok(Value::Nil),
                    Err(Signal::Return(v)) => Ok(v),
                    Err(Signal::Break { line: bl, col: bc }) => Err(Signal::Error(
                        RuntimeError::new("Break outside loop", bl, bc),
                    )),
                    Err(Signal::Continue { line: cl, col: cc }) => Err(Signal::Error(
                        RuntimeError::new("Continue outside loop", cl, cc),
                    )),
                    Err(Signal::Error(e)) => Err(Signal::Error(e)),
                }
            }
            Value::Native(nf) => {
                if let Some(expected) = nf.arity
                    && args.len() != expected
                {
                    return Err(Signal::Error(RuntimeError::new(
                        format!(
                            "Native function '{}' expected {} args but got {}",
                            nf.name,
                            expected,
                            args.len()
                        ),
                        line,
                        col,
                    )));
                }
                (nf.func)(self, args, line, col).map_err(Signal::from)
            }
            _ => Err(Signal::Error(RuntimeError::new(
                "Can only call functions",
                line,
                col,
            ))),
        }
    }
}

fn dict_get(entries: &Rc<RefCell<Vec<(String, Value)>>>, key: &str) -> Option<Value> {
    entries
        .borrow()
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.clone())
}

fn dict_set(entries: &Rc<RefCell<Vec<(String, Value)>>>, key: String, value: Value) {
    let mut entries = entries.borrow_mut();
    if let Some(slot) = entries.iter_mut().find(|(k, _)| *k == key) {
        slot.1 = value;
    } else {
        entries.push((key, value));
    }
}

fn expect_number(v: &Value, msg: &str, line: usize, col: usize) -> Result<f64, RuntimeError> {
    match v {
        Value::Number(n) => Ok(*n),
        _ => Err(RuntimeError::new(msg, line, col)),
    }
}
fn expect_string(v: &Value, msg: &str, line: usize, col: usize) -> Result<String, RuntimeError> {
    match v {
        Value::String(s) => Ok(s.clone()),
        _ => Err(RuntimeError::new(msg, line, col)),
    }
}
fn expect_list(
    v: &Value,
    msg: &str,
    line: usize,
    col: usize,
) -> Result<Rc<RefCell<Vec<Value>>>, RuntimeError> {
    match v {
        Value::List(items) => Ok(items.clone()),
        _ => Err(RuntimeError::new(msg, line, col)),
    }
}
fn expect_dict(v: &Value, msg: &str, line: usize, col: usize) -> Result<DictRef, RuntimeError> {
    match v {
        Value::Dict(entries) => Ok(entries.clone()),
        _ => Err(RuntimeError::new(msg, line, col)),
    }
}

fn expect_int_pin(v: &Value, line: usize, col: usize) -> Result<i64, RuntimeError> {
    let n = expect_number(v, "pin number must be a number", line, col)?;
    if n.fract() != 0.0 {
        return Err(RuntimeError::new(
            "pin number must be an integer",
            line,
            col,
        ));
    }
    Ok(n as i64)
}

fn ai_chat_impl(args: &[Value], line: usize, col: usize) -> Result<Value, RuntimeError> {
    // ai_chat(prompt)
    // ai_chat(prompt, options_dict)
    // ai_chat(messages_list, options_dict)
    if args.is_empty() || args.len() > 2 {
        return Err(RuntimeError::new(
            "ai_chat() expects (prompt) or (prompt/messages, options_dict)",
            line,
            col,
        ));
    }

    let mut endpoint = std::env::var("WOBLANG_AI_ENDPOINT")
        .unwrap_or_else(|_| "http://127.0.0.1:11434/api/chat".to_string());
    let mut model = std::env::var("WOBLANG_AI_MODEL").unwrap_or_else(|_| "local-model".to_string());
    let mut api_key = std::env::var("WOBLANG_AI_API_KEY").ok();
    let mut system: Option<String> = None;
    let mut timeout_ms: u64 = 30_000;

    if args.len() == 2 {
        let opts = expect_dict(&args[1], "ai_chat() options must be a dict", line, col)?;
        for (k, v) in opts.borrow().iter() {
            match k.as_str() {
                "endpoint" | "url" => {
                    endpoint = expect_string(v, "ai_chat() endpoint must be a string", line, col)?
                }
                "model" => model = expect_string(v, "ai_chat() model must be a string", line, col)?,
                "api_key" | "key" => {
                    api_key = Some(expect_string(
                        v,
                        "ai_chat() api_key must be a string",
                        line,
                        col,
                    )?)
                }
                "system" => {
                    system = Some(expect_string(
                        v,
                        "ai_chat() system must be a string",
                        line,
                        col,
                    )?)
                }
                "timeout_ms" => {
                    let n = expect_number(v, "ai_chat() timeout_ms must be a number", line, col)?;
                    if n < 0.0 {
                        return Err(RuntimeError::new(
                            "ai_chat() timeout_ms must be non-negative",
                            line,
                            col,
                        ));
                    }
                    timeout_ms = n as u64;
                }
                _ => {}
            }
        }
    }

    let mut messages: Vec<serde_json::Value> = Vec::new();
    if let Some(sys) = system {
        messages.push(serde_json::json!({"role":"system","content":sys}));
    }
    match &args[0] {
        Value::String(prompt) => {
            messages.push(serde_json::json!({"role":"user","content":prompt}));
        }
        Value::List(items) => {
            for m in items.borrow().iter() {
                let d = expect_dict(m, "ai_chat() messages must be dicts", line, col)?;
                let mut role = "user".to_string();
                let mut content = String::new();
                for (k, v) in d.borrow().iter() {
                    if k == "role" {
                        role =
                            expect_string(v, "ai_chat() message role must be string", line, col)?;
                    } else if k == "content" {
                        content = v.stringify();
                    }
                }
                messages.push(serde_json::json!({"role": role, "content": content}));
            }
        }
        _ => {
            return Err(RuntimeError::new(
                "ai_chat() first arg must be a prompt string or messages list",
                line,
                col,
            ));
        }
    }

    let body = serde_json::json!({
        "model": model,
        "messages": messages,
        "stream": false
    });

    let agent = ureq::AgentBuilder::new()
        .timeout(std::time::Duration::from_millis(timeout_ms))
        .build();
    let mut req = agent
        .post(&endpoint)
        .set("Content-Type", "application/json");
    if let Some(key) = api_key {
        req = req.set("Authorization", &format!("Bearer {}", key));
    }
    let resp = req
        .send_json(body)
        .map_err(|e| RuntimeError::new(format!("ai_chat() request failed: {}", e), line, col))?;
    let json: serde_json::Value = resp.into_json().map_err(|e| {
        RuntimeError::new(format!("ai_chat() invalid JSON response: {}", e), line, col)
    })?;

    // OpenAI-like: choices[0].message.content ; Ollama: message.content ; fallback: stringify
    if let Some(content) = json
        .get("choices")
        .and_then(|c| c.get(0))
        .and_then(|c0| c0.get("message"))
        .and_then(|m| m.get("content"))
        .and_then(|v| v.as_str())
    {
        return Ok(Value::String(content.to_string()));
    }
    if let Some(content) = json
        .get("message")
        .and_then(|m| m.get("content"))
        .and_then(|v| v.as_str())
    {
        return Ok(Value::String(content.to_string()));
    }
    if let Some(s) = json.as_str() {
        return Ok(Value::String(s.to_string()));
    }
    Ok(Value::String(json.to_string()))
}

fn signal_to_runtime(s: Signal, line: usize, col: usize) -> RuntimeError {
    match s {
        Signal::Error(e) => e,
        Signal::Return(_) => RuntimeError::new("Return outside function", line, col),
        Signal::Break { line: l, col: c } => RuntimeError::new("Break outside loop", l, c),
        Signal::Continue { line: l, col: c } => RuntimeError::new("Continue outside loop", l, c),
    }
}

fn value_to_json(v: &Value, line: usize, col: usize) -> Result<serde_json::Value, RuntimeError> {
    Ok(match v {
        Value::Number(n) => {
            if n.fract() == 0.0 && *n >= (i64::MIN as f64) && *n <= (i64::MAX as f64) {
                serde_json::Value::Number(serde_json::Number::from(*n as i64))
            } else {
                serde_json::Number::from_f64(*n)
                    .map(serde_json::Value::Number)
                    .ok_or_else(|| {
                        RuntimeError::new("Cannot encode non-finite number as JSON", line, col)
                    })?
            }
        }
        Value::String(s) => serde_json::Value::String(s.clone()),
        Value::Bool(b) => serde_json::Value::Bool(*b),
        Value::Nil => serde_json::Value::Null,
        Value::List(items) => {
            let mut arr = Vec::new();
            for item in items.borrow().iter() {
                arr.push(value_to_json(item, line, col)?);
            }
            serde_json::Value::Array(arr)
        }
        Value::Dict(entries) => {
            let mut map = serde_json::Map::new();
            for (k, val) in entries.borrow().iter() {
                map.insert(k.clone(), value_to_json(val, line, col)?);
            }
            serde_json::Value::Object(map)
        }
        _ => {
            return Err(RuntimeError::new(
                "This value cannot be converted to JSON",
                line,
                col,
            ));
        }
    })
}

fn json_module_value() -> Value {
    Value::Dict(Rc::new(RefCell::new(vec![
        (
            "parse".to_string(),
            Value::Native(module_member_native("json", "parse").unwrap()),
        ),
        (
            "stringify".to_string(),
            Value::Native(module_member_native("json", "stringify").unwrap()),
        ),
    ])))
}

fn esp32_module_value() -> Value {
    Value::Dict(Rc::new(RefCell::new(vec![
        (
            "millis".to_string(),
            Value::Native(module_member_native("esp32", "millis").unwrap()),
        ),
        (
            "pin_mode".to_string(),
            Value::Native(module_member_native("esp32", "pin_mode").unwrap()),
        ),
        (
            "digital_write".to_string(),
            Value::Native(module_member_native("esp32", "digital_write").unwrap()),
        ),
        (
            "digital_read".to_string(),
            Value::Native(module_member_native("esp32", "digital_read").unwrap()),
        ),
        (
            "analog_read".to_string(),
            Value::Native(module_member_native("esp32", "analog_read").unwrap()),
        ),
        (
            "analog_write".to_string(),
            Value::Native(module_member_native("esp32", "analog_write").unwrap()),
        ),
        (
            "sleep".to_string(),
            Value::Native(module_member_native("esp32", "sleep").unwrap()),
        ),
    ])))
}

fn ai_module_value() -> Value {
    Value::Dict(Rc::new(RefCell::new(vec![(
        "chat".to_string(),
        Value::Native(module_member_native("ai", "chat").unwrap()),
    )])))
}

fn stdlib_members(module: &str) -> &'static [&'static str] {
    match module {
        "math" => &[
            "abs", "min", "max", "floor", "ceil", "sqrt", "round", "pow", "clamp", "random", "sum",
        ],
        "string" => &[
            "len",
            "trim",
            "upper",
            "lower",
            "split",
            "join",
            "replace",
            "contains",
            "starts_with",
            "ends_with",
            "reverse",
            "index_of",
            "slice",
        ],
        "list" => &[
            "len", "range", "sort", "reverse", "sum", "index_of", "slice", "contains", "map",
            "filter", "reduce",
        ],
        "dict" => &["len", "keys", "values", "has", "delete", "get"],
        "fs" => &[
            "read_file",
            "write_file",
            "append_file",
            "file_exists",
            "remove_file",
            "list_dir",
        ],
        "sys" => &["args", "env", "exit", "assert", "type"],
        "time" => &["clock", "now", "delta_time", "sleep", "millis"],
        _ => &[],
    }
}

fn stdlib_module_value(module: &str, globals: &EnvRef) -> Value {
    let members = stdlib_members(module);
    let globals = globals.borrow();
    let entries = members
        .iter()
        .filter_map(|name| {
            globals
                .values
                .get(*name)
                .map(|v| ((*name).to_string(), v.clone()))
        })
        .collect();
    Value::Dict(Rc::new(RefCell::new(entries)))
}

fn module_member_native(module: &str, name: &str) -> Option<NativeFn> {
    match (module, name) {
        ("json", "parse") => Some(NativeFn {
            name: "json.parse".to_string(),
            arity: Some(1),
            func: Rc::new(|_i, args, l, c| {
                let s = expect_string(&args[0], "json.parse() expects JSON string", l, c)?;
                let v: serde_json::Value = serde_json::from_str(&s)
                    .map_err(|e| RuntimeError::new(format!("json.parse(): {}", e), l, c))?;
                Ok(json_to_value(v))
            }),
        }),
        ("json", "stringify") => Some(NativeFn {
            name: "json.stringify".to_string(),
            arity: Some(1),
            func: Rc::new(|_i, args, l, c| {
                let json = value_to_json(&args[0], l, c)?;
                Ok(Value::String(json.to_string()))
            }),
        }),
        ("esp32", "millis") => Some(NativeFn {
            name: "esp32.millis".to_string(),
            arity: Some(0),
            func: Rc::new(|i, _args, _l, _c| {
                Ok(Value::Number(i.sim_start.elapsed().as_millis() as f64))
            }),
        }),
        ("esp32", "sleep") => Some(NativeFn {
            name: "esp32.sleep".to_string(),
            arity: Some(1),
            func: Rc::new(|_i, args, l, c| {
                let ms =
                    expect_number(&args[0], "esp32.sleep() expects milliseconds number", l, c)?;
                if ms < 0.0 {
                    return Err(RuntimeError::new(
                        "esp32.sleep() expects non-negative milliseconds",
                        l,
                        c,
                    ));
                }
                std::thread::sleep(Duration::from_millis(ms as u64));
                Ok(Value::Nil)
            }),
        }),
        ("esp32", "pin_mode") => Some(NativeFn {
            name: "esp32.pin_mode".to_string(),
            arity: Some(2),
            func: Rc::new(|i, args, l, c| {
                let pin = expect_int_pin(&args[0], l, c)?;
                let mode = expect_string(&args[1], "pin_mode() expects mode string", l, c)?;
                let mode_l = mode.to_lowercase();
                if mode_l != "input" && mode_l != "output" {
                    return Err(RuntimeError::new(
                        "pin_mode() mode must be \"input\" or \"output\"",
                        l,
                        c,
                    ));
                }
                let mut pins = i.pins.borrow_mut();
                let entry = pins.entry(pin).or_default();
                entry.mode = mode_l;
                Ok(Value::Nil)
            }),
        }),
        ("esp32", "digital_write") => Some(NativeFn {
            name: "esp32.digital_write".to_string(),
            arity: Some(2),
            func: Rc::new(|i, args, l, c| {
                let pin = expect_int_pin(&args[0], l, c)?;
                let bit = match &args[1] {
                    Value::Bool(b) => *b,
                    Value::Number(n) => *n != 0.0,
                    _ => {
                        return Err(RuntimeError::new(
                            "digital_write() expects bool or number value",
                            l,
                            c,
                        ));
                    }
                };
                let mut pins = i.pins.borrow_mut();
                let entry = pins.entry(pin).or_default();
                if entry.mode.is_empty() {
                    entry.mode = "output".to_string();
                }
                entry.digital = bit;
                Ok(Value::Nil)
            }),
        }),
        ("esp32", "digital_read") => Some(NativeFn {
            name: "esp32.digital_read".to_string(),
            arity: Some(1),
            func: Rc::new(|i, args, l, c| {
                let pin = expect_int_pin(&args[0], l, c)?;
                let pins = i.pins.borrow();
                let bit = pins.get(&pin).map(|p| p.digital).unwrap_or(false);
                Ok(Value::Number(if bit { 1.0 } else { 0.0 }))
            }),
        }),
        ("esp32", "analog_read") => Some(NativeFn {
            name: "esp32.analog_read".to_string(),
            arity: Some(1),
            func: Rc::new(|i, args, l, c| {
                let pin = expect_int_pin(&args[0], l, c)?;
                let pins = i.pins.borrow();
                let v = pins.get(&pin).map(|p| p.analog).unwrap_or(0.0);
                Ok(Value::Number(v))
            }),
        }),
        ("esp32", "analog_write") => Some(NativeFn {
            name: "esp32.analog_write".to_string(),
            arity: Some(2),
            func: Rc::new(|i, args, l, c| {
                let pin = expect_int_pin(&args[0], l, c)?;
                let v = expect_number(&args[1], "analog_write() expects number value", l, c)?;
                let mut pins = i.pins.borrow_mut();
                let entry = pins.entry(pin).or_default();
                if entry.mode.is_empty() {
                    entry.mode = "output".to_string();
                }
                entry.analog = v;
                Ok(Value::Nil)
            }),
        }),
        ("ai", "chat") => Some(NativeFn {
            name: "ai.chat".to_string(),
            arity: None,
            func: Rc::new(|_i, args, l, c| ai_chat_impl(&args, l, c)),
        }),
        _ => None,
    }
}

fn json_to_value(v: serde_json::Value) -> Value {
    match v {
        serde_json::Value::Null => Value::Nil,
        serde_json::Value::Bool(b) => Value::Bool(b),
        serde_json::Value::Number(n) => Value::Number(n.as_f64().unwrap_or(0.0)),
        serde_json::Value::String(s) => Value::String(s),
        serde_json::Value::Array(arr) => Value::List(Rc::new(RefCell::new(
            arr.into_iter().map(json_to_value).collect(),
        ))),
        serde_json::Value::Object(map) => {
            let entries = map
                .into_iter()
                .map(|(k, v)| (k, json_to_value(v)))
                .collect();
            Value::Dict(Rc::new(RefCell::new(entries)))
        }
    }
}

fn value_cmp(a: &Value, b: &Value) -> std::cmp::Ordering {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => {
            x.partial_cmp(y).unwrap_or(std::cmp::Ordering::Equal)
        }
        _ => a.stringify().cmp(&b.stringify()),
    }
}

fn as_nums(
    l: Value,
    r: Value,
    line: usize,
    col: usize,
    op: &str,
) -> Result<(f64, f64), RuntimeError> {
    match (l, r) {
        (Value::Number(a), Value::Number(b)) => Ok((a, b)),
        _ => Err(RuntimeError::new(
            format!("Operands for '{}' must be numbers", op),
            line,
            col,
        )),
    }
}

fn num_bin(
    l: Value,
    r: Value,
    line: usize,
    col: usize,
    f: fn(f64, f64) -> f64,
    op: &str,
) -> Result<Value, RuntimeError> {
    let (a, b) = as_nums(l, r, line, col, op)?;
    Ok(Value::Number(f(a, b)))
}

impl Default for Interpreter {
    fn default() -> Self {
        Self::new()
    }
}
