//! Identity-mode request dispatch: authenticate/permission each named identity
//! command before touching input queues, checkpoint capture or server state.
use super::*;
use voxy_scene::{
    IdentityAuthority, IdentityCommand, IdentityRequest, IdentityWireError, ScopedCommandRequest,
    ScopedPredictionReply, ScopedSnapshotReply, decode_baseline_body, encode_identity_error,
};

pub(super) fn serve(
    mut connection: impl Read + Write,
    state: &RwLock<PublishedState>,
    local_input: Option<&LocalInput>,
    checkpoints: Option<&SyncSender<checkpoint::Request>>,
    authority: &IdentityAuthority,
    peer_certificate_fingerprint: Option<&[u8; 32]>,
) -> Result<()> {
    let request = match IdentityRequest::read_frame(&mut connection, MAX_SNAPSHOT_BYTES) {
        Ok(request) => request,
        Err(IdentityWireError::Io(error)) => return Err(error.into()),
        Err(error) => {
            let _ = reject(
                &mut connection,
                &format!("identity protocol rejected: {error}"),
            );
            return Err(error.into());
        }
    };
    let authorized =
        match authority.authorize(request.command, &request, peer_certificate_fingerprint) {
            Ok(authorized) => authorized,
            Err(error) => {
                let _ = reject(&mut connection, &error.to_string());
                return Err(error.into());
            }
        };
    let command = request.command;
    let inner = match dispatch(
        command,
        &request,
        authorized.session_id(),
        authorized.epoch(),
        state,
        local_input,
        checkpoints,
    ) {
        Ok(inner) => inner,
        Err(error) => {
            authority.record_dispatch_failure(authorized.name(), command, "dispatch_failed");
            let _ = reject(&mut connection, &error.to_string());
            return Err(error);
        }
    };
    let reply = authorized.encode_reply(command, &inner);
    connection.write_all(&reply)?;
    connection.flush()?;
    Ok(())
}

fn reject(connection: &mut impl Write, message: &str) -> Result<()> {
    connection.write_all(&encode_identity_error(message))?;
    connection.flush()?;
    Ok(())
}

fn require_empty_body(command: IdentityCommand, body: &[u8]) -> Result<()> {
    if !body.is_empty() {
        return Err(format!("{} request must not carry a body", command.name()).into());
    }
    Ok(())
}

fn dispatch(
    command: IdentityCommand,
    request: &IdentityRequest,
    session_id: u64,
    epoch: u64,
    state: &RwLock<PublishedState>,
    local_input: Option<&LocalInput>,
    checkpoints: Option<&SyncSender<checkpoint::Request>>,
) -> Result<Vec<u8>> {
    let mut inner = Vec::new();
    match command {
        IdentityCommand::Snapshot => {
            let requested = decode_baseline_body(&request.body)?;
            if request.epoch > epoch {
                return Err("stale server epoch".into());
            }
            let baseline = if request.epoch != epoch {
                SnapshotBaseline::Full
            } else {
                requested
            };
            let (update, _tick, _applied) = select_authoritative_update(state, baseline)?;
            ScopedSnapshotReply {
                session_id,
                epoch,
                update,
            }
            .write_frame(&mut inner, MAX_SNAPSHOT_BYTES)?;
        }
        IdentityCommand::Prediction => {
            local_input.ok_or("local input is disabled")?;
            let requested = decode_baseline_body(&request.body)?;
            if request.epoch > epoch {
                return Err("stale server epoch".into());
            }
            let baseline = if request.epoch != epoch {
                SnapshotBaseline::Full
            } else {
                requested
            };
            let (update, tick, (applied_sequence, applied_tick)) =
                select_authoritative_update(state, baseline)?;
            ScopedPredictionReply {
                session_id,
                epoch,
                applied_sequence,
                applied_tick,
                state_tick: tick,
                update,
            }
            .write_frame(&mut inner, MAX_SNAPSHOT_BYTES)?;
        }
        IdentityCommand::Character => {
            require_empty_body(command, &request.body)?;
            let scope = scoped(session_id, epoch);
            write_character_scoped(&mut inner, state, None, &scope, epoch)?;
        }
        IdentityCommand::Checkpoint | IdentityCommand::Save => {
            require_empty_body(command, &request.body)?;
            let inbox = checkpoints.ok_or("game checkpoint requires controller access")?;
            checkpoint::write_scoped_reply(&mut inner, inbox, None, session_id, epoch)?;
        }
        IdentityCommand::UnsequencedInput => {
            if request.body.len() != 1 {
                return Err("unsequenced input body must carry one key byte".into());
            }
            let key = input_key(request.body[0])?;
            let input = local_input.ok_or("local input is disabled")?;
            input
                .commands
                .try_send(InputCommand {
                    key,
                    sequence: None,
                })
                .map_err(|error| error.to_string())?;
            let scope = scoped(session_id, epoch);
            write_scoped_unsequenced_ack(&mut inner, None, &scope, epoch)?;
        }
        IdentityCommand::SequencedInput => {
            if request.body.len() != 9 {
                return Err("sequenced input body must carry sequence and one key byte".into());
            }
            let sequence = u64::from_be_bytes(
                request.body[..8]
                    .try_into()
                    .map_err(|_| "invalid input sequence bytes")?,
            );
            let key = input_key(request.body[8])?;
            let input = local_input.ok_or("local input is disabled")?;
            let accepted = input.accept(sequence, key)?;
            let scope = scoped(session_id, epoch);
            write_scoped_input_ack(&mut inner, None, &scope, epoch, accepted)?;
        }
        IdentityCommand::Applied => {
            require_empty_body(command, &request.body)?;
            let applied = state
                .read()
                .map_err(|_| "snapshot state lock poisoned")?
                .applied;
            let scope = scoped(session_id, epoch);
            write_scoped_applied_input(&mut inner, None, &scope, epoch, applied)?;
        }
    }
    Ok(inner)
}

fn scoped(session_id: u64, epoch: u64) -> ScopedCommandRequest {
    // Identity requests already validated session/epoch; the scope struct is
    // only used by the shared unkeyed scoped reply writers.
    ScopedCommandRequest {
        session_id,
        epoch: epoch.max(1),
    }
}
