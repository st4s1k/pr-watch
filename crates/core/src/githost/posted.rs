use super::Post;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Posted {
    pub reviews: Vec<Post>,
    pub comments: Vec<Post>,
}
