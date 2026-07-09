#![feature(box_into_inner, dropck_eyepatch)]
#![warn(missing_debug_implementations)]
use std::{fmt::Debug, marker::PhantomData, ops::Deref, ptr::NonNull};

pub mod iter;
pub use iter::IterNode;

use crate::{Node::Sentinel, iter::Iter};

type NodePtr<T> = NonNull<RealNode<T>>;

pub struct BinarySearchTree<T> {
    root: Node<T>,
    len: usize,
    // Tell the dropck that we will drop a T.
    _owns_t: PhantomData<T>,
}

// SAFETY: We don't access the T itself.
unsafe impl<#[may_dangle] T> Drop for BinarySearchTree<T> {
    fn drop(&mut self) {
        self.clear();
    }
}

impl<T> Default for BinarySearchTree<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> BinarySearchTree<T> {
    pub fn new() -> Self {
        Self {
            root: Node::Sentinel,
            len: 0,
            _owns_t: PhantomData,
        }
    }

    pub fn insert(&mut self, t: T) -> Option<&RealNode<T>>
    where
        T: Ord,
    {
        let mut parent = Sentinel;
        let mut x = self.root;
        while let Some(node) = x.node().map(|x| unsafe { x.as_ref() }) {
            parent = x;
            if t <= node.t {
                x = node.left;
            } else {
                x = node.right;
            }
        }

        self.len += 1;
        match parent {
            Sentinel => {
                self.root = Node::Node(RealNode::new(Sentinel, t).as_node_ptr());
                self.root.node()
            }
            Node::Node(mut parent) => {
                let parent_ref = unsafe { parent.as_mut() };
                if t <= parent_ref.t {
                    parent_ref.left =
                        Node::Node(RealNode::new(Node::Node(parent), t).as_node_ptr());
                    parent_ref.left.node()
                } else {
                    parent_ref.right =
                        Node::Node(RealNode::new(Node::Node(parent), t).as_node_ptr());
                    parent_ref.right.node()
                }
            }
        }
        .map(|n| unsafe { n.as_ref() })
    }

    pub fn remove(&mut self, t: &T) -> bool
    where
        T: Ord,
    {
        let Some(node_ptr) = self.find_ptr(t) else {
            return false;
        };
        self.remove_node(node_ptr);
        true
    }

    pub fn get(&self, t: &T) -> Option<&RealNode<T>>
    where
        T: Ord,
    {
        let mut x = self.root;
        while let Some(node) = x.node().map(|x| unsafe { x.as_ref() }) {
            match t.cmp(&node.t) {
                std::cmp::Ordering::Less => x = node.left,
                std::cmp::Ordering::Equal => return Some(node),
                std::cmp::Ordering::Greater => x = node.right,
            }
        }
        None
    }

    pub fn min(&self) -> Option<&RealNode<T>> {
        self.root.node().map(|r| unsafe { r.as_ref() }.min())
    }

    pub fn max(&self) -> Option<&RealNode<T>> {
        self.root.node().map(|r| unsafe { r.as_ref() }.max())
    }

    pub fn contains(&self, t: &T) -> bool
    where
        T: Ord,
    {
        self.get(t).is_some()
    }

    pub fn clear(&mut self) {
        let mut stack = Vec::new();
        if let Node::Node(root) = self.root {
            stack.push(root);
        }
        self.root = Sentinel;
        while let Some(top) = stack.pop().map(|mut t| unsafe { t.as_mut() }) {
            if let Node::Node(left) = top.left {
                stack.push(left);
            }
            if let Node::Node(right) = top.right {
                stack.push(right);
            }
            drop(unsafe { Box::from_raw(NonNull::from_mut(top).as_ptr()) });
        }
        self.len = 0;
    }

    pub fn root(&self) -> Option<&RealNode<T>> {
        self.root.node().map(|ro| unsafe { ro.as_ref() })
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn iter(&self) -> Iter<'_, T> {
        Iter {
            iter_node: self.iter_node(),
        }
    }

    pub fn iter_node(&self) -> IterNode<'_, T> {
        if let Node::Node(root) = self.root {
            unsafe { root.as_ref() }.iter_node()
        } else {
            IterNode { stack: vec![] }
        }
    }
}

impl<T> BinarySearchTree<T> {
    fn find_ptr(&self, t: &T) -> Option<NodePtr<T>>
    where
        T: Ord,
    {
        let mut x = self.root;
        while let Some(node) = x.node().map(|mut x| unsafe { x.as_mut() }) {
            match t.cmp(&node.t) {
                std::cmp::Ordering::Less => x = node.left,
                std::cmp::Ordering::Equal => return Some(NonNull::from_mut(node)),
                std::cmp::Ordering::Greater => x = node.right,
            }
        }
        None
    }

    fn remove_node(&mut self, node_ptr: NodePtr<T>) {
        // Transplants the subtree rooted in `with` in-place of `node`, removing `node` from the tree.
        // Note that this makes the subtree defined by `node` inaccessible, unless `with` makes it accessible.
        // Also note that `with` can be None.
        let transplant = |tree: &mut BinarySearchTree<T>, node: NodePtr<T>, with: Node<T>| {
            let node_ref = unsafe { node.as_ref() };
            if let Some(parent) = node_ref.p.node().map(|mut p| unsafe { p.as_mut() }) {
                let is_left_child = parent.left.node().is_some_and(|l| l == node);
                if is_left_child {
                    parent.left = with;
                } else {
                    parent.right = with;
                }
            } else {
                tree.root = with;
            };

            if let Some(with) = with.node().map(|mut w| unsafe { w.as_mut() }) {
                with.p = node_ref.p;
            }
        };

        let node = unsafe { node_ptr.as_ref() };
        match (node.left, node.right) {
            (Sentinel, Sentinel) => transplant(self, node_ptr, Sentinel),
            (Sentinel, Node::Node(right)) => transplant(self, node_ptr, Node::Node(right)),
            (Node::Node(left), Sentinel) => transplant(self, node_ptr, Node::Node(left)),
            (Node::Node(mut left), Node::Node(mut right)) => {
                let mut successor_ptr = {
                    let mut x = right;
                    while let Node::Node(left) = unsafe { x.as_ref() }.left {
                        x = left;
                    }
                    x
                };

                if successor_ptr == right {
                    transplant(self, node_ptr, Node::Node(successor_ptr));
                    // Since successor is the successor of node, it cannot have a left child.
                    unsafe { successor_ptr.as_mut() }.left = Node::Node(left);
                    unsafe { left.as_mut() }.p = Node::Node(successor_ptr);
                } else {
                    // Temporarily remove successor from the tree and move its right subtree in its place.
                    // Since successor has no left child, we are done here.
                    transplant(self, successor_ptr, unsafe { successor_ptr.as_ref() }.right);

                    // Then replace node with successor.
                    transplant(self, node_ptr, Node::Node(successor_ptr));
                    // Since successor is the successor of node, it cannot have a left child.
                    unsafe { successor_ptr.as_mut() }.left = Node::Node(left);
                    unsafe { left.as_mut() }.p = Node::Node(successor_ptr);
                    // Since successor was not the immediate right child of node, make its right child be the right child of node.
                    unsafe { successor_ptr.as_mut() }.right = Node::Node(right);
                    unsafe { right.as_mut() }.p = Node::Node(successor_ptr);
                }
            }
        }
        self.len -= 1;
        drop(unsafe { Box::from_raw(node_ptr.as_ptr()) });
    }

    fn rotate_left(&mut self, mut x_ptr: NodePtr<T>) {
        //    x
        //  a   y
        //     b g
        // turns into
        //    y
        //  x   g
        // a b

        let x = unsafe { x_ptr.as_mut() };
        let mut y_ptr = x.right.unwrap();
        let y = unsafe { y_ptr.as_mut() };

        // x.right points to y.left and y.left to x
        x.right = y.left;
        if let Node::Node(mut y_left) = y.left {
            unsafe { y_left.as_mut() }.p = Node::Node(x_ptr);
        }

        // x.p.{left/right} points to y instead of x
        // y.p points to x.p
        if let Node::Node(mut x_parent) = x.p {
            if unsafe { x_parent.as_ref() }
                .left
                .map_or_default(|l| l == x_ptr)
            {
                unsafe { x_parent.as_mut() }.left = Node::Node(y_ptr);
            } else {
                unsafe { x_parent.as_mut() }.right = Node::Node(y_ptr);
            }
        } else {
            self.root = Node::Node(y_ptr);
        }
        y.p = x.p;

        // y.left points to x and x.p to y
        y.left = Node::Node(x_ptr);
        x.p = Node::Node(y_ptr);
    }

    fn rotate_right(&mut self, mut y_ptr: NodePtr<T>) {
        //    y
        //  x   g
        // a b
        // turns into
        //    x
        //  a   y
        //     b g

        let y = unsafe { y_ptr.as_mut() };
        let mut x_ptr = y.left.unwrap();
        let x = unsafe { x_ptr.as_mut() };

        // y.left points to x.right and y.right to x
        y.left = x.right;
        if let Node::Node(mut x_right) = x.right {
            unsafe { x_right.as_mut() }.p = Node::Node(y_ptr);
        }

        // y.p.{left/right} points to x instead of y
        // x.p points to y.p
        if let Node::Node(mut y_parent) = y.p {
            if unsafe { y_parent.as_ref() }
                .left
                .map_or_default(|l| l == y_ptr)
            {
                unsafe { y_parent.as_mut() }.left = Node::Node(x_ptr);
            } else {
                unsafe { y_parent.as_mut() }.right = Node::Node(x_ptr);
            }
        } else {
            self.root = Node::Node(x_ptr);
        }
        x.p = y.p;

        // x.right points to y and y.p to x
        x.right = Node::Node(y_ptr);
        y.p = Node::Node(x_ptr);
    }
}

impl<T: Clone> Clone for BinarySearchTree<T> {
    fn clone(&self) -> Self {
        let Some(root) = self.root.node() else {
            return Self::new();
        };

        fn clone_node<T: Clone>(p: Node<T>, node: &RealNode<T>) -> Node<T> {
            let mut new = RealNode::new(p, node.t.clone()).as_node_ptr();
            unsafe { new.as_mut() }.left = node
                .left
                .node()
                .map(|l| clone_node(Node::Node(new), unsafe { l.as_ref() }))
                .unwrap_or(Sentinel);
            unsafe { new.as_mut() }.right = node
                .right
                .node()
                .map(|r| clone_node(Node::Node(new), unsafe { r.as_ref() }))
                .unwrap_or(Sentinel);
            Node::Node(new)
        }

        let root = clone_node(Sentinel, unsafe { root.as_ref() });
        Self {
            len: self.len,
            root: root,
            _owns_t: PhantomData,
        }
    }
}

impl<T: Debug> Debug for BinarySearchTree<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BinarySearchTree")
            .field("root", &self.root.node().map(|ro| unsafe { ro.as_ref() }))
            .field("len", &self.len)
            .finish()
    }
}

impl<A: Ord> Extend<A> for BinarySearchTree<A> {
    fn extend<T: IntoIterator<Item = A>>(&mut self, iter: T) {
        for t in iter {
            self.insert(t);
        }
    }
}

impl<A: Ord> FromIterator<A> for BinarySearchTree<A> {
    fn from_iter<T: IntoIterator<Item = A>>(iter: T) -> Self {
        let mut bst = BinarySearchTree::new();
        for t in iter {
            bst.insert(t);
        }
        bst
    }
}

#[derive(Debug, Clone, Copy)]
enum Color {
    Red,
    Black,
}

#[derive(Debug, Default)]
enum Node<T> {
    #[default]
    Sentinel,
    Node(NodePtr<T>),
}

impl<T> Node<T> {
    fn color(&self) -> Color {
        match self {
            Node::Sentinel => Color::Black,
            Node::Node(real_node) => unsafe { real_node.as_ref() }.color,
        }
    }

    fn is_none(&self) -> bool {
        match self {
            Sentinel => true,
            Node::Node(_) => false,
        }
    }

    fn is_some(&self) -> bool {
        match self {
            Sentinel => false,
            Node::Node(_) => true,
        }
    }

    /// Equivalent to Result::ok.
    fn node(self) -> Option<NodePtr<T>> {
        match self {
            Sentinel => None,
            Node::Node(node) => Some(node),
        }
    }

    fn map_or<U>(self, default: U, f: impl FnOnce(NodePtr<T>) -> U) -> U {
        match self {
            Sentinel => default,
            Node::Node(node) => f(node),
        }
    }

    fn map_or_default<U: Default>(self, f: impl FnOnce(NodePtr<T>) -> U) -> U {
        match self {
            Sentinel => U::default(),
            Node::Node(node) => f(node),
        }
    }

    fn unwrap(self) -> NodePtr<T> {
        match self {
            Sentinel => panic!("expected Node, but got Sentinel"),
            Node::Node(node) => node,
        }
    }
}

impl<T> Clone for Node<T> {
    fn clone(&self) -> Self {
        match self {
            Self::Sentinel => Self::Sentinel,
            Self::Node(node_ptr) => Self::Node(node_ptr.clone()),
        }
    }
}

impl<T> Copy for Node<T> {}

pub struct RealNode<T> {
    p: Node<T>,
    pub t: T,
    left: Node<T>,
    right: Node<T>,
    color: Color,
}

impl<T> RealNode<T> {
    pub fn min(&self) -> &RealNode<T> {
        let mut x = self;
        while let Some(left) = x.left.node().map(|l| unsafe { l.as_ref() }) {
            x = left;
        }
        x
    }

    pub fn max(&self) -> &RealNode<T> {
        let mut x = self;
        while let Some(right) = x.right.node().map(|r| unsafe { r.as_ref() }) {
            x = right;
        }
        x
    }

    pub fn predecessor(&self) -> Option<&RealNode<T>>
    where
        T: Ord,
    {
        match self.left.node().map(|l| unsafe { l.as_ref() }) {
            Some(left) => Some(left.max()),
            None => {
                // If we dont have a left subtree, there are two options:
                // 1. If we, or one of our ancestors, forms a right-subtree, then that ancestor is the predecessor.
                //    This will also be first ancestor that has a value <= us.
                // 2. If we are in no right-subtrees, we are the smallest node in the tree and have no predecessor.
                let mut x = self;
                while let Some(p) = x.p.node().map(|p| unsafe { p.as_ref() }) {
                    if p.right.node().is_some_and(|r| r == NonNull::from_ref(x)) {
                        return Some(p);
                    }
                    x = p;
                }
                None
            }
        }
    }

    pub fn successor(&self) -> Option<&RealNode<T>> {
        match self.right.node().map(|r| unsafe { r.as_ref() }) {
            Some(right) => Some(right.min()),
            None => {
                // If we dont have a right subtree, there are two options:
                // 1. If we are, or one of our ancestors, forms a left-subtree, then that ancestor is the successor.
                //    This will also be the first ancestor that has a value > us.
                // 2. If we are in no left-subtrees, we are the largest node in the tree and have no successor.
                let mut x = self;
                while let Some(p) = x.p.node().map(|p| unsafe { p.as_ref() }) {
                    if p.left.node().is_some_and(|l| l == NonNull::from_ref(x)) {
                        return Some(p);
                    }
                    x = p;
                }

                None
            }
        }
    }

    pub fn iter(&self) -> Iter<'_, T> {
        Iter {
            iter_node: self.iter_node(),
        }
    }

    pub fn iter_node(&self) -> IterNode<'_, T> {
        IterNode {
            stack: vec![(self, false)],
        }
    }
}

impl<T> RealNode<T> {
    fn new(p: Node<T>, t: T) -> Self {
        Self {
            left: Sentinel,
            right: Sentinel,
            p,
            t,
            color: Color::Red,
        }
    }

    fn as_node_ptr(self) -> NodePtr<T> {
        NonNull::new(Box::into_raw(Box::new(self))).expect("allocate node")
    }
}

impl<T> Deref for RealNode<T> {
    type Target = T;

    fn deref(&self) -> &Self::Target {
        &self.t
    }
}

/// Equality between nodes is defined as equality of their t.
/// None of the BST internal fields such as parent, children and color matter.
impl<T: PartialEq> PartialEq for RealNode<T> {
    fn eq(&self, other: &Self) -> bool {
        self.t == other.t
    }
}

impl<T: Eq> Eq for RealNode<T> {}

impl<T: Ord> PartialOrd for RealNode<T> {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl<T: Ord> Ord for RealNode<T> {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.t.cmp(&other.t)
    }
}

impl<T: Debug> Debug for RealNode<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if let Some(left) = self.left.node().map(|l| unsafe { l.as_ref() }) {
            write!(f, "({:?})", left)?;
        }
        write!(f, " {:?} ", self.t)?;
        if let Some(right) = self.right.node().map(|r| unsafe { r.as_ref() }) {
            write!(f, "({:?})", right)?;
        }
        Ok(())
    }
}

#[cfg(test)]
impl quickcheck::Arbitrary for BinarySearchTree<i64> {
    fn arbitrary(g: &mut quickcheck::Gen) -> Self {
        let vec = <Vec<i64> as quickcheck::Arbitrary>::arbitrary(g);
        dbg!(&vec);
        let mut bst = BinarySearchTree::new();
        for v in vec {
            bst.insert(v);
        }
        bst
    }
}

#[cfg(test)]
mod tests {
    mod bst {
        use super::super::*;
        use quickcheck_macros::quickcheck;

        #[quickcheck]
        #[cfg_attr(miri, ignore)]
        fn min(bst: BinarySearchTree<i64>) -> bool {
            let bst_min = bst.min();
            let min_iter = bst.iter_node().min();
            bst_min == min_iter
        }

        #[quickcheck]
        #[cfg_attr(miri, ignore)]
        fn max(bst: BinarySearchTree<i64>) -> bool {
            let bst_max = bst.max();
            let max_iter = bst.iter_node().max();
            bst_max == max_iter
        }

        #[test]
        fn remove_leaf() {
            let mut bst = BinarySearchTree::from_iter([2, 4]);
            bst.remove(&4);

            assert_eq!(bst.len(), 1);
            let root = bst.get(&2);
            assert!(root.is_some());
            let root = root.unwrap();
            assert!(root.p.is_none());

            assert!(root.left.is_none());
            assert!(root.right.is_none());
        }

        #[test]
        fn remove_leaf_root() {
            let mut bst = BinarySearchTree::from_iter([2]);
            bst.remove(&2);

            assert!(bst.is_empty());
            let root = bst.get(&2);
            assert!(root.is_none());
        }

        #[test]
        fn remove_single_child_left() {
            let mut bst = BinarySearchTree::from_iter([2, 4, 3]);
            bst.remove(&4);

            assert_eq!(bst.len(), 2);
            let root = bst.get(&2);
            assert!(root.is_some());
            let root = root.unwrap();
            assert!(root.p.is_none());

            assert!(root.left.is_none());
            let right = root.right.node();
            assert!(right.is_some());
            let right = right.unwrap();
            assert_eq!(unsafe { right.as_ref() }.t, 3);
            assert_eq!(unsafe { right.as_ref().p.node().unwrap().as_ref() }.t, 2);
        }

        #[test]
        fn remove_single_child_right() {
            let mut bst = BinarySearchTree::from_iter([2, 4, 5]);
            bst.remove(&4);

            assert_eq!(bst.len(), 2);
            let root = bst.get(&2);
            assert!(root.is_some());
            let root = root.unwrap();
            assert!(root.p.is_none());

            assert!(root.left.is_none());
            let right = root.right.node();
            assert!(right.is_some());
            let right = right.unwrap();
            assert_eq!(unsafe { right.as_ref() }.t, 5);
            assert_eq!(unsafe { right.as_ref().p.node().unwrap().as_ref() }.t, 2);
        }

        #[test]
        fn remove_both_childs_immediate_successor() {
            let mut bst = BinarySearchTree::new();
            bst.insert(2);
            bst.insert(4);
            bst.insert(5); // successor
            bst.insert(3);
            bst.remove(&4);

            assert_eq!(bst.len(), 3);
            let root = bst.get(&2);
            assert!(root.is_some());
            let root = root.unwrap();
            assert!(root.p.is_none());

            assert!(root.left.is_none());
            let right = root.right.node();
            assert!(right.is_some());
            let right = right.unwrap();
            assert_eq!(unsafe { right.as_ref() }.t, 5);
            assert_eq!(unsafe { right.as_ref().p.node().unwrap().as_ref() }.t, 2);

            let right_right = unsafe { right.as_ref() }.right;
            assert!(right_right.is_none());

            let right_left = unsafe { right.as_ref() }.left.node();
            assert!(right_left.is_some());
            let right_left = right_left.unwrap();
            assert_eq!(unsafe { right_left.as_ref() }.t, 3);
            assert_eq!(
                unsafe { right_left.as_ref().p.node().unwrap().as_ref() }.t,
                5
            );
        }

        #[test]
        fn remove_both_childs_not_immediate() {
            let mut bst = BinarySearchTree::new();
            bst.insert(2);
            bst.insert(4);
            bst.insert(6);
            bst.insert(5); // successor
            bst.insert(3);
            bst.remove(&4);

            assert_eq!(bst.len(), 4);
            let root = bst.get(&2);
            assert!(root.is_some());
            let root = root.unwrap();
            assert!(root.p.is_none());

            assert!(root.left.is_none());
            let right = root.right.node();
            assert!(right.is_some());
            let right = right.unwrap();
            assert_eq!(unsafe { right.as_ref() }.t, 5);

            let right_right = unsafe { right.as_ref() }.right.node();
            assert!(right_right.is_some());
            let right_right = right_right.unwrap();
            assert_eq!(unsafe { right_right.as_ref() }.t, 6);
            assert_eq!(
                unsafe { right_right.as_ref().p.node().unwrap().as_ref() }.t,
                5
            );

            let right_left = unsafe { right.as_ref() }.left.node();
            assert!(right_left.is_some());
            let right_left = right_left.unwrap();
            assert_eq!(unsafe { right_left.as_ref() }.t, 3);
            assert_eq!(
                unsafe { right_left.as_ref().p.node().unwrap().as_ref() }.t,
                5
            );
        }

        #[test]
        fn clear() {
            // This test is mostly interesting to see that we don't leak.
            let mut bst = BinarySearchTree::from_iter([2, 4]);
            bst.clear();
            assert!(bst.is_empty());
        }

        #[test]
        fn clone() {
            // This test is mostly interesting to see that we don't leak.
            let bst = BinarySearchTree::from_iter([1, 2, 3, 4, 5]);
            let clone = bst.clone();
            drop(bst);
            drop(clone);
        }

        #[test]
        fn rotate_left() {
            let mut bst = BinarySearchTree::new();
            let x = 5;
            let alpha = 3;
            let y = 10;
            let beta = 8;
            let gamma = 12;
            bst.extend([x, alpha, y, beta, gamma]);

            bst.rotate_left(bst.find_ptr(&x).unwrap());

            let y_node = unsafe { bst.root.unwrap().as_ref() };
            assert_eq!(y_node.t, y);
            assert!(y_node.p.is_none());
            assert_eq!(unsafe { y_node.right.unwrap().as_ref() }.t, gamma);
            let x_node = unsafe { y_node.left.unwrap().as_ref() };
            assert_eq!(x_node.t, x);

            assert_eq!(unsafe { x_node.right.unwrap().as_ref() }.t, beta);
            assert_eq!(unsafe { x_node.left.unwrap().as_ref() }.t, alpha);
            assert!(bst.iter().is_sorted());
        }

        #[test]
        fn rotate_left_right_of_root() {
            let mut bst = BinarySearchTree::new();
            let root = 1;
            let x = 5;
            let alpha = 3;
            let y = 10;
            let beta = 8;
            let gamma = 12;
            bst.extend([root, x, alpha, y, beta, gamma]);

            bst.rotate_left(bst.find_ptr(&x).unwrap());

            let y_node = unsafe { bst.root.unwrap().as_ref().right.unwrap().as_ref() };
            assert_eq!(y_node.t, y);
            assert_eq!(unsafe { y_node.p.unwrap().as_ref() }.t, root);
            assert_eq!(unsafe { y_node.right.unwrap().as_ref() }.t, gamma);
            let x_node = unsafe { y_node.left.unwrap().as_ref() };
            assert_eq!(x_node.t, x);

            assert_eq!(unsafe { x_node.right.unwrap().as_ref() }.t, beta);
            assert_eq!(unsafe { x_node.left.unwrap().as_ref() }.t, alpha);
            assert!(bst.iter().is_sorted());
        }

        #[test]
        fn rotate_left_left_of_root() {
            let mut bst = BinarySearchTree::new();
            let root = 15;
            let x = 5;
            let alpha = 3;
            let y = 10;
            let beta = 8;
            let gamma = 12;
            bst.extend([root, x, alpha, y, beta, gamma]);

            bst.rotate_left(bst.find_ptr(&x).unwrap());

            let y_node = unsafe { bst.root.unwrap().as_ref().left.unwrap().as_ref() };
            assert_eq!(y_node.t, y);
            assert_eq!(unsafe { y_node.p.unwrap().as_ref() }.t, root);
            assert_eq!(unsafe { y_node.right.unwrap().as_ref() }.t, gamma);
            let x_node = unsafe { y_node.left.unwrap().as_ref() };
            assert_eq!(x_node.t, x);

            assert_eq!(unsafe { x_node.right.unwrap().as_ref() }.t, beta);
            assert_eq!(unsafe { x_node.left.unwrap().as_ref() }.t, alpha);
            assert!(bst.iter().is_sorted());
        }

        #[test]
        fn rotate_right() {
            let mut bst = BinarySearchTree::new();
            let y = 4;
            let gamma = 12;
            let x = 2;
            let alpha = 1;
            let beta = 3;
            bst.extend([y, gamma, x, alpha, beta]);

            bst.rotate_right(bst.find_ptr(&y).unwrap());

            let x_node = unsafe { bst.root.unwrap().as_ref() };
            assert_eq!(x_node.t, x);
            assert!(x_node.p.is_none());
            assert_eq!(unsafe { x_node.left.unwrap().as_ref() }.t, alpha);
            let y_node = unsafe { x_node.right.unwrap().as_ref() };
            assert_eq!(y_node.t, y);

            assert_eq!(unsafe { y_node.right.unwrap().as_ref() }.t, gamma);
            assert_eq!(unsafe { y_node.left.unwrap().as_ref() }.t, beta);
            assert!(bst.iter().is_sorted());
        }

        #[test]
        fn rotate_right_right_of_root() {
            let mut bst = BinarySearchTree::new();
            let root = 0;
            let y = 4;
            let gamma = 12;
            let x = 2;
            let alpha = 1;
            let beta = 3;
            bst.extend([root, y, gamma, x, alpha, beta]);

            bst.rotate_right(bst.find_ptr(&y).unwrap());

            let x_node = unsafe { bst.root.unwrap().as_ref().right.unwrap().as_ref() };
            assert_eq!(x_node.t, x);
            assert_eq!(unsafe { x_node.p.unwrap().as_ref() }.t, root);
            assert_eq!(unsafe { x_node.left.unwrap().as_ref() }.t, alpha);
            let y_node = unsafe { x_node.right.unwrap().as_ref() };
            assert_eq!(y_node.t, y);

            assert_eq!(unsafe { y_node.right.unwrap().as_ref() }.t, gamma);
            assert_eq!(unsafe { y_node.left.unwrap().as_ref() }.t, beta);
            assert!(bst.iter().is_sorted());
        }

        #[test]
        fn rotate_right_left_of_root() {
            let mut bst = BinarySearchTree::new();
            let root = 15;
            let y = 4;
            let gamma = 12;
            let x = 2;
            let alpha = 1;
            let beta = 3;
            bst.extend([root, y, gamma, x, alpha, beta]);

            bst.rotate_right(bst.find_ptr(&y).unwrap());

            let x_node = unsafe { bst.root.unwrap().as_ref().left.unwrap().as_ref() };
            assert_eq!(x_node.t, x);
            assert_eq!(unsafe { x_node.p.unwrap().as_ref() }.t, root);
            assert_eq!(unsafe { x_node.left.unwrap().as_ref() }.t, alpha);
            let y_node = unsafe { x_node.right.unwrap().as_ref() };
            assert_eq!(y_node.t, y);

            assert_eq!(unsafe { y_node.right.unwrap().as_ref() }.t, gamma);
            assert_eq!(unsafe { y_node.left.unwrap().as_ref() }.t, beta);
            assert!(bst.iter().is_sorted());
        }
    }

    mod node {
        use super::super::*;
        #[test]
        fn successor_has_right() {
            let bst = BinarySearchTree::from_iter([2, 4, 3]);
            let four = bst.get(&2).unwrap();
            assert_eq!(four.successor().map(|s| s.t), Some(3));
        }

        #[test]
        fn successor_largest() {
            let bst = BinarySearchTree::from_iter([4, 3, 5]);
            let four = bst.get(&5).unwrap();
            assert_eq!(four.successor().map(|s| s.t), None);
        }

        #[test]
        fn successor_left_subtree_immediate() {
            let bst = BinarySearchTree::from_iter([5, 3]);
            let four = bst.get(&3).unwrap();
            assert_eq!(four.successor().map(|s| s.t), Some(5));
        }

        #[test]
        fn successor_left_subtree_ancestor() {
            let bst = BinarySearchTree::from_iter([5, 3, 4]);
            let four = bst.get(&4).unwrap();
            assert_eq!(four.successor().map(|s| s.t), Some(5));
        }

        #[test]
        fn predecessor_has_left() {
            let bst = BinarySearchTree::from_iter([4, 3, 2]);
            let four = bst.get(&3).unwrap();
            assert_eq!(four.predecessor().map(|s| s.t), Some(2));
        }

        #[test]
        fn predecessor_smallest() {
            let bst = BinarySearchTree::from_iter([4, 3, 2]);
            let four = bst.get(&2).unwrap();
            assert_eq!(four.predecessor().map(|s| s.t), None);
        }

        #[test]
        fn predecessor_right_subtree_immediate() {
            let bst = BinarySearchTree::from_iter([4, 5]);
            let four = bst.get(&5).unwrap();
            assert_eq!(four.predecessor().map(|s| s.t), Some(4));
        }

        #[test]
        fn predecessor_right_subtree_ancestor() {
            let bst = BinarySearchTree::from_iter([1, 3, 2]);
            let four = bst.get(&2).unwrap();
            assert_eq!(four.predecessor().map(|s| s.t), Some(1));
        }
    }
}
