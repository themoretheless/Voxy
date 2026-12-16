# Voxy source-line debug driver for the embedded LLDB Python interpreter.
# Runs inside `lldb -b -o "script ..." -- <program>` and speaks line-delimited
# JSON on stdin/stdout. Every response line starts with the VOXYDBG marker so
# normal LLDB output can be ignored safely. Bounded and deterministic: all
# lists and strings are clipped to fixed limits and paths are resolved against
# the project root by the Rust adapter.
import json
import os
import select
import sys
import time

import lldb

PREFIX = "VOXYDBG "
MAX_FRAMES = 32
MAX_LOCALS = 32
MAX_CHARS = 240
HALTED_STATES = (
    lldb.eStateStopped,
    lldb.eStateCrashed,
    lldb.eStateExited,
    lldb.eStateDetached,
    lldb.eStateInvalid,
)


def clip(value, limit=MAX_CHARS):
    if value is None:
        return ""
    text = str(value)
    if len(text) <= limit:
        return text
    return text[:limit] + "\u2026"


def emit(payload):
    try:
        sys.stdout.write(PREFIX + json.dumps(payload, ensure_ascii=True) + "\n")
        sys.stdout.flush()
    except Exception:
        pass


def safe(fn, default=None):
    try:
        return fn()
    except Exception:
        return default


def stop_reason_data(thread, index):
    try:
        return int(thread.GetStopReasonDataAtIndex(index))
    except Exception:
        return None


def value_text(value):
    raw = safe(lambda: value.GetValue(), None) or ""
    summary = safe(lambda: value.GetSummary(), None) or ""
    if raw and summary and summary != raw:
        return f"{raw} ({summary})"
    return summary or raw


class Driver:
    def __init__(self):
        self.debugger = lldb.debugger
        self.target = lldb.target
        self.process = None
        self.inbuf = b""
        self.bp_ids = {}
        self.bp_lldb = {}
        self.entry_bp = None
        self.interrupt_requested = False
        self.killed = False
        self.done = False
        self.root = os.environ.get("VOXY_PROJECT_ROOT", "")

    # -- protocol plumbing -------------------------------------------------
    def read_line(self, timeout=None):
        while b"\n" not in self.inbuf:
            if timeout is None:
                try:
                    chunk = os.read(0, 65536)
                except OSError:
                    return None
                if not chunk:
                    return None
                self.inbuf += chunk
            else:
                try:
                    ready, _, _ = select.select([0], [], [], timeout)
                except (OSError, ValueError):
                    return None
                if not ready:
                    return ""
                try:
                    chunk = os.read(0, 65536)
                except OSError:
                    return None
                if not chunk:
                    return None
                self.inbuf += chunk
        line, self.inbuf = self.inbuf.split(b"\n", 1)
        return line.decode("utf-8", "replace").strip()

    def cleanup(self, kill=False):
        process = self.process
        if kill and process is not None and process.IsValid():
            safe(lambda: process.Kill())
        self.process = None

    def run(self):
        emit({"event": "ready"})
        while not self.done:
            line = self.read_line(None)
            if line is None:
                self.cleanup(kill=True)
                return
            if not line:
                continue
            try:
                request = json.loads(line)
            except Exception:
                emit({"event": "error", "message": "invalid debugger command"})
                continue
            try:
                self.dispatch(request)
            except Exception as exc:  # keep the driver alive on unexpected errors
                emit({"event": "error", "message": clip("debugger driver error: " + str(exc), 400)})
        self.cleanup(kill=False)

    def dispatch(self, request):
        command = request.get("cmd")
        if command == "set_breakpoint":
            self.set_breakpoint(request)
        elif command == "clear_breakpoints":
            self.clear_breakpoints()
        elif command == "launch":
            self.launch(request)
        elif command in ("continue", "step_over", "step_into", "step_out"):
            self.resume(command)
        elif command == "pause":
            self.request_interrupt()
        elif command == "terminate":
            self.terminate()
        elif command == "quit":
            self.cleanup(kill=True)
            self.done = True
        else:
            emit({"event": "error", "message": "unknown debugger command"})

    # -- breakpoints -------------------------------------------------------
    def create_breakpoint(self, file, line):
        candidates = []
        if file:
            candidates.append(file)
            base = os.path.basename(file)
            if base and base not in candidates:
                candidates.append(base)
            if self.root and not os.path.isabs(file):
                absolute = os.path.join(self.root, file)
                if absolute not in candidates:
                    candidates.append(absolute)
        pending = None
        for candidate in candidates:
            bp = safe(lambda: self.target.BreakpointCreateByLocation(candidate, line))
            if bp is None or not bp.IsValid():
                continue
            locations = safe(lambda: int(bp.GetNumLocations()), 0)
            if locations > 0:
                if pending is not None:
                    safe(lambda: self.target.BreakpointDelete(pending.GetID()))
                return bp
            if pending is None:
                pending = bp
            else:
                safe(lambda: self.target.BreakpointDelete(bp.GetID()))
        return pending

    def set_breakpoint(self, request):
        our_id = int(request.get("id", 0))
        file = str(request.get("file", ""))
        line = int(request.get("line", 0))
        if our_id in self.bp_ids:
            self.clear_breakpoint_id(our_id)
        bp = self.create_breakpoint(file, line)
        if bp is None or not bp.IsValid():
            emit({"event": "error", "message": "cannot create source breakpoint"})
            return
        lldb_id = int(bp.GetID())
        self.bp_ids[our_id] = lldb_id
        self.bp_lldb[lldb_id] = our_id
        locations = safe(lambda: int(bp.GetNumLocations()), 0)
        emit(
            {
                "event": "breakpoint",
                "id": our_id,
                "resolved": locations > 0,
                "locations": locations,
            }
        )

    def clear_breakpoint_id(self, our_id):
        lldb_id = self.bp_ids.pop(our_id, None)
        if lldb_id is not None:
            self.bp_lldb.pop(lldb_id, None)
            safe(lambda: self.target.BreakpointDelete(lldb_id))

    def clear_breakpoints(self):
        for our_id in list(self.bp_ids):
            self.clear_breakpoint_id(our_id)
        emit({"event": "cleared"})

    # -- process control ---------------------------------------------------
    def emit_running(self):
        emit({"event": "running"})

    def clear_entry_breakpoint(self):
        bp_id = self.entry_bp
        self.entry_bp = None
        if bp_id is not None:
            safe(lambda: self.target.BreakpointDelete(bp_id))

    def continue_to_rust_main(self):
        """Continue past the dyld entry stop to the debuggee's `main`, so
        stop-at-entry lands on user code instead of `_dyld_start`."""
        process = self.process
        if process is None or not process.IsValid():
            return False
        bp = safe(lambda: self.target.BreakpointCreateByName("main"))
        if bp is None or not bp.IsValid() or safe(lambda: int(bp.GetNumLocations()), 0) <= 0:
            if bp is not None and bp.IsValid():
                safe(lambda: self.target.BreakpointDelete(bp.GetID()))
            return False
        self.entry_bp = safe(lambda: int(bp.GetID()))
        started = safe(lambda: process.Continue())
        if started is not None and safe(lambda: started.Fail(), False):
            self.clear_entry_breakpoint()
            return False
        self.emit_running()
        self.wait_for_stop("entry")
        return True

    def request_interrupt(self):
        process = self.process
        if process is None or not process.IsValid():
            return
        state = safe(lambda: process.GetState(), lldb.eStateInvalid)
        if state in HALTED_STATES:
            return
        self.interrupt_requested = True
        try:
            process.SendAsyncInterrupt()
        except Exception:
            safe(lambda: process.Stop())

    def classified_reason(self, thread, requested):
        reason = safe(lambda: thread.GetStopReason(), lldb.eStopReasonInvalid)
        if self.interrupt_requested and reason in (
            lldb.eStopReasonInterrupt,
            lldb.eStopReasonSignal,
        ):
            return "pause"
        if requested == "entry":
            return "entry"
        if requested == "step":
            return "step"
        if reason == lldb.eStopReasonBreakpoint:
            return "breakpoint"
        if reason in (lldb.eStopReasonPlanComplete, lldb.eStopReasonTrace):
            return "step"
        if reason == lldb.eStopReasonInterrupt:
            return "pause"
        if reason == lldb.eStopReasonSignal:
            return "pause" if self.interrupt_requested else "signal"
        if reason == lldb.eStopReasonException:
            return "exception"
        if reason == lldb.eStopReasonExec:
            return "entry"
        return "other"

    def stopped_thread(self, process):
        thread = safe(lambda: process.GetSelectedThread())
        if thread is not None and thread.IsValid():
            reason = safe(lambda: thread.GetStopReason(), lldb.eStopReasonInvalid)
            if reason not in (lldb.eStopReasonNone, lldb.eStopReasonInvalid):
                return thread
        count = safe(lambda: int(process.GetNumThreads()), 0)
        for index in range(count):
            candidate = safe(lambda: process.GetThreadAtIndex(index))
            if candidate is not None and candidate.IsValid():
                reason = safe(lambda: candidate.GetStopReason(), lldb.eStopReasonInvalid)
                if reason not in (lldb.eStopReasonNone, lldb.eStopReasonInvalid):
                    return candidate
        return thread

    def report_payload(self, process, reason, thread, event):
        if thread is None or not thread.IsValid():
            return None
        frames = []
        frames_truncated = False
        count = safe(lambda: int(thread.GetNumFrames()), 0)
        for index in range(count):
            if index >= MAX_FRAMES:
                frames_truncated = True
                break
            frame = safe(lambda: thread.GetFrameAtIndex(index))
            if frame is None or not frame.IsValid():
                continue
            function = (
                safe(lambda: frame.GetDisplayFunctionName())
                or safe(lambda: frame.GetFunctionName())
                or "<unknown>"
            )
            entry = {"index": index, "function": clip(function)}
            line_entry = safe(lambda: frame.GetLineEntry())
            if line_entry is not None and line_entry.IsValid():
                file_spec = safe(lambda: line_entry.GetFileSpec())
                path = safe(lambda: file_spec.fullpath, "") if file_spec is not None else ""
                line = safe(lambda: int(line_entry.GetLine()), 0)
                if path and line > 0:
                    entry["file"] = path
                    entry["line"] = line
            frames.append(entry)
        locals_list = []
        locals_truncated = False
        frame0 = safe(lambda: thread.GetFrameAtIndex(0))
        if frame0 is not None and frame0.IsValid():
            for is_argument in (True, False):
                values = safe(
                    lambda: frame0.GetVariables(is_argument, not is_argument, False, False)
                )
                if values is None:
                    continue
                size = safe(lambda: int(values.GetSize()), 0)
                for index in range(size):
                    if len(locals_list) >= MAX_LOCALS:
                        locals_truncated = True
                        break
                    value = safe(lambda: values.GetValueAtIndex(index))
                    if value is None or not value.IsValid():
                        continue
                    name = safe(lambda: value.GetName(), "") or ""
                    if not name:
                        continue
                    locals_list.append(
                        {
                            "name": clip(name),
                            "type": clip(safe(lambda: value.GetTypeName(), "") or ""),
                            "value": clip(value_text(value)),
                            "argument": is_argument,
                        }
                    )
                if locals_truncated:
                    break
        payload = {
            "event": event,
            "reason": reason,
            "thread": {
                "id": safe(lambda: int(thread.GetIndexID()), 0),
                "name": clip(safe(lambda: thread.GetName(), "") or ""),
            },
            "frames": frames,
            "locals": locals_list,
            "frames_truncated": frames_truncated,
            "locals_truncated": locals_truncated,
        }
        if reason == "breakpoint":
            lldb_id = stop_reason_data(thread, 0)
            our_id = self.bp_lldb.get(lldb_id) if lldb_id is not None else None
            if our_id is not None:
                payload["breakpoint"] = our_id
        return payload

    def report_stop(self, process, reason):
        thread = self.stopped_thread(process)
        payload = self.report_payload(process, reason, thread, "stopped")
        if payload is None:
            emit({"event": "stopped", "reason": reason, "thread": {"id": 0, "name": ""}, "frames": [], "locals": [], "frames_truncated": False, "locals_truncated": False})
            return
        emit(payload)

    def report_crash(self, process):
        thread = self.stopped_thread(process)
        payload = self.report_payload(process, "signal", thread, "crashed")
        if payload is None:
            emit({"event": "crashed", "reason": "signal", "thread": {"id": 0, "name": ""}, "frames": [], "locals": [], "frames_truncated": False, "locals_truncated": False})
        else:
            emit(payload)
        self.done = True

    def report_exit(self, process, killed=False):
        code = safe(lambda: int(process.GetExitStatus()), -1)
        if code is not None and code < 0:
            code = None
        emit(
            {
                "event": "exited",
                "code": code,
                "success": code == 0,
                "killed": killed,
            }
        )
        self.done = True

    def launch(self, request):
        target = self.target
        if target is None or not target.IsValid():
            emit({"event": "error", "message": "LLDB target is not valid"})
            return
        args = [str(argument) for argument in request.get("args", [])]
        cwd = str(request.get("cwd", ""))
        stdout_path = str(request.get("stdout", ""))
        stderr_path = str(request.get("stderr", ""))
        stop_at_entry = bool(request.get("stop_at_entry", False))
        info = lldb.SBLaunchInfo(args)
        info.SetExecutableFile(target.GetExecutable(), True)
        if cwd:
            info.SetWorkingDirectory(cwd)
        if stdout_path:
            info.AddOpenFileAction(1, stdout_path, False, True)
        if stderr_path:
            info.AddOpenFileAction(2, stderr_path, False, True)
        safe(lambda: info.SetLaunchFlags(info.GetLaunchFlags() | lldb.eLaunchFlagStopAtEntry))
        error = lldb.SBError()
        process = safe(lambda: target.Launch(info, error))
        if error.Fail() or process is None or not process.IsValid():
            message = safe(lambda: error.GetCString(), "") or "cannot launch debuggee"
            emit({"event": "error", "message": clip(message, 400)})
            return
        self.process = process
        self.interrupt_requested = False
        emit({"event": "launched", "pid": safe(lambda: int(process.GetProcessID()), 0)})
        state = safe(lambda: process.GetState(), lldb.eStateInvalid)
        if stop_at_entry:
            if state == lldb.eStateStopped:
                if not self.continue_to_rust_main():
                    self.report_stop(process, "entry")
            else:
                self.emit_running()
                self.wait_for_stop("entry")
            return
        if state == lldb.eStateStopped:
            continued = process.Continue()
            if continued is not None and safe(lambda: continued.Fail(), False):
                message = safe(lambda: continued.GetCString(), "") or "cannot continue debuggee"
                emit({"event": "error", "message": clip(message, 400)})
                return
        self.emit_running()
        self.wait_for_stop(None)

    def resume(self, command):
        process = self.process
        if process is None or not process.IsValid():
            emit({"event": "error", "message": "debuggee is not running"})
            return
        state = safe(lambda: process.GetState(), lldb.eStateInvalid)
        if state in (lldb.eStateExited, lldb.eStateCrashed, lldb.eStateDetached, lldb.eStateInvalid):
            emit({"event": "error", "message": "debuggee has already exited"})
            return
        if state != lldb.eStateStopped:
            emit({"event": "error", "message": "debuggee is not stopped"})
            return
        if command == "continue":
            result = process.Continue()
            requested = None
        else:
            thread = safe(lambda: process.GetSelectedThread())
            if thread is None or not thread.IsValid():
                emit({"event": "error", "message": "no selected thread"})
                return
            if command == "step_over":
                result = thread.StepOver()
            elif command == "step_into":
                result = thread.StepInto()
            else:
                result = thread.StepOut()
            requested = "step"
        if result is not None and safe(lambda: result.Fail(), False):
            message = safe(lambda: result.GetCString(), "") or "cannot step debuggee"
            emit({"event": "error", "message": clip(message, 300)})
            return
        self.interrupt_requested = False
        self.emit_running()
        self.wait_for_stop(requested)

    def terminate(self):
        self.terminate_process()

    def terminate_process(self):
        self.killed = True
        process = self.process
        if process is not None and process.IsValid():
            state = safe(lambda: process.GetState(), lldb.eStateInvalid)
            if state not in (lldb.eStateExited, lldb.eStateCrashed, lldb.eStateDetached, lldb.eStateInvalid):
                safe(lambda: process.Kill())
                deadline = time.time() + 2.0
                while time.time() < deadline:
                    state = safe(lambda: process.GetState(), lldb.eStateInvalid)
                    if state in (lldb.eStateExited, lldb.eStateCrashed, lldb.eStateDetached, lldb.eStateInvalid):
                        break
                    time.sleep(0.01)
        emit({"event": "exited", "code": None, "success": False, "killed": True})
        self.process = None
        self.done = True

    def dispatch_running(self, request):
        command = request.get("cmd")
        if command == "pause":
            self.request_interrupt()
        elif command == "terminate":
            self.terminate_process()
        elif command == "set_breakpoint":
            self.set_breakpoint(request)
        elif command == "clear_breakpoints":
            self.clear_breakpoints()
        elif command in ("continue", "step_over", "step_into", "step_out"):
            # Already running; a second resume request is ignored.
            pass
        elif command == "quit":
            self.cleanup(kill=True)
            self.done = True

    def wait_for_stop(self, requested):
        process = self.process
        if process is None:
            return
        while True:
            state = safe(lambda: process.GetState(), lldb.eStateInvalid)
            if state in HALTED_STATES:
                break
            if self.done:
                return
            line = self.read_line(0.02)
            if line is None:
                self.cleanup(kill=True)
                self.done = True
                return
            if line:
                try:
                    self.dispatch_running(json.loads(line))
                except Exception:
                    pass
        if self.done:
            return
        if state == lldb.eStateStopped:
            thread = self.stopped_thread(process)
            reason = self.classified_reason(thread, requested)
            self.interrupt_requested = False
            self.report_stop(process, reason)
        elif state == lldb.eStateCrashed:
            self.report_crash(process)
        else:
            self.report_exit(process)
        if requested == "entry":
            self.clear_entry_breakpoint()


def main():
    try:
        Driver().run()
    except Exception as exc:
        emit({"event": "error", "message": clip("LLDB driver failed: " + str(exc), 400)})


if __name__ == "__main__":
    main()
