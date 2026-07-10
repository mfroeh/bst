#![feature(box_into_inner, dropck_eyepatch)]
#![warn(missing_debug_implementations)]
use std::{
    fmt::Debug,
    marker::PhantomData,
    ops::{Deref, DerefMut},
    ptr::NonNull,
};

pub mod iter;
pub use iter::IterNode;
#[cfg(test)]
use quickcheck::Arbitrary;

use crate::{
    Color::{Black, Red},
    Node::Sentinel,
    iter::Iter,
};

struct NodePtr<T>(NonNull<RealNode<T>>);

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
    type Target = RealNode<T>;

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
    // SAFETY: The only ways to deallocate nodes by tree are:
    // remove, clear and drop all of which require &mut BinarySearchTree and are thus not callable, whilst shared references exist.
    // Note that whilst the given out reference can be mutated, the only changes that can be made to it are unobserveable due to privacy.
    // The things that may change are parent, left, right, color. The contained t, which is the only exposed field, is immutable.
    fn as_static_ref<'a>(&self) -> &'a RealNode<T> {
        unsafe { self.0.as_ref() }
    }
}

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

    pub fn insert(&mut self, t: T)
    where
        T: Ord,
    {
        let mut parent = Sentinel;
        let mut x = self.root;
        while let Node::Node(node) = x {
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
                self.root = Node::Node(RealNode::new(Sentinel, t).as_node_ptr());
                self.root.node()
            }
            Node::Node(mut parent) => {
                if t <= parent.t {
                    parent.left = Node::Node(RealNode::new(Node::Node(parent), t).as_node_ptr());
                    parent.left.node()
                } else {
                    parent.right = Node::Node(RealNode::new(Node::Node(parent), t).as_node_ptr());
                    parent.right.node()
                }
            }
        }
        .unwrap();
        self.insert_fixup(node);
        assert_eq!(self.root.color(), Black);
    }

    pub fn get<'t>(&self, t: &'t T) -> Option<&RealNode<T>>
    where
        T: Ord,
    {
        let mut x = self.root;
        while let Node::Node(node) = x {
            match t.cmp(&node.t) {
                std::cmp::Ordering::Less => x = node.left,
                std::cmp::Ordering::Equal => return Some(node.as_static_ref()),
                std::cmp::Ordering::Greater => x = node.right,
            }
        }
        None
    }

    pub fn min(&self) -> Option<&RealNode<T>> {
        self.root.node().map(|ro| ro.as_static_ref().min())
    }

    pub fn max(&self) -> Option<&RealNode<T>> {
        self.root.node().map(|ro| ro.as_static_ref().max())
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
        while let Some(mut top) = stack.pop() {
            if let Node::Node(left) = top.left {
                stack.push(left);
            }
            if let Node::Node(right) = top.right {
                stack.push(right);
            }
            drop(unsafe { Box::from_raw(NonNull::from_mut(top.0.as_mut()).as_ptr()) });
        }
        self.len = 0;
    }

    pub fn root(&self) -> Option<&RealNode<T>> {
        self.root.node().map(|ro| ro.as_static_ref())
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
            root.as_static_ref().iter_node()
        } else {
            IterNode { stack: vec![] }
        }
    }
}

impl<T> BinarySearchTree<T> {
    fn rotate_left(&mut self, mut x: NodePtr<T>) {
        //    x
        //  a   y
        //     b g
        // turns into
        //    y
        //  x   g
        // a b

        // let x = unsafe { x_ptr.as_mut() };
        let mut y = x.right.unwrap();
        // let y = unsafe { y_ptr.as_mut() };

        // x.right points to y.left and y.left to x
        x.right = y.left;
        if let Node::Node(mut y_left) = y.left {
            y_left.p = Node::Node(x);
        }

        // x.p.{left/right} points to y instead of x
        // y.p points to x.p
        if let Node::Node(mut x_parent) = x.p {
            if x_parent.left.map_or_default(|l| l == x) {
                x_parent.left = Node::Node(y);
            } else {
                x_parent.right = Node::Node(y);
            }
        } else {
            self.root = Node::Node(y);
        }
        y.p = x.p;

        // y.left points to x and x.p to y
        y.left = Node::Node(x);
        x.p = Node::Node(y);
    }

    fn rotate_right(&mut self, mut y: NodePtr<T>) {
        //    y
        //  x   g
        // a b
        // turns into
        //    x
        //  a   y
        //     b g

        // let y = unsafe { y_ptr.as_mut() };
        // let mut x_ptr = y.left.unwrap();
        let mut x = y.left.unwrap();

        // y.left points to x.right and y.right to x
        y.left = x.right;
        if let Node::Node(mut x_right) = x.right {
            x_right.p = Node::Node(y);
        }

        // y.p.{left/right} points to x instead of y
        // x.p points to y.p
        if let Node::Node(mut y_parent) = y.p {
            if y_parent.left.map_or_default(|l| l == y) {
                y_parent.left = Node::Node(x);
            } else {
                y_parent.right = Node::Node(x);
            }
        } else {
            self.root = Node::Node(x);
        }
        x.p = y.p;

        // x.right points to y and y.p to x
        x.right = Node::Node(y);
        y.p = Node::Node(x);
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

impl<T: Clone> Clone for BinarySearchTree<T> {
    fn clone(&self) -> Self {
        let Some(root) = self.root.node() else {
            return Self::new();
        };

        fn clone_node<T: Clone>(p: Node<T>, node: &RealNode<T>) -> Node<T> {
            let mut new = RealNode::new(p, node.t.clone()).as_node_ptr();
            new.left = node
                .left
                .map_or_default(|l| clone_node(Node::Node(new), &l));
            new.right = node
                .right
                .map_or_default(|r| clone_node(Node::Node(new), &r));
            Node::Node(new)
        }

        let root = clone_node(Sentinel, &root);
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
            .field("root", &self.root.node().map(|ro| ro.as_static_ref()))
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
            Node::Sentinel => Black,
            Node::Node(node) => node.color,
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
        while let Node::Node(left) = x.left {
            x = left.as_static_ref();
        }
        x
    }

    pub fn max(&self) -> &RealNode<T> {
        let mut x = self;
        while let Node::Node(right) = x.right {
            x = right.as_static_ref();
        }
        x
    }

    pub fn predecessor(&self) -> Option<&RealNode<T>>
    where
        T: Ord,
    {
        match self.left {
            Node::Node(ref left) => Some(RealNode::max(left)),
            Sentinel => {
                // If we dont have a left subtree, there are two options:
                // 1. If we, or one of our ancestors, forms a right-subtree, then that ancestor is the predecessor.
                //    This will also be first ancestor that has a value <= us.
                // 2. If we are in no right-subtrees, we are the smallest node in the tree and have no predecessor.
                let mut x = self;
                while let Node::Node(p) = x.p {
                    if p.right
                        .map_or_default(|r| r == NodePtr(NonNull::from_ref(x)))
                    {
                        return Some(p.as_static_ref());
                    }
                    x = p.as_static_ref();
                }
                None
            }
        }
    }

    pub fn successor(&self) -> Option<&RealNode<T>> {
        match self.right {
            Node::Node(ref right) => Some(RealNode::min(right)),
            Sentinel => {
                // If we dont have a right subtree, there are two options:
                // 1. If we are, or one of our ancestors, forms a left-subtree, then that ancestor is the successor.
                //    This will also be the first ancestor that has a value > us.
                // 2. If we are in no left-subtrees, we are the largest node in the tree and have no successor.
                let mut x = self;
                while let Node::Node(p) = x.p {
                    if p.left
                        .map_or_default(|l| l == NodePtr(NonNull::from_ref(x)))
                    {
                        return Some(p.as_static_ref());
                    }
                    x = p.as_static_ref();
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
            color: Red,
        }
    }

    fn as_node_ptr(self) -> NodePtr<T> {
        NodePtr(NonNull::new(Box::into_raw(Box::new(self))).expect("allocate node"))
    }

    fn parent(&self) -> Option<NodePtr<T>> {
        self.p.node()
    }

    fn grandparent(&self) -> Option<NodePtr<T>> {
        self.p.node().map_or_default(|p| p.parent())
    }
}

impl<T> Deref for RealNode<T> {
    type Target = T;

    fn deref(&self) -> &Self::Target {
        &self.t
    }
}

impl<T: PartialEq> PartialEq for RealNode<T> {
    fn eq(&self, other: &Self) -> bool {
        self.t == other.t && self.color == other.color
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
        if let Node::Node(left) = self.left {
            write!(f, "({:?})", left)?;
        }
        write!(f, " <{:?},{:?}> ", self.t, self.color)?;
        if let Node::Node(right) = self.right {
            write!(f, "({:?})", right)?;
        }
        Ok(())
    }
}

#[cfg(test)]
impl<T: Arbitrary + Ord + Debug> quickcheck::Arbitrary for BinarySearchTree<T> {
    fn arbitrary(g: &mut quickcheck::Gen) -> Self {
        let vec = <Vec<T> as quickcheck::Arbitrary>::arbitrary(g);
        dbg!(&vec[..vec.len().min(4)]);
        BinarySearchTree::from_iter(vec.into_iter().take(4))
    }
}

#[cfg(test)]
mod tests {
    mod bst {
        use std::collections::VecDeque;

        use super::super::*;
        use quickcheck_macros::quickcheck;

        fn assert_tree_equal<T: PartialEq + Debug + Clone>(
            tree: &BinarySearchTree<T>,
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

        #[quickcheck]
        #[cfg_attr(miri, ignore)]
        fn bst_property(bst: BinarySearchTree<i64>) {
            fn dfs(node: Node<i64>, le: i64, ge: i64) {
                if let Node::Node(node) = node {
                    assert!(node.t <= le);
                    assert!(node.t >= ge);
                    dfs(node.left, node.t, ge);
                    dfs(node.right, le, node.t);
                }
            }
            dfs(bst.root, i64::MAX, i64::MIN);
        }

        #[quickcheck]
        #[cfg_attr(miri, ignore)]
        fn red_black_property_2(bst: BinarySearchTree<u8>) {
            // todo
            dbg!(&bst);
            assert_eq!(bst.root().unwrap().color, Black);
        }

        // #[test]
        // fn remove_leaf() {
        //     let mut bst = BinarySearchTree::from_iter([2, 4]);
        //     bst.remove(&4);

        //     assert_eq!(bst.len(), 1);
        //     let root = bst.get(&2);
        //     assert!(root.is_some());
        //     let root = root.unwrap();
        //     assert!(root.p.is_none());

        //     assert!(root.left.is_none());
        //     assert!(root.right.is_none());
        // }

        // #[test]
        // fn remove_leaf_root() {
        //     let mut bst = BinarySearchTree::from_iter([2]);
        //     bst.remove(&2);

        //     assert!(bst.is_empty());
        //     let root = bst.get(&2);
        //     assert!(root.is_none());
        // }

        // #[test]
        // fn remove_single_child_left() {
        //     let mut bst = BinarySearchTree::from_iter([2, 4, 3]);
        //     bst.remove(&4);

        //     assert_eq!(bst.len(), 2);
        //     let root = bst.get(&2);
        //     assert!(root.is_some());
        //     let root = root.unwrap();
        //     assert!(root.p.is_none());

        //     assert!(root.left.is_none());
        //     let right = root.right.node();
        //     assert!(right.is_some());
        //     let right = right.unwrap();
        //     assert_eq!(unsafe { right.as_ref() }.t, 3);
        //     assert_eq!(unsafe { right.as_ref().p.node().unwrap().as_ref() }.t, 2);
        // }

        // #[test]
        // fn remove_single_child_right() {
        //     let mut bst = BinarySearchTree::from_iter([2, 4, 5]);
        //     bst.remove(&4);

        //     assert_eq!(bst.len(), 2);
        //     let root = bst.get(&2);
        //     assert!(root.is_some());
        //     let root = root.unwrap();
        //     assert!(root.p.is_none());

        //     assert!(root.left.is_none());
        //     let right = root.right.node();
        //     assert!(right.is_some());
        //     let right = right.unwrap();
        //     assert_eq!(unsafe { right.as_ref() }.t, 5);
        //     assert_eq!(unsafe { right.as_ref().p.node().unwrap().as_ref() }.t, 2);
        // }

        // #[test]
        // fn remove_both_childs_immediate_successor() {
        //     let mut bst = BinarySearchTree::new();
        //     bst.insert(2);
        //     bst.insert(4);
        //     bst.insert(5); // successor
        //     bst.insert(3);
        //     bst.remove(&4);

        //     assert_eq!(bst.len(), 3);
        //     let root = bst.get(&2);
        //     assert!(root.is_some());
        //     let root = root.unwrap();
        //     assert!(root.p.is_none());

        //     assert!(root.left.is_none());
        //     let right = root.right.node();
        //     assert!(right.is_some());
        //     let right = right.unwrap();
        //     assert_eq!(unsafe { right.as_ref() }.t, 5);
        //     assert_eq!(unsafe { right.as_ref().p.node().unwrap().as_ref() }.t, 2);

        //     let right_right = unsafe { right.as_ref() }.right;
        //     assert!(right_right.is_none());

        //     let right_left = unsafe { right.as_ref() }.left.node();
        //     assert!(right_left.is_some());
        //     let right_left = right_left.unwrap();
        //     assert_eq!(unsafe { right_left.as_ref() }.t, 3);
        //     assert_eq!(
        //         unsafe { right_left.as_ref().p.node().unwrap().as_ref() }.t,
        //         5
        //     );
        // }

        // #[test]
        // fn remove_both_childs_not_immediate() {
        //     let mut bst = BinarySearchTree::new();
        //     bst.insert(2);
        //     bst.insert(4);
        //     bst.insert(6);
        //     bst.insert(5); // successor
        //     bst.insert(3);
        //     bst.remove(&4);

        //     assert_eq!(bst.len(), 4);
        //     let root = bst.get(&2);
        //     assert!(root.is_some());
        //     let root = root.unwrap();
        //     assert!(root.p.is_none());

        //     assert!(root.left.is_none());
        //     let right = root.right.node();
        //     assert!(right.is_some());
        //     let right = right.unwrap();
        //     assert_eq!(unsafe { right.as_ref() }.t, 5);

        //     let right_right = unsafe { right.as_ref() }.right.node();
        //     assert!(right_right.is_some());
        //     let right_right = right_right.unwrap();
        //     assert_eq!(unsafe { right_right.as_ref() }.t, 6);
        //     assert_eq!(
        //         unsafe { right_right.as_ref().p.node().unwrap().as_ref() }.t,
        //         5
        //     );

        //     let right_left = unsafe { right.as_ref() }.left.node();
        //     assert!(right_left.is_some());
        //     let right_left = right_left.unwrap();
        //     assert_eq!(unsafe { right_left.as_ref() }.t, 3);
        //     assert_eq!(
        //         unsafe { right_left.as_ref().p.node().unwrap().as_ref() }.t,
        //         5
        //     );
        // }

        #[test]
        fn insert_all_cases() {
            let mut bst = BinarySearchTree::from_iter([11, 2, 14, 1, 7, 15, 5, 8]);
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
        fn insert() {
            let mut bst = BinarySearchTree::from_iter([89]);
            #[rustfmt::skip]
            assert_tree_equal(
                &bst,
                &[
                    &[Some((89, Black))],
                ],
            );

            // when
            bst.insert(179);

            // then
            #[rustfmt::skip]
            assert_tree_equal(
                &bst,
                &[
                    &[Some((89, Black))],
                    &[None, Some((179, Red))],
                ],
            );

            // when
            bst.insert(59);

            // then
            #[rustfmt::skip]
            assert_tree_equal(
                &bst,
                &[
                    &[Some((89, Black))],
                    &[Some((59, Red)), Some((179, Red))]
                ],
            );

            bst.insert(1);
            #[rustfmt::skip]
            assert_tree_equal(
                &bst,
                &[
                    &[Some((89, Black))],
                    &[Some((59, Black)), Some((179, Black))],
                    &[Some((1, Red)), None, None, None],
                ],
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

        // #[test]
        // fn rotate_left() {
        //     let mut bst = BinarySearchTree::new();
        //     let x = 5;
        //     let alpha = 3;
        //     let y = 10;
        //     let beta = 8;
        //     let gamma = 12;
        //     bst.extend([x, alpha, y, beta, gamma]);

        //     bst.rotate_left(bst.find_ptr(&x).unwrap());

        //     let y_node = unsafe { bst.root.unwrap().as_ref() };
        //     assert_eq!(y_node.t, y);
        //     assert!(y_node.p.is_none());
        //     assert_eq!(unsafe { y_node.right.unwrap().as_ref() }.t, gamma);
        //     let x_node = unsafe { y_node.left.unwrap().as_ref() };
        //     assert_eq!(x_node.t, x);

        //     assert_eq!(unsafe { x_node.right.unwrap().as_ref() }.t, beta);
        //     assert_eq!(unsafe { x_node.left.unwrap().as_ref() }.t, alpha);
        //     assert!(bst.iter().is_sorted());
        // }

        // #[test]
        // fn rotate_left_right_of_root() {
        //     let mut bst = BinarySearchTree::new();
        //     let root = 1;
        //     let x = 5;
        //     let alpha = 3;
        //     let y = 10;
        //     let beta = 8;
        //     let gamma = 12;
        //     bst.extend([root, x, alpha, y, beta, gamma]);

        //     bst.rotate_left(bst.find_ptr(&x).unwrap());

        //     let y_node = unsafe { bst.root.unwrap().as_ref().right.unwrap().as_ref() };
        //     assert_eq!(y_node.t, y);
        //     assert_eq!(unsafe { y_node.p.unwrap().as_ref() }.t, root);
        //     assert_eq!(unsafe { y_node.right.unwrap().as_ref() }.t, gamma);
        //     let x_node = unsafe { y_node.left.unwrap().as_ref() };
        //     assert_eq!(x_node.t, x);

        //     assert_eq!(unsafe { x_node.right.unwrap().as_ref() }.t, beta);
        //     assert_eq!(unsafe { x_node.left.unwrap().as_ref() }.t, alpha);
        //     assert!(bst.iter().is_sorted());
        // }

        // #[test]
        // fn rotate_left_left_of_root() {
        //     let mut bst = BinarySearchTree::new();
        //     let root = 15;
        //     let x = 5;
        //     let alpha = 3;
        //     let y = 10;
        //     let beta = 8;
        //     let gamma = 12;
        //     bst.extend([root, x, alpha, y, beta, gamma]);

        //     bst.rotate_left(bst.find_ptr(&x).unwrap());

        //     let y_node = unsafe { bst.root.unwrap().as_ref().left.unwrap().as_ref() };
        //     assert_eq!(y_node.t, y);
        //     assert_eq!(unsafe { y_node.p.unwrap().as_ref() }.t, root);
        //     assert_eq!(unsafe { y_node.right.unwrap().as_ref() }.t, gamma);
        //     let x_node = unsafe { y_node.left.unwrap().as_ref() };
        //     assert_eq!(x_node.t, x);

        //     assert_eq!(unsafe { x_node.right.unwrap().as_ref() }.t, beta);
        //     assert_eq!(unsafe { x_node.left.unwrap().as_ref() }.t, alpha);
        //     assert!(bst.iter().is_sorted());
        // }

        // #[test]
        // fn rotate_right() {
        //     let mut bst = BinarySearchTree::new();
        //     let y = 4;
        //     let gamma = 12;
        //     let x = 2;
        //     let alpha = 1;
        //     let beta = 3;
        //     bst.extend([y, gamma, x, alpha, beta]);

        //     bst.rotate_right(bst.find_ptr(&y).unwrap());

        //     let x_node = unsafe { bst.root.unwrap().as_ref() };
        //     assert_eq!(x_node.t, x);
        //     assert!(x_node.p.is_none());
        //     assert_eq!(unsafe { x_node.left.unwrap().as_ref() }.t, alpha);
        //     let y_node = unsafe { x_node.right.unwrap().as_ref() };
        //     assert_eq!(y_node.t, y);

        //     assert_eq!(unsafe { y_node.right.unwrap().as_ref() }.t, gamma);
        //     assert_eq!(unsafe { y_node.left.unwrap().as_ref() }.t, beta);
        //     assert!(bst.iter().is_sorted());
        // }

        // #[test]
        // fn rotate_right_right_of_root() {
        //     let mut bst = BinarySearchTree::new();
        //     let root = 0;
        //     let y = 4;
        //     let gamma = 12;
        //     let x = 2;
        //     let alpha = 1;
        //     let beta = 3;
        //     bst.extend([root, y, gamma, x, alpha, beta]);

        //     bst.rotate_right(bst.find_ptr(&y).unwrap());

        //     let x_node = unsafe { bst.root.unwrap().as_ref().right.unwrap().as_ref() };
        //     assert_eq!(x_node.t, x);
        //     assert_eq!(unsafe { x_node.p.unwrap().as_ref() }.t, root);
        //     assert_eq!(unsafe { x_node.left.unwrap().as_ref() }.t, alpha);
        //     let y_node = unsafe { x_node.right.unwrap().as_ref() };
        //     assert_eq!(y_node.t, y);

        //     assert_eq!(unsafe { y_node.right.unwrap().as_ref() }.t, gamma);
        //     assert_eq!(unsafe { y_node.left.unwrap().as_ref() }.t, beta);
        //     assert!(bst.iter().is_sorted());
        // }

        // #[test]
        // fn rotate_right_left_of_root() {
        //     let mut bst = BinarySearchTree::new();
        //     let root = 15;
        //     let y = 4;
        //     let gamma = 12;
        //     let x = 2;
        //     let alpha = 1;
        //     let beta = 3;
        //     bst.extend([root, y, gamma, x, alpha, beta]);

        //     bst.rotate_right(bst.find_ptr(&y).unwrap());

        //     let x_node = unsafe { bst.root.unwrap().as_ref().left.unwrap().as_ref() };
        //     assert_eq!(x_node.t, x);
        //     assert_eq!(unsafe { x_node.p.unwrap().as_ref() }.t, root);
        //     assert_eq!(unsafe { x_node.left.unwrap().as_ref() }.t, alpha);
        //     let y_node = unsafe { x_node.right.unwrap().as_ref() };
        //     assert_eq!(y_node.t, y);

        //     assert_eq!(unsafe { y_node.right.unwrap().as_ref() }.t, gamma);
        //     assert_eq!(unsafe { y_node.left.unwrap().as_ref() }.t, beta);
        //     assert!(bst.iter().is_sorted());
        // }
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
