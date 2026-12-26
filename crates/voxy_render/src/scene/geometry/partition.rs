use super::{SceneError, SceneMesh, SceneVertex};

impl SceneMesh {
    /// Detach triangles whose three vertices belong to a separate draw.
    /// The original mesh keeps stable vertex IDs for GPU deformations.
    /// Only the detached mesh remaps vertices. Keep source order in both.
    ///
    /// # Errors
    /// Rejects invalid geometry and detaching every triangle. No match
    /// leaves the source untouched and returns None.
    pub fn take_layer(
        &mut self,
        matches: impl Fn(&SceneVertex) -> bool,
    ) -> Result<Option<Self>, SceneError> {
        self.validate_for_upload()?;
        let mut indices = Vec::new();
        let mut kept = 0;
        for read in (0..self.indices.len()).step_by(3) {
            let tri = &self.indices[read..read + 3];
            if tri.iter().all(|&v| matches(&self.vertices[v as usize])) {
                indices.extend_from_slice(tri);
            } else {
                if kept != read {
                    self.indices.copy_within(read..read + 3, kept);
                }
                kept += 3;
            }
        }
        if kept == 0 {
            return Err(SceneError::InvalidGeometry);
        }
        let Some(&lo) = indices.iter().min() else {
            return Ok(None);
        };
        let hi = *indices.iter().max().expect("nonempty selection");
        let mut map = vec![u32::MAX; (hi - lo) as usize + 1];
        let mut vertices = Vec::new();
        let mut material_coordinates = self.material_coordinates.as_ref().map(|_| Vec::new());
        let mut authored_normals = self.authored_normals.as_ref().map(|_| Vec::new());
        for v in &mut indices {
            let slot = &mut map[(*v - lo) as usize];
            if *slot == u32::MAX {
                *slot = vertices.len() as u32;
                let i = *v as usize;
                vertices.push(self.vertices[i]);
                if let (Some(src), Some(dst)) =
                    (&self.material_coordinates, &mut material_coordinates)
                {
                    dst.push(src[i]);
                }
                if let (Some(src), Some(dst)) = (&self.authored_normals, &mut authored_normals) {
                    dst.push(src[i]);
                }
            }
            *v = *slot;
        }
        self.indices.truncate(kept);
        Ok(Some(Self {
            vertices,
            indices,
            material_coordinates,
            authored_normals,
            material_parameters: self.material_parameters,
            validated: true,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detached_faces_are_compact_and_body_bindings_stay_stable() {
        let v = SceneMesh::quad([1.; 4]).vertices()[0];
        let mut vertices = vec![v; 8];
        for (i, v) in vertices.iter_mut().enumerate() {
            v.uv = [(i % 2) as f32, i as f32];
        }
        let mut mesh = SceneMesh::new(vertices.clone(), vec![7, 3, 1, 2, 4, 6, 3, 5, 1, 7, 2, 4])
            .unwrap()
            .with_normals(vec![[1., 0., 0.]; 8])
            .unwrap()
            .with_material_coordinates((0..8).map(|i| [i as f32; 3]).collect())
            .unwrap()
            .with_material_parameters([0.5; 4])
            .unwrap();
        let layer = mesh.take_layer(|v| v.uv[0] == 1.).unwrap().unwrap();
        assert_eq!(mesh.vertices(), vertices);
        assert_eq!(mesh.indices(), [2, 4, 6, 7, 2, 4]);
        assert_eq!(layer.indices(), [0, 1, 2, 1, 3, 2]);
        assert_eq!(layer.vertices().len(), 4);
        assert_eq!(layer.authored_normals().unwrap().len(), 4);
        assert_eq!(layer.explicit_material_coordinates().unwrap()[1], [3.; 3]);
        assert_eq!(layer.material_parameters, [0.5; 4]);
        assert!(mesh.take_layer(|_| false).unwrap().is_none());
        assert!(mesh.take_layer(|_| true).is_err());
        assert_eq!(mesh.indices(), [2, 4, 6, 7, 2, 4]);
    }
}
