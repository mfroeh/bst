use std::iter::FusedIterator;

use crate::{
    Node,
    NodeKind::{self, Sentinel},
    NodePtr, RedBlackTree,
};

/// An iterator over shared references of the nodes of a [RedBlackTree].
///
/// This `struct` is created by the [`iter_node`] method on [RedBlackTree] or [Node].
///
/// [`iter_node`]: RedBlackTree::iter_node
#[derive(Debug)]
pub struct IterNode<'a, T> {
    pub(crate) stack: Vec<(&'a Node<T>, bool)>,
}

impl<'a, T> Iterator for IterNode<'a, T> {
    type Item = &'a Node<T>;

    fn next(&mut self) -> Option<Self::Item> {
        if let Some((top, recursed)) = self.stack.pop() {
            let top = if !recursed {
                self.stack.push((top, true));

                let mut x = top;
                while let NodeKind::Node(ref left) = x.left {
                    x = left;
                    self.stack.push((left, true));
                }

                self.stack.pop().unwrap().0
            } else {
                top
            };

            if let NodeKind::Node(ref right) = top.right {
                self.stack.push((right, false));
            }
            return Some(top);
        }
        None
    }
}

impl<'a, T> FusedIterator for IterNode<'a, T> {}

/// An iterator over shared references of the values of a [RedBlackTree].
///
/// This `struct` is created by the [`iter`] method on [RedBlackTree] or [Node].
///
/// [`iter`]: RedBlackTree::iter
#[derive(Debug)]
pub struct Iter<'a, T> {
    pub(crate) iter_node: IterNode<'a, T>,
}

impl<'a, T> Iterator for Iter<'a, T> {
    type Item = &'a T;

    fn next(&mut self) -> Option<Self::Item> {
        self.iter_node.next().map(|n| &n.t)
    }
}

impl<T> FusedIterator for Iter<'_, T> {}

impl<'a, T> IntoIterator for &'a Node<T> {
    type Item = &'a T;
    type IntoIter = Iter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<'a, T> IntoIterator for &'a RedBlackTree<T> {
    type Item = &'a T;
    type IntoIter = Iter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

/// An iterator over owned values of the values of a [RedBlackTree].
///
/// This `struct` is created by the [`into_iter`] method on [RedBlackTree] (provided by the [`IntoIterator`] trait).
///
/// [`into_iter`]: IntoIterator::into_iter
#[derive(Debug)]
pub struct IntoIter<T> {
    stack: Vec<(NodePtr<T>, bool)>,
}

impl<T> Iterator for IntoIter<T> {
    type Item = T;

    fn next(&mut self) -> Option<Self::Item> {
        if let Some((top, recursed)) = self.stack.pop() {
            let top = if !recursed {
                self.stack.push((top, true));

                let mut x = top;
                while let NodeKind::Node(left) = x.left {
                    x = left;
                    self.stack.push((left, true));
                }

                self.stack.pop().unwrap().0
            } else {
                top
            };

            let Node { right, t, .. } = Box::into_inner(unsafe { Box::from_raw(top.0.as_ptr()) });
            if let Some(right) = right.node() {
                self.stack.push((right, false));
            }
            return Some(t);
        }
        None
    }
}

impl<T> FusedIterator for IntoIter<T> {}

impl<T> IntoIterator for RedBlackTree<T> {
    type Item = T;
    type IntoIter = IntoIter<T>;

    fn into_iter(mut self) -> Self::IntoIter {
        if let Some(root) = self.root.node() {
            self.root = Sentinel;
            IntoIter {
                stack: vec![(root, false)],
            }
        } else {
            IntoIter { stack: vec![] }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use quickcheck_macros::quickcheck;

    #[test]
    fn works_iter() {
        let tree = RedBlackTree::from_iter([243, 116, 212, 255, 177]);
        assert_eq!(
            tree.iter().map(|n| n).cloned().collect::<Vec<i32>>(),
            &[116, 177, 212, 243, 255]
        );
    }

    #[test]
    fn works_into_iter() {
        let tree = RedBlackTree::from_iter([15, 6, 3, 2, 4, 18]);
        assert_eq!(
            tree.into_iter().map(|n| n).collect::<Vec<i32>>(),
            &[2, 3, 4, 6, 15, 18]
        );
    }

    #[quickcheck]
    #[cfg_attr(miri, ignore)]
    fn iter_is_sorted(bst: RedBlackTree<i64>) {
        assert!(bst.iter().is_sorted())
    }

    #[quickcheck]
    #[cfg_attr(miri, ignore)]
    fn iter_contains_all(bst: RedBlackTree<i64>) {
        let len = bst.len();
        assert_eq!(bst.into_iter().count(), len);
    }

    #[quickcheck]
    #[cfg_attr(miri, ignore)]
    fn into_iter_is_sorted(bst: RedBlackTree<i64>) {
        assert!(bst.into_iter().is_sorted());
    }

    #[quickcheck]
    #[cfg_attr(miri, ignore)]
    fn into_iter_contains_all(bst: RedBlackTree<i64>) {
        let len = bst.len();
        assert_eq!(bst.into_iter().count(), len);
    }
}
