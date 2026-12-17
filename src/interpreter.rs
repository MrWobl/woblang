use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt;
use std::io::{self, Write};
use std::rc::Rc;

use crate::ast::{BinaryOp, Expr, Literal, LogicalOp, Stmt, UnaryOp};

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

#[derive(Clone)]
pub struct NativeFn {
    pub name: String,
    pub arity: usize,
    pub func: fn(&mut Interpreter, Vec<Value>, usize, usize) -> Result<Value, RuntimeError>,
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
            _ => false,
        }
    }
}

impl Value {
    pub fn stringify(&self) -> String {
        match self {
            Value::Number(n) => {
                if n.fract() == 0.0 {
                    // avoid "-0"
                    let i = *n as i64;
                    if (i as f64) == *n {
                        return i.to_string();
                    }
                }
                n.to_string()
            }
            Value::String(s) => s.clone(),
            Value::Bool(b) => {
                if *b {
                    "true".to_string()
                } else {
                    "false".to_string()
                }
            }
            Value::Nil => "nil".to_string(),
            Value::List(items) => {
                let parts: Vec<String> = items.borrow().iter().map(|v| v.stringify()).collect();
                format!("[{}]", parts.join(", "))
            }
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
        if let Some(p) = parent {
            return Environment::exists(&p, name);
        }
        false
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
        // builtins
        Environment::define(
            &interp.globals,
            "clock".to_string(),
            Value::Native(NativeFn {
                name: "clock".to_string(),
                arity: 0,
                func: |_i, _args, _l, _c| {
                    use std::time::{SystemTime, UNIX_EPOCH};
                    let now = SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .unwrap_or_default();
                    Ok(Value::Number(now.as_secs_f64()))
                },
            }),
        );
        Environment::define(
            &interp.globals,
            "len".to_string(),
            Value::Native(NativeFn {
                name: "len".to_string(),
                arity: 1,
                func: |_i, args, l, c| match &args[0] {
                    Value::String(s) => Ok(Value::Number(s.chars().count() as f64)),
                    Value::List(items) => Ok(Value::Number(items.borrow().len() as f64)),
                    _ => Err(RuntimeError::new("len() expects a string or list", l, c)),
                },
            }),
        );
        Environment::define(
            &interp.globals,
            "push".to_string(),
            Value::Native(NativeFn {
                name: "push".to_string(),
                arity: 2,
                func: |_i, args, l, c| match &args[0] {
                    Value::List(items) => {
                        items.borrow_mut().push(args[1].clone());
                        Ok(Value::Nil)
                    }
                    _ => Err(RuntimeError::new("push() expects (list, value)", l, c)),
                },
            }),
        );
        Environment::define(
            &interp.globals,
            "range".to_string(),
            Value::Native(NativeFn {
                name: "range".to_string(),
                arity: 1,
                func: |_i, args, l, c| {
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
                },
            }),
        );
        Environment::define(
            &interp.globals,
            "str".to_string(),
            Value::Native(NativeFn {
                name: "str".to_string(),
                arity: 1,
                func: |_i, args, _l, _c| Ok(Value::String(args[0].stringify())),
            }),
        );
        Environment::define(
            &interp.globals,
            "num".to_string(),
            Value::Native(NativeFn {
                name: "num".to_string(),
                arity: 1,
                func: |_i, args, l, c| match &args[0] {
                    Value::Number(n) => Ok(Value::Number(*n)),
                    Value::String(s) => s.trim().parse::<f64>().map(Value::Number).map_err(|_| {
                        RuntimeError::new(format!("Cannot convert to number: {:?}", s), l, c)
                    }),
                    Value::Bool(b) => Ok(Value::Number(if *b { 1.0 } else { 0.0 })),
                    _ => Err(RuntimeError::new("Cannot convert to number", l, c)),
                },
            }),
        );
        interp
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
            Stmt::Print { expr, .. } => {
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
                // if exists in any scope, assign (simple ergonomics / REPL)
                if env_contains(&self.env, name) {
                    Environment::assign(&self.env, name, value, *line, *col)?;
                } else {
                    Environment::define(&self.env, name.clone(), value);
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
                    Value::String(sv) => sv.chars().map(|c| Value::String(c.to_string())).collect(),
                    _ => {
                        return Err(Signal::Error(RuntimeError::new(
                            "for loop expects a list or string",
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
        }
    }

    fn execute_block(&mut self, statements: &[Stmt], env: EnvRef) -> Result<(), Signal> {
        let previous = self.env.clone();
        self.env = env;
        let mut result = Ok(());
        for stmt in statements {
            match self.execute(stmt) {
                Ok(()) => {}
                Err(s) => {
                    result = Err(s);
                    break;
                }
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
                if env_contains(&self.env, name) {
                    Environment::assign(&self.env, name, v.clone(), *line, *col)?;
                } else {
                    // simple behavior: allow assignment as creation
                    Environment::define(&self.env, name.clone(), v.clone());
                }
                Ok(v)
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
            Expr::List { elements, .. } => {
                let mut out = Vec::new();
                for e in elements {
                    out.push(self.eval_expr(e)?);
                }
                Ok(Value::List(Rc::new(RefCell::new(out))))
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
                    _ => Err(Signal::Error(RuntimeError::new(
                        "Only lists and strings support indexing",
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
                    (Value::List(_), _) => Err(Signal::Error(RuntimeError::new(
                        "List index must be a number",
                        *line,
                        *col,
                    ))),
                    _ => Err(Signal::Error(RuntimeError::new(
                        "Index assignment is supported only for lists",
                        *line,
                        *col,
                    ))),
                }
            }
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
            Expr::Input { prompt, line, col } => {
                if let Some(p) = prompt {
                    let v = self.eval_expr(p)?;
                    print!("{}", v.stringify());
                    io::stdout().flush().ok();
                }
                let mut buf = String::new();
                match io::stdin().read_line(&mut buf) {
                    Ok(0) => Ok(Value::Nil),
                    Ok(_) => {
                        // trim trailing newline(s)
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
                if args.len() != nf.arity {
                    return Err(Signal::Error(RuntimeError::new(
                        format!(
                            "Native function '{}' expected {} args but got {}",
                            nf.name,
                            nf.arity,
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

fn env_contains(env: &EnvRef, name: &str) -> bool {
    Environment::exists(env, name)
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
