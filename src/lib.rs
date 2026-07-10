//! This module implements a binary search tree in the form of a [Red-black tree](https://en.wikipedia.org/wiki/Red–black_tree), which is an approximately balanced binary search tree.
//!
//! All operations (`insert`, `remove`, `contains`, `min`, `max`, `predecessor`, `successor`)
//! are bound by the height of the tree, which is `O(log n)`.
//!
//! # Examples:
//!
//! [Tree sort](https://en.wikipedia.org/wiki/Tree_sort) in a single line 😀.\
//! Due to the Red-black tree being approximately balanced, this runs in `O(n log n)`.
//! Though it is still not very efficient, since it requires `n` separate allocations (one per node) and it is also not in-place.
//! ```
//! use bst::RedBlackTree;
//! fn treesort<T: Ord>(unsorted: impl IntoIterator<Item = T>) -> Vec<T> {
//!     RedBlackTree::from_iter(unsorted).into_iter().collect()
//! }
//! ```

#![feature(box_into_inner, dropck_eyepatch)]
#![warn(missing_debug_implementations, missing_docs)]

use std::{
    fmt::Debug,
    marker::PhantomData,
    ops::{Deref, DerefMut},
    ptr::NonNull,
};

use crate::{
    Color::{Black, Red},
    NodeKind::Sentinel,
};

/// Iterators over the nodes or values of a [RedBlackTree].
pub mod iter;
pub use iter::{IntoIter, Iter, IterNode};

/// A [Red-black tree](https://en.wikipedia.org/wiki/Red–black_tree) which is an approximately balanced binary search tree.
///
/// All operations (`insert`, `remove`, `contains`, `min`, `max`, `predecessor`, `successor`)
/// are bound by the height of the tree, which is `O(log n)`.
pub struct RedBlackTree<T> {
    root: NodeKind<T>,
    len: usize,
    // Tell the dropck that we will drop a T.
    _owns_t: PhantomData<T>,
}

// SAFETY: We don't access the T itself.
unsafe impl<#[may_dangle] T> Drop for RedBlackTree<T> {
    fn drop(&mut self) {
        self.clear();
    }
}

impl<T> RedBlackTree<T> {
    /// Returns an empty RedBlackTree.
    pub fn new() -> Self {
        Self {
            root: NodeKind::Sentinel,
            len: 0,
            _owns_t: PhantomData,
        }
    }

    /// Inserts the given value into the tree. Duplicates are permitted and will lead to duplicate values in the tree.
    ///
    /// This operation is `O(log n)`.
    pub fn insert(&mut self, t: T)
    where
        T: Ord,
    {
        let mut parent = Sentinel;
        let mut x = self.root;
        while let NodeKind::Node(node) = x {
            parent = x;
            if t <= node.t {
                x = node.left;
            } else {
                x = node.right;
            }
        }

        self.len += 1;
        let node = match parent {
            Sentinel => {
                self.root = NodeKind::Node(Node::new(Sentinel, t));
                self.root.node()
            }
            NodeKind::Node(mut parent) => {
                if t <= parent.t {
                    parent.left = NodeKind::Node(Node::new(NodeKind::Node(parent), t));
                    parent.left.node()
                } else {
                    parent.right = NodeKind::Node(Node::new(NodeKind::Node(parent), t));
                    parent.right.node()
                }
            }
        }
        .unwrap();
        self.insert_fixup(node);
        assert_eq!(self.root.color(), Black);
    }

    /// Removes the first in-order node with the given value from the tree, returning `true` if a value was found and removed.
    ///
    /// This operation is `O(log n)`.
    fn _remove<'t>(&mut self, t: &'t T) -> bool
    where
        T: Ord,
    {
        let _node = {
            let mut x = self.root;
            while let NodeKind::Node(node) = x {
                match t.cmp(&node.t) {
                    std::cmp::Ordering::Less => x = node.left,
                    std::cmp::Ordering::Equal => break,
                    std::cmp::Ordering::Greater => x = node.right,
                }
            }
            if let NodeKind::Node(node) = x
                && &node.t == t
            {
                node
            } else {
                return false;
            }
        };

        todo!();
    }

    /// Returns the minimum value.
    ///
    /// This operation is `O(log n)`.
    /// To obtain the node with the minimum value `&Node<T>` use `max_node()`.
    pub fn min(&self) -> Option<&T> {
        self.min_node().map(|n| &n.t)
    }

    /// Returns the maximum value.
    ///
    /// This operation is `O(log n)`.
    /// To obtain the node with the maximum value, use `max_node()`.
    pub fn max(&self) -> Option<&T> {
        self.max_node().map(|n| &n.t)
    }

    /// Returns the predecessor value, which is the previous in-order value, of the given value.
    ///
    /// This operation is `O(log n)`.
    /// To obtain the predecessor node, use `get_node(t).map_or_default(|n| n.predecessor())`.
    pub fn predecessor<'t>(&self, t: &'t T) -> Option<&T>
    where
        T: Ord,
    {
        self.get_node(t)
            .map_or_default(|n| n.predecessor())
            .map(|n| &n.t)
    }

    /// Returns the successor value, which is the next in-order value, of the given value.
    ///
    /// This operation is `O(log n)`.
    /// To obtain the successor node, use `get_node(t).map_or_default(|n| n.successor())`.
    pub fn successor<'t>(&self, t: &'t T) -> Option<&T>
    where
        T: Ord,
    {
        self.get_node(t)
            .map_or_default(|n| n.successor())
            .map(|n| &n.t)
    }

    /// Returns `true` if the tree contains the given value.
    ///
    /// This operation is `O(log n)`.
    pub fn contains(&self, t: &T) -> bool
    where
        T: Ord,
    {
        self.get_node(t).is_some()
    }

    /// Removes all values from the tree.
    ///
    /// This operation is `O(n)` and is equivalent to dropping the tree and creating a new one.
    pub fn clear(&mut self) {
        let mut stack = Vec::new();
        if let NodeKind::Node(root) = self.root {
            stack.push(root);
        }
        self.root = Sentinel;
        while let Some(mut top) = stack.pop() {
            if let NodeKind::Node(left) = top.left {
                stack.push(left);
            }
            if let NodeKind::Node(right) = top.right {
                stack.push(right);
            }
            drop(unsafe { Box::from_raw(NonNull::from_mut(top.0.as_mut()).as_ptr()) });
        }
        self.len = 0;
    }

    /// Returns the root value of the tree.
    ///
    /// This operation is `O(1)`.
    /// To obtain the root node, use `root_node()`.
    pub fn root(&self) -> Option<&T> {
        self.root_node().map(|ro| &ro.t)
    }

    /// Returns the number of elements in the tree.
    pub fn len(&self) -> usize {
        self.len
    }

    /// Returns `true` if the tree contains no elements.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Returns an in-order iterator over shared references of the values in the tree.
    ///
    /// Iterator creation is `O(1)`.
    pub fn iter(&self) -> Iter<'_, T> {
        Iter {
            iter_node: self.iter_node(),
        }
    }
}

impl<T> RedBlackTree<T> {
    /// Finds the node with the given value in the tree and returns it, if it exists.
    ///
    /// This operation is `O(n)`.
    /// If you only need to know whether the value exists, use `contains()`.
    pub fn get_node<'t>(&self, t: &'t T) -> Option<&Node<T>>
    where
        T: Ord,
    {
        let mut x = self.root;
        while let NodeKind::Node(node) = x {
            match t.cmp(&node.t) {
                std::cmp::Ordering::Less => x = node.left,
                std::cmp::Ordering::Equal => return Some(unsafe { node.as_ref() }),
                std::cmp::Ordering::Greater => x = node.right,
            }
        }
        None
    }

    /// Returns the node with the minimum value.
    ///
    /// This operation is `O(log n)`.
    /// To obtain the value directly, use `min`.
    pub fn min_node(&self) -> Option<&Node<T>> {
        self.root.node().map(|ro| unsafe { ro.as_ref() }.min())
    }

    /// Returns the node with the maximum value.
    ///
    /// This operation is `O(log n)`.
    /// To obtain the value directly, use `max`.
    pub fn max_node(&self) -> Option<&Node<T>> {
        self.root.node().map(|ro| unsafe { ro.as_ref() }.max())
    }

    /// Returns the root value of the tree.
    ///
    /// This operation is `O(1)`.
    pub fn root_node(&self) -> Option<&Node<T>> {
        self.root.node().map(|ro| unsafe { ro.as_ref() })
    }

    /// Returns an in-order iterator over shared references of the nodes in the tree.
    ///
    /// Iterator creation is `O(1)`.
    pub fn iter_node(&self) -> IterNode<'_, T> {
        if let NodeKind::Node(root) = self.root {
            unsafe { root.as_ref() }.iter_node()
        } else {
            IterNode { stack: vec![] }
        }
    }
}

impl<T> RedBlackTree<T> {
    fn rotate_left(&mut self, mut x: NodePtr<T>) {
        //    x
        //  a   y
        //     b g
        // turns into
        //    y
        //  x   g
        // a b

        let mut y = x.right.unwrap();

        // x.right points to y.left and y.left to x
        x.right = y.left;
        if let NodeKind::Node(mut y_left) = y.left {
            y_left.p = NodeKind::Node(x);
        }

        // x.p.{left/right} points to y instead of x
        // y.p points to x.p
        if let NodeKind::Node(mut x_parent) = x.p {
            if x_parent.left.map_or_default(|l| l == x) {
                x_parent.left = NodeKind::Node(y);
            } else {
                x_parent.right = NodeKind::Node(y);
            }
        } else {
            self.root = NodeKind::Node(y);
        }
        y.p = x.p;

        // y.left points to x and x.p to y
        y.left = NodeKind::Node(x);
        x.p = NodeKind::Node(y);
    }

    fn rotate_right(&mut self, mut y: NodePtr<T>) {
        //    y
        //  x   g
        // a b
        // turns into
        //    x
        //  a   y
        //     b g

        let mut x = y.left.unwrap();

        // y.left points to x.right and y.right to x
        y.left = x.right;
        if let NodeKind::Node(mut x_right) = x.right {
            x_right.p = NodeKind::Node(y);
        }

        // y.p.{left/right} points to x instead of y
        // x.p points to y.p
        if let NodeKind::Node(mut y_parent) = y.p {
            if y_parent.left.map_or_default(|l| l == y) {
                y_parent.left = NodeKind::Node(x);
            } else {
                y_parent.right = NodeKind::Node(x);
            }
        } else {
            self.root = NodeKind::Node(x);
        }
        x.p = y.p;

        // x.right points to y and y.p to x
        x.right = NodeKind::Node(y);
        y.p = NodeKind::Node(x);
    }

    fn insert_fixup(&mut self, mut node: NodePtr<T>) {
        while node.p.color() == Red {
            // If the parent is red, it can't be the sentinel.
            let mut parent = node.parent().unwrap();
            // It can also not be the root, since the root is black, so the grandparent must exist.
            let mut grandparent = node.grandparent().unwrap();

            if grandparent.left.map_or_default(|l| l == parent) {
                let uncle = grandparent.right;
                // case 1
                if uncle.color() == Red {
                    parent.color = Black;
                    // If the uncle is red, it must not be the sentinel.
                    uncle.unwrap().color = Black;
                    grandparent.color = Red;
                    node = grandparent;
                } else {
                    // case 2
                    if parent.right.map_or_default(|r| r == node) {
                        node = parent;
                        self.rotate_left(node);
                    }
                    // case 3
                    node.parent().unwrap().color = Black;
                    node.grandparent().unwrap().color = Red;
                    self.rotate_right(node.grandparent().unwrap());
                }
            } else {
                let uncle = grandparent.left;
                if uncle.color() == Red {
                    parent.color = Black;
                    // If the uncle is red, it must not be the sentinel.
                    uncle.unwrap().color = Black;
                    grandparent.color = Red;
                    node = grandparent;
                } else {
                    if parent.left.map_or_default(|l| l == node) {
                        node = parent;
                        self.rotate_right(node);
                    }
                    node.parent().unwrap().color = Black;
                    node.grandparent().unwrap().color = Red;
                    self.rotate_left(node.grandparent().unwrap());
                }
            }
        }

        self.root.unwrap().color = Black;
    }
}

impl<T> Default for RedBlackTree<T> {
    fn default() -> Self {
        Self::new()
    }
}

// SAFETY: The nodes are allocated via Box, which is Send if T: Send.
unsafe impl<T: Send> Send for RedBlackTree<T> {}
// SAFETY: There is no interior mutability of T.
// Mutation requires &mut RedBlackTree, so &T can be shared accross threads.
unsafe impl<T: Sync> Sync for RedBlackTree<T> {}

impl<T: Clone> Clone for RedBlackTree<T> {
    fn clone(&self) -> Self {
        let Some(root) = self.root.node() else {
            return Self::new();
        };

        fn clone_node<T: Clone>(p: NodeKind<T>, node: &Node<T>) -> NodeKind<T> {
            let mut new = Node::as_node_ptr(Node {
                p,
                t: node.t.clone(),
                left: Sentinel,
                right: Sentinel,
                color: node.color,
            });
            new.left = node
                .left
                .map_or_default(|l| clone_node(NodeKind::Node(new), &l));
            new.right = node
                .right
                .map_or_default(|r| clone_node(NodeKind::Node(new), &r));
            NodeKind::Node(new)
        }

        let root = clone_node(Sentinel, &root);
        Self {
            len: self.len,
            root: root,
            _owns_t: PhantomData,
        }
    }
}

impl<T: Debug> Debug for RedBlackTree<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RedBlackTree")
            .field("root", &self.root.node().map(|ro| unsafe { ro.as_ref() }))
            .field("len", &self.len)
            .finish()
    }
}

impl<A: Ord> Extend<A> for RedBlackTree<A> {
    fn extend<T: IntoIterator<Item = A>>(&mut self, iter: T) {
        for t in iter {
            self.insert(t);
        }
    }
}

impl<A: Ord> FromIterator<A> for RedBlackTree<A> {
    fn from_iter<T: IntoIterator<Item = A>>(iter: T) -> Self {
        let mut bst = RedBlackTree::new();
        for t in iter {
            bst.insert(t);
        }
        bst
    }
}

/// A node in a [RedBlackTree].
///
/// The only publically available field is the contained value `t`, which can also be obtained through `val()`.
/// `Node<T>` implements `Deref<Target = T>`, so you can use `&Node<T>` in place of `&T` through deref-coercion.
pub struct Node<T> {
    p: NodeKind<T>,
    /// The value contained in the Node.
    pub t: T,
    left: NodeKind<T>,
    right: NodeKind<T>,
    color: Color,
}

impl<T> Node<T> {
    /// Returns a shared reference to the value contained in the node.
    pub fn val(&self) -> &T {
        &self.t
    }

    /// Returns the minimum value in this subtree.
    ///
    /// This operation is `O(log n)`.
    pub fn min(&self) -> &Node<T> {
        let mut x = self;
        while let NodeKind::Node(left) = x.left {
            x = unsafe { left.as_ref() };
        }
        x
    }

    /// Returns the maximum value in this subtree.
    ///
    /// This operation is `O(log n)`.
    pub fn max(&self) -> &Node<T> {
        let mut x = self;
        while let NodeKind::Node(right) = x.right {
            x = unsafe { right.as_ref() };
        }
        x
    }

    /// Returns the predecessor node, which is the previous in-order node and is not necessarily within the sub-tree defined by the current node.
    ///
    /// This operation is at-worst `O(log n)`.
    pub fn predecessor(&self) -> Option<&Node<T>> {
        match self.left {
            NodeKind::Node(ref left) => Some(Node::max(left)),
            Sentinel => {
                // If we dont have a left subtree, there are two options:
                // 1. If we, or one of our ancestors, forms a right-subtree, then that ancestor is the predecessor.
                //    This will also be first ancestor that has a value <= us.
                // 2. If we are in no right-subtrees, we are the smallest node in the tree and have no predecessor.
                let mut x = self;
                while let NodeKind::Node(p) = x.p {
                    if p.right
                        .map_or_default(|r| r == NodePtr(NonNull::from_ref(x)))
                    {
                        return Some(unsafe { p.as_ref() });
                    }
                    x = unsafe { p.as_ref() };
                }
                None
            }
        }
    }

    /// Returns the successor node, which is the previous in-order node and is not necessarily within the sub-tree defined by the current node.
    ///
    /// This operation is at-worst `O(log n)`.
    pub fn successor(&self) -> Option<&Node<T>> {
        match self.right {
            NodeKind::Node(ref right) => Some(Node::min(right)),
            Sentinel => {
                // If we dont have a right subtree, there are two options:
                // 1. If we are, or one of our ancestors, forms a left-subtree, then that ancestor is the successor.
                //    This will also be the first ancestor that has a value > us.
                // 2. If we are in no left-subtrees, we are the largest node in the tree and have no successor.
                let mut x = self;
                while let NodeKind::Node(p) = x.p {
                    if p.left
                        .map_or_default(|l| l == NodePtr(NonNull::from_ref(x)))
                    {
                        return Some(unsafe { p.as_ref() });
                    }
                    x = unsafe { p.as_ref() };
                }

                None
            }
        }
    }

    /// Returns an in-order iterator over shared references of the values in this sub-tree.
    ///
    /// Iterator creation is `O(1)`.
    pub fn iter(&self) -> Iter<'_, T> {
        Iter {
            iter_node: self.iter_node(),
        }
    }

    /// Returns an in-order iterator over shared references of the nodes in this sub-tree.
    ///
    /// Iterator creation is `O(1)`.
    pub fn iter_node(&self) -> IterNode<'_, T> {
        IterNode {
            stack: vec![(self, false)],
        }
    }
}

impl<T> Node<T> {
    fn new(p: NodeKind<T>, t: T) -> NodePtr<T> {
        Node::as_node_ptr(Self {
            left: Sentinel,
            right: Sentinel,
            p,
            t,
            color: Red,
        })
    }

    fn as_node_ptr(node: Node<T>) -> NodePtr<T> {
        NodePtr(NonNull::new(Box::into_raw(Box::new(node))).expect("allocate node"))
    }

    fn parent(&self) -> Option<NodePtr<T>> {
        self.p.node()
    }

    fn grandparent(&self) -> Option<NodePtr<T>> {
        self.p.node().map_or_default(|p| p.parent())
    }
}

impl<T> Deref for Node<T> {
    type Target = T;

    fn deref(&self) -> &Self::Target {
        &self.t
    }
}

impl<T: Debug> Debug for Node<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if let NodeKind::Node(left) = self.left {
            write!(f, "({:?})", left)?;
        }
        write!(f, " <{:?}, {:?}> ", self.t, self.color)?;
        if let NodeKind::Node(right) = self.right {
            write!(f, "({:?})", right)?;
        }
        Ok(())
    }
}

struct NodePtr<T>(NonNull<Node<T>>);

impl<T> PartialEq for NodePtr<T> {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl<T> Eq for NodePtr<T> {}

impl<T> Clone for NodePtr<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<T> Copy for NodePtr<T> {}

impl<T> DerefMut for NodePtr<T> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        unsafe { self.0.as_mut() }
    }
}

impl<T> Deref for NodePtr<T> {
    type Target = Node<T>;

    fn deref(&self) -> &Self::Target {
        unsafe { self.0.as_ref() }
    }
}

impl<T: Debug> Debug for NodePtr<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}", unsafe { self.0.as_ref() })
    }
}

impl<T> NodePtr<T> {
    // Returns a reference with arbitrary lifetime for the NodePtr.
    // The caller must ensure that the lifetime is tied to the tree.
    unsafe fn as_ref<'a>(&self) -> &'a Node<T> {
        // SAFETY: The only ways to deallocate nodes by tree are:
        // remove, clear and drop all of which require &mut BinarySearchTree and are thus not callable, whilst shared references exist.
        // Note that whilst the given out reference can be mutated, the only changes that can be made to it are unobserveable due to privacy.
        // The things that may change are parent, left, right, color. The contained t, which is the only exposed field, is immutable.
        unsafe { self.0.as_ref() }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Color {
    Red,
    Black,
}

#[derive(Debug, Default)]
enum NodeKind<T> {
    #[default]
    Sentinel,
    Node(NodePtr<T>),
}

impl<T> NodeKind<T> {
    fn color(&self) -> Color {
        match self {
            NodeKind::Sentinel => Black,
            NodeKind::Node(node) => node.color,
        }
    }

    /// Equivalent to Result::ok.
    fn node(self) -> Option<NodePtr<T>> {
        match self {
            Sentinel => None,
            NodeKind::Node(node) => Some(node),
        }
    }

    fn map_or_default<U: Default>(self, f: impl FnOnce(NodePtr<T>) -> U) -> U {
        match self {
            Sentinel => U::default(),
            NodeKind::Node(node) => f(node),
        }
    }

    fn unwrap(self) -> NodePtr<T> {
        match self {
            Sentinel => panic!("expected Node, but got Sentinel"),
            NodeKind::Node(node) => node,
        }
    }
}

impl<T> Clone for NodeKind<T> {
    fn clone(&self) -> Self {
        match self {
            Self::Sentinel => Self::Sentinel,
            Self::Node(node_ptr) => Self::Node(node_ptr.clone()),
        }
    }
}

impl<T> Copy for NodeKind<T> {}

#[cfg(test)]
mod tests {

    mod bst {
        use super::super::*;
        use std::collections::VecDeque;

        fn assert_tree_equal<T: PartialEq + Debug + Clone>(
            tree: &RedBlackTree<T>,
            want: &[&[Option<(T, Color)>]],
        ) {
            let mut queue = VecDeque::new();
            queue.push_back(tree.root);

            let mut d = 0;
            while !queue.is_empty() {
                let mut level = Vec::with_capacity(2usize.pow(d as u32) as usize);
                for _ in 0..queue.len() {
                    let front = queue.pop_front().unwrap().node();
                    level.push(front.map(|f| (f.t.clone(), f.color)));
                    if let Some(front) = front {
                        queue.push_back(front.left);
                        queue.push_back(front.right);
                    }
                }
                if d >= want.len() {
                    return;
                }
                assert_eq!(&level, want[d]);
                d += 1;
            }
        }

        #[test]
        fn insert_with_all_fixup_cases() {
            let mut bst = RedBlackTree::from_iter([11, 2, 14, 1, 7, 15, 5, 8]);
            #[rustfmt::skip]
            assert_tree_equal(
                &bst,
                &[
                    &[Some((11, Black))],
                    &[Some((2, Red)), Some((14, Black))],
                    &[Some((1, Black)), Some((7, Black)), None, Some((15, Red))],
                    &[None, None, Some((5, Red)), Some((8, Red)), None, None],
                ],
            );

            // when
            bst.insert(4);

            // then
            #[rustfmt::skip]
            assert_tree_equal(
                &bst,
                &[
                    &[Some((7, Black))],
                    &[Some((2, Red)), Some((11, Red))],
                    &[Some((1, Black)), Some((5, Black)), Some((8, Black)), Some((14, Black))],
                    &[None, None, Some((4, Red)), None, None, None, None, Some((15, Red))],
                ],
            );
            assert_eq!(bst.root.color(), Black);
        }

        #[test]
        fn clear() {
            // This test is mostly interesting to see that we don't leak with miri.
            let mut bst = RedBlackTree::from_iter([2, 4]);
            bst.clear();
            assert!(bst.is_empty());
        }
    }

    mod node {
        use super::super::*;

        #[test]
        fn successor_has_right() {
            let bst = RedBlackTree::from_iter([2, 4, 3]);
            let four = bst.get_node(&2).unwrap();
            assert_eq!(four.successor().map(|s| s.t), Some(3));
        }

        #[test]
        fn successor_largest() {
            let bst = RedBlackTree::from_iter([4, 3, 5]);
            let four = bst.get_node(&5).unwrap();
            assert_eq!(four.successor().map(|s| s.t), None);
        }

        #[test]
        fn successor_left_subtree_immediate() {
            let bst = RedBlackTree::from_iter([5, 3]);
            let four = bst.get_node(&3).unwrap();
            assert_eq!(four.successor().map(|s| s.t), Some(5));
        }

        #[test]
        fn successor_left_subtree_ancestor() {
            let bst = RedBlackTree::from_iter([5, 3, 4]);
            let four = bst.get_node(&4).unwrap();
            assert_eq!(four.successor().map(|s| s.t), Some(5));
        }

        #[test]
        fn predecessor_has_left() {
            let bst = RedBlackTree::from_iter([4, 3, 2]);
            let four = bst.get_node(&3).unwrap();
            assert_eq!(four.predecessor().map(|s| s.t), Some(2));
        }

        #[test]
        fn predecessor_smallest() {
            let bst = RedBlackTree::from_iter([4, 3, 2]);
            let four = bst.get_node(&2).unwrap();
            assert_eq!(four.predecessor().map(|s| s.t), None);
        }

        #[test]
        fn predecessor_right_subtree_immediate() {
            let bst = RedBlackTree::from_iter([4, 5]);
            let four = bst.get_node(&5).unwrap();
            assert_eq!(four.predecessor().map(|s| s.t), Some(4));
        }

        #[test]
        fn predecessor_right_subtree_ancestor() {
            let bst = RedBlackTree::from_iter([1, 3, 2]);
            let four = bst.get_node(&2).unwrap();
            assert_eq!(four.predecessor().map(|s| s.t), Some(1));
        }
    }

    mod quickcheck {
        use super::super::*;
        use quickcheck::{Arbitrary, QuickCheck};

        impl<T: Arbitrary + Ord + Debug> quickcheck::Arbitrary for RedBlackTree<T> {
            fn arbitrary(g: &mut quickcheck::Gen) -> Self {
                let vec = <Vec<T> as quickcheck::Arbitrary>::arbitrary(g);
                RedBlackTree::from_iter(vec)
            }
        }

        #[test]
        fn quickcheck() {
            fn bst_property(bst: RedBlackTree<i64>) {
                fn dfs(node: NodeKind<i64>, le: i64, ge: i64) {
                    if let NodeKind::Node(node) = node {
                        assert!(node.t <= le);
                        assert!(node.t >= ge);
                        dfs(node.left, node.t, ge);
                        dfs(node.right, le, node.t);
                    }
                }
                dfs(bst.root, i64::MAX, i64::MIN);
            }

            fn rb_property_root_is_black(bst: RedBlackTree<i64>) {
                assert_eq!(bst.root.color(), Black);
            }

            fn rb_property_red_parent_has_black_children(bst: RedBlackTree<i64>) {
                fn dfs(node: NodeKind<i64>) {
                    if let NodeKind::Node(node) = node
                        && node.color == Red
                    {
                        assert_eq!(node.left.color(), Black);
                        assert_eq!(node.right.color(), Black);
                        dfs(node.left);
                        dfs(node.right);
                    }
                }
                dfs(bst.root);
            }

            fn rb_property_black_height_of_simple_paths(bst: RedBlackTree<i64>) {
                fn black_height(node: NodeKind<i64>) -> usize {
                    match node {
                        Sentinel => 1,
                        NodeKind::Node(node) => {
                            let left = black_height(node.left);
                            let right = black_height(node.right);
                            assert_eq!(left, right);
                            if node.color == Black { left + 1 } else { left }
                        }
                    }
                }
                black_height(bst.root);
            }

            fn rb_lg_height(bst: RedBlackTree<i64>) {
                fn max_edge_count(node: NodeKind<i64>) -> u32 {
                    match node {
                        Sentinel => 1,
                        NodeKind::Node(node) => {
                            max_edge_count(node.left).max(max_edge_count(node.right)) + 1
                        }
                    }
                }
                let height = max_edge_count(bst.root) - 1;
                let maximum_expected = 2 * (bst.len + 1).ilog2();
                assert!(height <= maximum_expected);
            }

            fn min(bst: RedBlackTree<i64>) {
                let bst_min = bst.min_node().map(|n| n.t);
                let min_iter = bst.iter_node().map(|n| n.t).min();
                assert_eq!(bst_min, min_iter);
            }

            fn max(bst: RedBlackTree<i64>) {
                let bst_max = bst.max_node().map(|n| n.t);
                let max_iter = bst.iter_node().map(|n| n.t).max();
                assert_eq!(bst_max, max_iter);
            }

            fn iter_contains_all(bst: RedBlackTree<i64>) {
                let len = bst.len();
                assert_eq!(bst.into_iter().count(), len);
            }

            fn iter_is_sorted(bst: RedBlackTree<i64>) {
                assert!(bst.iter().is_sorted())
            }

            fn into_iter_contains_all(bst: RedBlackTree<i64>) {
                let len = bst.len();
                assert_eq!(bst.into_iter().count(), len);
            }

            fn into_iter_is_sorted(bst: RedBlackTree<i64>) {
                assert!(bst.into_iter().is_sorted());
            }

            fn clone(bst: RedBlackTree<i64>) {
                let clone = bst.clone();
                fn dfs(lhs: NodeKind<i64>, rhs: NodeKind<i64>) {
                    match (lhs, rhs) {
                        (Sentinel, Sentinel) => {}
                        (Sentinel, NodeKind::Node(_)) => assert!(false),
                        (NodeKind::Node(_), Sentinel) => assert!(false),
                        (NodeKind::Node(lhs), NodeKind::Node(rhs)) => {
                            assert_eq!(lhs.t, rhs.t);
                            // Pointers should never be equal.
                            assert_ne!(lhs, rhs);
                            dfs(lhs.left, rhs.left);
                            dfs(lhs.right, rhs.right);
                        }
                    }
                }
                dfs(bst.root, clone.root);
            }

            let mut qc = QuickCheck::new().max_tests(cfg_select!(miri => 10, _ => 500));
            // RedBlackTree.
            qc.quickcheck(bst_property as fn(RedBlackTree<i64>));
            qc.quickcheck(rb_property_root_is_black as fn(RedBlackTree<i64>));
            qc.quickcheck(rb_property_red_parent_has_black_children as fn(RedBlackTree<i64>));
            qc.quickcheck(rb_property_black_height_of_simple_paths as fn(RedBlackTree<i64>));
            qc.quickcheck(rb_lg_height as fn(RedBlackTree<i64>));
            qc.quickcheck(min as fn(RedBlackTree<i64>));
            qc.quickcheck(max as fn(RedBlackTree<i64>));
            qc.quickcheck(clone as fn(RedBlackTree<i64>));

            // Iterators
            qc.quickcheck(into_iter_contains_all as fn(RedBlackTree<i64>));
            qc.quickcheck(into_iter_is_sorted as fn(RedBlackTree<i64>));
            qc.quickcheck(iter_contains_all as fn(RedBlackTree<i64>));
            qc.quickcheck(iter_is_sorted as fn(RedBlackTree<i64>));
        }
    }
}
