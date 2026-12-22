#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Literal(Literal),
    Variable {
        name: String,
        line: usize,
        col: usize,
    },
    Assign {
        name: String,
        value: Box<Expr>,
        line: usize,
        col: usize,
    },
    /// Interpolated string: "Hello, {name}".
    Template {
        parts: Vec<TemplatePart>,
        line: usize,
        col: usize,
    },
    Unary {
        op: UnaryOp,
        right: Box<Expr>,
        line: usize,
        col: usize,
    },
    Binary {
        left: Box<Expr>,
        op: BinaryOp,
        right: Box<Expr>,
        line: usize,
        col: usize,
    },
    Logical {
        left: Box<Expr>,
        op: LogicalOp,
        right: Box<Expr>,
        line: usize,
        col: usize,
    },
    /// `value as string` / `value as num`.
    Cast {
        object: Box<Expr>,
        target: CastType,
        line: usize,
        col: usize,
    },
    Call {
        callee: Box<Expr>,
        args: Vec<Expr>,
        line: usize,
        col: usize,
    },
    /// `read "prompt"`.
    Read {
        prompt: Option<Box<Expr>>,
        line: usize,
        col: usize,
    },
    List {
        elements: Vec<Expr>,
        line: usize,
        col: usize,
    },
    Dict {
        entries: Vec<(String, Expr)>,
        line: usize,
        col: usize,
    },
    Index {
        object: Box<Expr>,
        index: Box<Expr>,
        line: usize,
        col: usize,
    },
    IndexAssign {
        object: Box<Expr>,
        index: Box<Expr>,
        value: Box<Expr>,
        line: usize,
        col: usize,
    },
    /// `user.name`
    Member {
        object: Box<Expr>,
        name: String,
        line: usize,
        col: usize,
    },
    /// `user.age = 16`
    MemberAssign {
        object: Box<Expr>,
        name: String,
        value: Box<Expr>,
        line: usize,
        col: usize,
    },
    /// `nums << 3`
    Push {
        object: Box<Expr>,
        value: Box<Expr>,
        line: usize,
        col: usize,
    },
    /// `nums >>`
    Pop {
        object: Box<Expr>,
        line: usize,
        col: usize,
    },
    /// `expr?` - soft error: catch runtime error and return nil
    Try {
        expr: Box<Expr>,
        line: usize,
        col: usize,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum TemplatePart {
    Text(String),
    Expr(Expr),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CastType {
    String,
    Num,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Literal {
    Number(f64),
    String(String),
    Bool(bool),
    Nil,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOp {
    Neg,
    Not,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogicalOp {
    And,
    Or,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Stmt {
    Expr(Expr),
    Say {
        expr: Expr,
        line: usize,
        col: usize,
    },
    VarDecl {
        name: String,
        initializer: Expr,
        line: usize,
        col: usize,
    },
    /// `name ?= expr` - assign only when name is missing or nil.
    DefaultAssign {
        name: String,
        initializer: Expr,
        line: usize,
        col: usize,
    },
    If {
        condition: Expr,
        then_branch: Vec<Stmt>,
        else_branch: Option<Vec<Stmt>>,
        line: usize,
        col: usize,
    },
    While {
        condition: Expr,
        body: Vec<Stmt>,
        line: usize,
        col: usize,
    },
    For {
        name: String,
        iterable: Expr,
        body: Vec<Stmt>,
        line: usize,
        col: usize,
    },
    Function {
        name: String,
        params: Vec<String>,
        body: Vec<Stmt>,
        line: usize,
        col: usize,
    },
    Return {
        value: Option<Expr>,
        line: usize,
        col: usize,
    },
    Break {
        line: usize,
        col: usize,
    },
    Continue {
        line: usize,
        col: usize,
    },
    /// `use http` or `use json >> parse` (v0.2 stubs and stdlib modules).
    Use {
        module: String,
        selector: Option<String>,
        line: usize,
        col: usize,
    },
    /// `use "lib.wbl"`, `use "lib.wbl" as alias`, `use "lib.wbl" >> name` (v1 modules).
    Import {
        path: String,
        alias: Option<String>,
        selector: Option<String>,
        line: usize,
        col: usize,
    },
    /// `try { ... } catch [err] { ... }` (v1).
    Try {
        body: Vec<Stmt>,
        catch_name: Option<String>,
        catch_body: Vec<Stmt>,
        line: usize,
        col: usize,
    },
    /// `throw expr` (v1).
    Throw {
        expr: Expr,
        line: usize,
        col: usize,
    },
}
