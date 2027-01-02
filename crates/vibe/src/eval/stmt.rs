use super::*;

impl<'a, H: Host> Engine<'a, H> {
    /// Evaluates a block.
    pub(crate) fn eval_block(&mut self, block: &Block, env: &mut Env) -> Result<Flow, Diagnostic> {
        let mut last = Value::Null;
        for s in &block.stmts {
            match self.eval_stmt(s, env)? {
                Flow::Return(v) => return Ok(Flow::Return(v)),
                Flow::Next(v) => last = v,
            }
        }
        Ok(Flow::Next(last))
    }

    /// Evaluates a function or hook body, bounding `?` (`ExprKind::Try`) early-return propagation.
    pub(crate) fn run_function_body(
        &mut self,
        block: &Block,
        env: &mut Env,
    ) -> Result<Value, Diagnostic> {
        self.fn_depth += 1;
        let res = self.eval_block(block, env);
        self.fn_depth -= 1;
        match res {
            Ok(Flow::Return(v) | Flow::Next(v)) => Ok(v),
            Err(err) => {
                if let Some(v) = self.try_return.take() {
                    Ok(v)
                } else {
                    Err(err)
                }
            }
        }
    }

    /// Evaluates a statement, catching `?` early returns within an active function/hook frame.
    pub(crate) fn eval_stmt(&mut self, stmt: &Stmt, env: &mut Env) -> Result<Flow, Diagnostic> {
        match self.eval_stmt_inner(stmt, env) {
            Ok(flow) => Ok(flow),
            Err(err) => {
                if self.fn_depth > 0 {
                    if let Some(v) = self.try_return.take() {
                        return Ok(Flow::Return(v));
                    }
                }
                Err(err)
            }
        }
    }

    fn eval_stmt_inner(&mut self, stmt: &Stmt, env: &mut Env) -> Result<Flow, Diagnostic> {
        self.budget.tick(stmt.span())?;
        match stmt {
            Stmt::Let {
                name,
                value,
                mutable,
                ..
            } => {
                let v = if let Some(e) = value {
                    self.eval_expr(e, env)?
                } else {
                    Value::Null
                };
                env.vars.insert(name.clone(), v);
                if *mutable {
                    env.mutables.insert(name.clone());
                } else {
                    env.mutables.remove(name);
                }
                Ok(Flow::Next(Value::Null))
            }
            Stmt::LetPat {
                pattern,
                value,
                mutable,
                ..
            } => {
                let v = self.eval_expr(value, env)?;
                if !match_pat(pattern, &v, env) {
                    return Err(Diagnostic::new(
                        DiagCode::E600,
                        stmt.span(),
                        "destructuring let pattern failed to match",
                    ));
                }
                if *mutable {
                    let mut names = Vec::new();
                    collect_pat_idents(pattern, &mut names);
                    for n in names {
                        env.mutables.insert(n);
                    }
                }
                Ok(Flow::Next(Value::Null))
            }
            Stmt::Assign {
                target,
                value,
                span,
            } => {
                let n = target.ident_name().ok_or_else(|| Diagnostic::new(
                    DiagCode::E701,
                    *span,
                    "assignment target must be a mutable whole binding; member/index assignment is unsupported in vibe-0.1",
                ))?;
                // Admission precedes the RHS, which can dispatch real effects.
                if !env.mutables.contains(n) {
                    return Err(Diagnostic::new(
                        DiagCode::E701,
                        *span,
                        format!(
                            "cannot assign to immutable binding `{n}` (declare with `let mut`)"
                        ),
                    ));
                }
                let v = self.eval_expr(value, env)?;
                env.vars.insert(n.to_string(), v.clone());
                Ok(Flow::Next(v))
            }
            Stmt::If {
                cond,
                then_block,
                else_block,
                ..
            } => {
                if self.eval_expr(cond, env)?.is_truthy() {
                    self.eval_block(then_block, env)
                } else if let Some(e) = else_block {
                    self.eval_stmt(e, env)
                } else {
                    Ok(Flow::Next(Value::Null))
                }
            }
            Stmt::For {
                name, iter, body, ..
            } => {
                let list = self.eval_expr(iter, env)?;
                let xs = match list {
                    Value::List(xs) => xs,
                    _ => {
                        return Err(Diagnostic::new(
                            DiagCode::E600,
                            stmt.span(),
                            "for-loop needs a list",
                        ))
                    }
                };
                let mut last = Value::Null;
                for x in xs {
                    env.vars.insert(name.clone(), x);
                    match self.eval_block(body, env)? {
                        Flow::Return(v) => return Ok(Flow::Return(v)),
                        Flow::Next(v) => last = v,
                    }
                }
                Ok(Flow::Next(last))
            }
            Stmt::While { cond, body, .. } => {
                let mut last = Value::Null;
                while self.eval_expr(cond, env)?.is_truthy() {
                    match self.eval_block(body, env)? {
                        Flow::Return(v) => return Ok(Flow::Return(v)),
                        Flow::Next(v) => last = v,
                    }
                }
                Ok(Flow::Next(last))
            }
            Stmt::Return { value, .. } => {
                let v = if let Some(e) = value {
                    self.eval_expr(e, env)?
                } else {
                    Value::Null
                };
                Ok(Flow::Return(v))
            }
            Stmt::Transaction { body, span, .. } => {
                self.host.graph_begin(*span)?;
                match self.eval_block(body, env) {
                    Ok(Flow::Next(v)) => {
                        self.host.graph_end(*span)?;
                        Ok(Flow::Next(v))
                    }
                    Ok(Flow::Return(v)) => {
                        self.host.graph_abort(*span)?;
                        Ok(Flow::Return(v))
                    }
                    Err(err) => {
                        if self.host.graph_abort(*span).is_err() {
                            self.try_return = None;
                            return Err(err);
                        }
                        if self.fn_depth > 0 {
                            if let Some(v) = self.try_return.take() {
                                return Ok(Flow::Return(v));
                            }
                        }
                        Err(err)
                    }
                }
            }
            Stmt::Block(body) => self.eval_block(body, env),
            Stmt::Effect { expr, .. } | Stmt::Expr { expr, .. } => {
                Ok(Flow::Next(self.eval_expr(expr, env)?))
            }
            Stmt::Yield { value, .. } => {
                let v = if let Some(e) = value {
                    self.eval_expr(e, env)?
                } else {
                    Value::Null
                };
                Ok(Flow::Next(v))
            }
            Stmt::Match {
                scrutinee, arms, ..
            } => {
                let v = self.eval_expr(scrutinee, env)?;
                for arm in arms {
                    if match_pat(&arm.pattern, &v, env) {
                        return match &arm.body {
                            ArmBody::Block(b) => self.eval_block(b, env),
                            ArmBody::Expr(e) => Ok(Flow::Next(self.eval_expr(e, env)?)),
                        };
                    }
                }
                Ok(Flow::Next(Value::Null))
            }
        }
    }
}
