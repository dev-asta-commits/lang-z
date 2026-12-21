//! Lexical environments: a chain of scopes, shared via `Rc<RefCell<_>>`.

use crate::value::Value;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

pub type EnvRef = Rc<RefCell<Env>>;

pub struct Env {
    vars: HashMap<String, Binding>,
    parent: Option<EnvRef>,
}

struct Binding {
    value: Value,
    mutable: bool,
}

pub enum AssignError {
    Undefined,
    Immutable,
}

impl Env {
    pub fn global() -> EnvRef {
        Rc::new(RefCell::new(Env {
            vars: HashMap::new(),
            parent: None,
        }))
    }

    pub fn child(parent: &EnvRef) -> EnvRef {
        Rc::new(RefCell::new(Env {
            vars: HashMap::new(),
            parent: Some(Rc::clone(parent)),
        }))
    }

    /// Defines (or redefines, in this scope only) a binding.
    pub fn define(env: &EnvRef, name: &str, value: Value, mutable: bool) {
        env.borrow_mut()
            .vars
            .insert(name.to_string(), Binding { value, mutable });
    }

    pub fn get(env: &EnvRef, name: &str) -> Option<Value> {
        let scope = env.borrow();
        match scope.vars.get(name) {
            Some(b) => Some(b.value.clone()),
            None => scope.parent.as_ref().and_then(|p| Env::get(p, name)),
        }
    }

    pub fn assign(env: &EnvRef, name: &str, value: Value) -> Result<(), AssignError> {
        let mut scope = env.borrow_mut();
        if let Some(binding) = scope.vars.get_mut(name) {
            if !binding.mutable {
                return Err(AssignError::Immutable);
            }
            binding.value = value;
            return Ok(());
        }
        match scope.parent.clone() {
            Some(parent) => {
                drop(scope);
                Env::assign(&parent, name, value)
            }
            None => Err(AssignError::Undefined),
        }
    }
}
