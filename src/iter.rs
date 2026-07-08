use std::iter::FusedIterator;

use crate::{BinarySearchTree, Node::Sentinel, NodePtr, RealNode};

#[derive(Debug)]
pub struct IterNode<'a, T> {
    pub(crate) stack: Vec<(&'a RealNode<T>, bool)>,
}

impl<'a, T> Iterator for IterNode<'a, T> {
    type Item = &'a RealNode<T>;

    fn next(&mut self) -> Option<Self::Item> {
        if let Some((top, recursed)) = self.stack.pop() {
            let top = if !recursed {
                self.stack.push((top, true));

                let mut x = top;
                while let Some(left) = x.left.as_node().map(|l| unsafe { l.as_ref() }) {
                    x = left;
                    self.stack.push((left, true));
                }

                self.stack.pop().unwrap().0
            } else {
                top
            };

            if let Some(right) = top.right.as_node().map(|r| unsafe { r.as_ref() }) {
                self.stack.push((right, false));
            }
            return Some(top);
        }
        None
    }
}

impl<'a, T> FusedIterator for IterNode<'a, T> {}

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

impl<'a, T> IntoIterator for &'a RealNode<T> {
    type Item = &'a T;
    type IntoIter = Iter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<'a, T> IntoIterator for &'a BinarySearchTree<T> {
    type Item = &'a T;
    type IntoIter = Iter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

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
                while let Some(left) = unsafe { x.as_ref() }.left.as_node() {
                    x = left;
                    self.stack.push((left, true));
                }

                self.stack.pop().unwrap().0
            } else {
                top
            };

            let RealNode { right, t, .. } = Box::into_inner(unsafe { Box::from_raw(top.as_ptr()) });
            if let Some(right) = right.as_node() {
                self.stack.push((right, false));
            }
            return Some(t);
        }
        None
    }
}

impl<T> FusedIterator for IntoIter<T> {}

impl<T> IntoIterator for BinarySearchTree<T> {
    type Item = T;
    type IntoIter = IntoIter<T>;

    fn into_iter(mut self) -> Self::IntoIter {
        if let Some(root) = self.root.as_node() {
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
        let tree = BinarySearchTree::from_iter([243, 116, 212, 255, 177]);
        assert_eq!(
            tree.iter().map(|n| n).cloned().collect::<Vec<i32>>(),
            &[116, 177, 212, 243, 255]
        );
    }

    #[test]
    fn works_into_iter() {
        let tree = BinarySearchTree::from_iter([15, 6, 3, 2, 4, 18]);
        assert_eq!(
            tree.into_iter().map(|n| n).collect::<Vec<i32>>(),
            &[2, 3, 4, 6, 15, 18]
        );
    }

    #[quickcheck]
    #[cfg_attr(miri, ignore)]
    fn iter_is_sorted(bst: BinarySearchTree<i64>) -> bool {
        bst.iter().is_sorted()
    }

    #[quickcheck]
    #[cfg_attr(miri, ignore)]
    fn iter_contains_all(bst: BinarySearchTree<i64>) -> bool {
        let len = bst.len();
        bst.into_iter().count() == len
    }

    #[quickcheck]
    #[cfg_attr(miri, ignore)]
    fn into_iter_is_sorted(bst: BinarySearchTree<i64>) -> bool {
        bst.into_iter().is_sorted()
    }

    #[quickcheck]
    #[cfg_attr(miri, ignore)]
    fn into_iter_contains_all(bst: BinarySearchTree<i64>) -> bool {
        let len = bst.len();
        bst.into_iter().count() == len
    }
}
