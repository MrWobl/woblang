use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt;
use std::io::{self, Write};
use std::rc::Rc;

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
}

pub struct Interpreter {
    pub globals: EnvRef,
    env: EnvRef,
}

impl Interpreter {
    pub fn new() -> Self {
        let globals = Environment::new(None);
        let interp = Self {
            globals: globals.clone(),
            env: globals.clone(),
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
            use std::time::{SystemTime, UNIX_EPOCH};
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

        interp.define_native("range", Some(1), |_i, args, l, c| {
            let n = match &args[0] {
                Value::Number(n) => *n,
                _ => return Err(RuntimeError::new("range() expects a number", l, c)),
            };
            if n < 0.0 || n.fract() != 0.0 {
                return Err(RuntimeError::new(
                    "range() expects a non-negative integer",
                    l,
                    c,
                ));
            }
            let mut out = Vec::new();
            let mut i = 0.0;
            while i < n {
                out.push(Value::Number(i));
                i += 1.0;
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

        interp.define_native("upper", Some(1), |_i, args, l, c| match &args[0] {
            Value::String(s) => Ok(Value::String(s.to_uppercase())),
            _ => Err(RuntimeError::new("upper() expects a string", l, c)),
        });

        interp.define_native("lower", Some(1), |_i, args, l, c| match &args[0] {
            Value::String(s) => Ok(Value::String(s.to_lowercase())),
            _ => Err(RuntimeError::new("lower() expects a string", l, c)),
        });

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
            Stmt::Use {
                module,
                selector,
                line,
                col,
            } => {
                if let Some(func_name) = selector {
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
                                    format!("'{}' is a stub (not implemented in v0.2)", stub_name),
                                    l,
                                    c,
                                ))
                            }),
                        }),
                    );
                } else {
                    Environment::define(&self.env, module.clone(), Value::Module(module.clone()));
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
                        let stub_name = format!("{}.{}", module, name);
                        Ok(Value::Native(NativeFn {
                            name: stub_name.clone(),
                            arity: None,
                            func: Rc::new(move |_i, _args, l, c| {
                                Err(RuntimeError::new(
                                    format!("'{}' is a stub (not implemented in v0.2)", stub_name),
                                    l,
                                    c,
                                ))
                            }),
                        }))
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
