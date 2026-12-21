//! Radeon driver branch workarounds ported from skuza-oss/vodka v0.8.1
//! (originally iceboerg00/larp-amd 5414ec2, LeagueRaINi larp-amd #1026,
//! VGLALALA/vodka-rdna 6b35050 & 1d86ea3, silverspell03 #3969).
//!
//! AMD RDNA (`amdxc64.dll`) can miscompile `br i1 (xor i1 c, true)` in the
//! sun-shadow 16x16 tile classifier (`9991e29feaa26e3e`) and terrain
//! tessellation shaders, causing direct-light loss and 16x16 shadow blocks.

use super::{Module, Op, Term, Tree, V, pred};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum AmdBranches {
    Off,
    Plain,
    Skinning,
}

impl AmdBranches {
    pub(super) fn for_shader(amd: bool, hash: u64) -> Self {
        match (amd, hash) {
            (true, 0xdd24ff46af3ae6ee) => Self::Skinning,
            (true, _) => Self::Plain,
            (false, _) => Self::Off,
        }
    }
}

fn common_dom(tree: &Tree, mut a: usize, mut b: usize) -> usize {
    while a != b {
        while tree.rpo[a] > tree.rpo[b] {
            a = tree.idom[a];
        }
        while tree.rpo[b] > tree.rpo[a] {
            b = tree.idom[b];
        }
    }
    a
}

impl Module {
    /// Rewrite `br i1 (xor i1 c, true), t, f` to `br i1 c, f, t` so `amdxc64`
    /// never sees a negated branch condition on AMD RDNA.
    pub(super) fn branch_on_plain_conditions(&mut self) -> bool {
        let mut changed = false;
        for b in 0..self.blocks.len() {
            let Some(Term::CondBr(mut c, mut t, mut f)) = self.blocks[b].term else {
                continue;
            };
            if t == f {
                continue;
            }
            for _ in 0..64 {
                let Some(inner) = self.bool_not(c) else { break };
                c = inner;
                std::mem::swap(&mut t, &mut f);
                changed = true;
            }
            self.blocks[b].term = Some(Term::CondBr(c, t, f));
        }
        changed
    }

    /// Fold repeated count==0 check behind a not-found join in `0xdd24ff46af3ae6ee`
    /// on AMD RDNA (LeagueRaINi larp-amd #1026 / hodenbaer #1489).
    pub(super) fn fold_ped_search(&mut self) -> bool {
        if self.blocks.is_empty() {
            return false;
        }
        let tree = self.dominator_tree();
        let compare = |test: V, k: u32| {
            let V::Inst(i) = test else { return None };
            let Op::Cmp(op, a, b) = self.insts[i as usize].op else {
                return None;
            };
            if !matches!(op, pred::EQ | pred::NE) {
                return None;
            }
            let constant = Some((32, u64::from(k)));
            if self.int_k(a) == constant {
                Some((b, op == pred::EQ))
            } else if self.int_k(b) == constant {
                Some((a, op == pred::EQ))
            } else {
                None
            }
        };
        for &join in &tree.order {
            let Some(Term::CondBr(test, yes, no)) = self.blocks[join].term else {
                continue;
            };
            let Some((V::Inst(phi), equal)) = compare(test, u32::MAX) else {
                continue;
            };
            let found = if equal { no } else { yes };
            if yes == no
                || found == 0
                || tree.preds[found][..] != [join]
                || !self.blocks[join].phis.contains(&phi)
            {
                continue;
            }
            let Op::Phi(incoming) = &self.insts[phi as usize].op else {
                continue;
            };
            let missing = |v| self.int_k(v) == Some((32, u64::from(u32::MAX)));
            if !incoming.iter().any(|&(v, _)| missing(v))
                || incoming.len() != tree.preds[join].len()
                || incoming
                    .iter()
                    .any(|&(_, from)| !tree.preds[join].contains(&from))
                || tree.preds[join]
                    .iter()
                    .any(|p| !incoming.iter().any(|(_, from)| from == p))
            {
                continue;
            }
            let Some(mut arm) = incoming
                .iter()
                .filter_map(|&(v, from)| (!missing(v)).then_some(from))
                .reduce(|a, b| common_dom(&tree, a, b))
            else {
                continue;
            };
            while arm != 0 {
                if let [first] = tree.preds[arm][..]
                    && tree.dominates(first, join)
                    && !tree.dominates(arm, join)
                    && let Some(Term::CondBr(c, t, f)) = self.blocks[first].term
                    && t != f
                    && let Some((V::Inst(_), empty)) = compare(c, 0)
                    && arm == (if empty { f } else { t })
                    && let Some((again, t, f)) =
                        tree.order.iter().find_map(|&b| match self.blocks[b].term {
                            Some(Term::CondBr(test, t, f))
                                if test == c && t != f && tree.dominates(found, b) =>
                            {
                                Some((b, t, f))
                            }
                            _ => None,
                        })
                {
                    let known = self.bool(!empty);
                    self.blocks[again].term = Some(Term::CondBr(known, t, f));
                    return true;
                }
                arm = tree.idom[arm];
            }
        }
        false
    }
}
