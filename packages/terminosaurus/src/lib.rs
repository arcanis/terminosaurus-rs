struct DivProps {
}

trait Renderer {
    fn create_div(&mut self, params: DivProps) -> usize;

    fn create_text(&mut self, content: String) -> usize;
    fn update_text(&mut self, node_id: usize, content: String);

    fn append_child(&mut self, parent_id: usize, child_id: usize);
    fn insert_before(&mut self, new_child_id: usize, next_child_id: usize);
    fn remove_child(&mut self, child_id: usize);
}
