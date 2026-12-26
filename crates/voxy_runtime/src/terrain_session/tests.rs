use super::*;

fn pit(t: &mut TerrainSession) -> Result<()> {
    for top in [10, 7] {
        let at = t.ground([-1, -1])?;
        assert_eq!(at.ray, [-1, top, -1]);
        assert_eq!(at.contact, at.ray);
        assert!((at.feet_y - (top + 1) as f64).abs() < 1e-5);
        let report = t.fill([-3, top - 2, -3], [2, top, 2], "voxy:air")?;
        assert_eq!((report.changed_voxels, report.changed_chunks), (108, 4));
    }
    let bottom = t.ground([-1, -1])?;
    assert_eq!(bottom.ray, [-1, 4, -1]);
    assert_eq!(bottom.ray, bottom.contact);
    let p = [-1, 5, -1];
    t.fill(p, p, "voxy:stone")?;
    let placed = t.ground([-1, -1])?;
    assert_eq!((placed.ray, placed.contact), (p, p));
    Ok(())
}

#[test]
fn evicted_edited_chunks_restore_across_restart_with_matching_light_mesh_and_support() -> Result<()>
{
    let mut t = TerrainSession::new(19, 1)?;
    assert_eq!(t.verify()?, 9);
    let original = t.fingerprint();
    pit(&mut t)?;
    let after = t.fingerprint();
    assert_ne!(original, after);
    let place = t.ground([-1, -1])?;
    assert_eq!(t.verify()?, 9);
    let trip = t.travel([-5, 0])?;
    assert_eq!(trip.evicted, 4);
    let far = t.fingerprint();
    let data = t.checkpoint()?;
    drop(t);
    let mut loaded = TerrainSession::restore(&data)?;
    assert_eq!(loaded.fingerprint(), far);
    assert_eq!(loaded.center(), [-5, 0]);
    assert!(loaded.ground([-1, -1]).is_err());
    assert_eq!(loaded.travel([0, 0])?.restored, 4);
    assert_eq!(loaded.fingerprint(), after);
    assert_eq!(loaded.ground([-1, -1])?, place);
    assert_eq!(loaded.verify()?, 9);
    assert_eq!(loaded.cell([-1, 5, -1])?.key, "voxy:stone");
    assert_eq!(loaded.cell([0, 5, 0])?.key, "voxy:air");
    let next = loaded.fill([-1, 5, -1], [-1, 5, -1], "voxy:air")?;
    assert_eq!(next.commit, 3);
    assert_eq!(loaded.ground([-1, -1])?.contact, [-1, 4, -1]);
    Ok(())
}

#[test]
fn invalid_or_noop_edits_and_invalid_travel_are_atomic() -> Result<()> {
    let mut t = TerrainSession::new(19, 0)?;
    let before = t.checkpoint()?;
    for (min, max, name) in [
        ([-1, 5, -1], [1, 5, 1], "voxy:air"),
        ([0, 0, 0], [31, 31, 31], "voxy:air"),
        ([0, 0, 0], [1, 0, 0], "voxy:unknown"),
        ([0, 31, 0], [0, 31, 0], "voxy:air"),
        ([2, 5, 2], [1, 5, 2], "voxy:stone"),
        ([i64::MIN, 0, 0], [i64::MAX, 0, 0], "voxy:air"),
    ] {
        assert!(t.fill(min, max, name).is_err(), "{min:?}..{max:?}");
    }
    assert!(t.travel([i64::MAX, i64::MIN]).is_err());
    assert_eq!(before, t.checkpoint()?);
    assert_eq!(t.verify()?, 1);
    Ok(())
}

#[test]
fn reject_truncated_or_substituted_checkpoint_data() -> Result<()> {
    let mut t = TerrainSession::new(19, 1)?;
    pit(&mut t)?;
    let data = t.checkpoint()?;
    for offset in [0, 7, 8, 12, 42, data.len() / 2, data.len() - 1] {
        assert!(TerrainSession::restore(&data[..offset]).is_err());
        let mut broken = data.clone();
        broken[offset] ^= 1;
        assert!(TerrainSession::restore(&broken).is_err());
    }
    let mut trailing = data;
    trailing.push(0);
    assert!(TerrainSession::restore(&trailing).is_err());
    Ok(())
}
