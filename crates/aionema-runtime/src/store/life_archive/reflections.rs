//! Rebuild reflection inputs from the cited historical versions, including superseded
//! material, and rerun the same citation and layer checks as the native worker.
use super::*;
use reflection::{Input, Layer, Material, Passage, Report, Spec};

pub(super) fn prune(tx: &Transaction<'_>, state: &mut Snapshot) -> Result<()> {
    let mut retained = Vec::new();
    for entry in state.subject.extracts.drain(..) {
        let exists:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM reflections WHERE scope=?1 AND id=?2 AND phase='completed')",
            params![serde_json::to_string(&entry.scope)?,entry.job],|r|r.get(0))?;
        if exists {
            retained.push(entry);
        }
    }
    state.subject.extracts = retained;
    Ok(())
}

pub(super) fn verify(db: &Connection, s: &Snapshot) -> Result<()> {
    let mut q = db.prepare("SELECT scope,id,spec,versions,basis,phase,report FROM reflections")?;
    let mut rows = q.query([])?;
    while let Some(r) = rows.next()? {
        let scope: Scope = serde_json::from_str(&r.get::<_, String>(0)?)?;
        let spec: Spec = serde_json::from_str(&r.get::<_, String>(2)?)?;
        let versions: Vec<u64> = serde_json::from_str(&r.get::<_, String>(3)?)?;
        let evidence: Vec<String> = serde_json::from_str(&r.get::<_, String>(4)?)?;
        let report: Report = serde_json::from_str(&r.get::<_, String>(6)?)?;
        require(
            !s.shadow
                && r.get::<_, String>(5)? == "completed"
                && s.subject.grant(&scope).is_some()
                && spec.id == r.get::<_, String>(1)?
                && spec.id == report.job
                && !spec.id.trim().is_empty()
                && scope == report.scope
                && spec.kind == report.kind
                && versions.len() == spec.objects.len()
                && (1..=64).contains(&spec.objects.len())
                && (1..=16).contains(&spec.max_passages)
                && (1..=s.revision).contains(&report.source_revision),
        )?;
        let mut materials = Vec::new();
        for (id, version) in spec.objects.iter().zip(versions) {
            let item = s
                .item_history(&scope, id)
                .into_iter()
                .find(|x| x.version == version)
                .ok_or(StoreError::Format)?;
            materials.push(Material {
                scope: scope.clone(),
                id: item.id,
                label: item.label,
                text: item.detail,
                version,
                at: item.at,
                basis: item.basis,
                evidence: item.evidence,
            });
        }
        require(
            evidence
                .iter()
                .eq(materials.iter().flat_map(|m| &m.evidence)),
        )?;
        let input = Input {
            scope,
            kind: spec.kind,
            topic: spec.topic,
            limit: spec.max_passages,
            materials,
        };
        let passages = report
            .passages
            .iter()
            .map(|p| Passage {
                text: p.text.clone(),
                citations: p.citations.clone(),
            })
            .collect();
        require(input.check(passages).map_err(|_| StoreError::Format)? == report.passages)?;
    }
    Ok(())
}

pub(super) fn index(db: &Connection, s: &Snapshot) -> Result<()> {
    for entry in &s.subject.extracts {
        let (spec, report): (String, String) = db.query_row(
            "SELECT spec,report FROM reflections WHERE scope=?1 AND id=?2 AND phase='completed'",
            params![serde_json::to_string(&entry.scope)?, entry.job],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let report: Report = serde_json::from_str(&report)?;
        let spec: Spec = serde_json::from_str(&spec)?;
        require(
            !entry.items.is_empty()
                && entry.items.iter().all(|id| {
                    report.passages.iter().any(|p| {
                        p.layer == Layer::Extract && p.citations.iter().any(|c| c.item == *id)
                    })
                })
                && entry.sources.iter().map(|m| &m.item).eq(&spec.objects),
        )?;
        for src in &entry.sources {
            require(
                s.item_history(&entry.scope, &src.item)
                    .iter()
                    .any(|x| x.version == src.version && src.evidence == x.evidence),
            )?;
        }
    }
    Ok(())
}
