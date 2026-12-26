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
MAX_THREADS = 32
MAX_CHARS = 240
MAX_MEMORY = 64
WATCH_SIZES = (1, 2, 4, 8)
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


def is_pointer(value):
    name = safe(lambda: value.GetTypeName(), "") or ""
    return name.strip().endswith("*")


class Driver:
    def __init__(self):
        self.debugger = lldb.debugger
        self.target = lldb.target
        self.process = None
        self.inbuf = b""
        self.bp_ids = {}
        self.bp_lldb = {}
        self.bp_conditions = {}
        self.pending_condition_error = None
        self.entry_bp = None
        self.watchpoints = {}
        self.watch_lldb = {}
        self.selected_thread_id = None
        self.selected_frame = 0
        self.last_reason = "other"
        self.last_watch = None
        self.interrupt_requested = False
        self.in_running_dispatch = False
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

    def fail(self, message):
        """Report a command failure. While the process is running, failures
        are non-fatal notices so the session keeps running."""
        if self.in_running_dispatch:
            emit({"event": "notice", "message": clip(message, 400)})
        else:
            emit({"event": "error", "message": clip(message, 400)})

    def notice(self, message):
        emit({"event": "notice", "message": clip(message, 400)})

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
        elif command == "watch_add":
            self.add_watchpoint(request)
        elif command == "watch_remove":
            self.remove_watchpoint(request)
        elif command == "eval":
            self.evaluate(request)
        elif command == "memory":
            self.read_memory(request)
        elif command == "select":
            self.select(request)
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
            self.fail("unknown debugger command")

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
        condition = str(request.get("condition") or "").strip()
        if our_id in self.bp_ids:
            self.clear_breakpoint_id(our_id)
        bp = self.create_breakpoint(file, line)
        if bp is None or not bp.IsValid():
            self.fail("cannot create source breakpoint")
            return
        lldb_id = int(bp.GetID())
        self.bp_ids[our_id] = lldb_id
        self.bp_lldb[lldb_id] = our_id
        # Conditions are evaluated by the driver at stop time (see
        # `evaluate_breakpoint_condition`). Native LLDB conditions are not
        # used because this LLDB build mis-evaluates/deadlocks them once the
        # debugger is switched to async mode for pause support.
        if condition:
            self.bp_conditions[lldb_id] = condition
        else:
            self.bp_conditions.pop(lldb_id, None)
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
            self.bp_conditions.pop(lldb_id, None)
            safe(lambda: self.target.BreakpointDelete(lldb_id))

    def clear_breakpoints(self):
        for our_id in list(self.bp_ids):
            self.clear_breakpoint_id(our_id)
        emit({"event": "cleared"})

    # -- watchpoints, expressions, memory, selection -----------------------
    def stop_id(self, process):
        return safe(lambda: int(process.GetStopID()), None)

    def current_frame(self):
        process = self.process
        if process is None or not process.IsValid():
            return None, None
        thread = safe(lambda: process.GetSelectedThread())
        if thread is None or not thread.IsValid():
            return None, None
        count = safe(lambda: int(thread.GetNumFrames()), 0)
        index = min(max(self.selected_frame, 0), max(count - 1, 0))
        frame = safe(lambda: thread.GetFrameAtIndex(index))
        if frame is None or not frame.IsValid():
            frame = safe(lambda: thread.GetFrameAtIndex(0))
        return thread, frame

    def resolve_address(self, frame, target):
        target = target.strip()
        if not target:
            return None, "empty address expression"
        if target.lower().startswith("0x"):
            try:
                return int(target, 16), None
            except ValueError:
                return None, "invalid hex address"
        value = safe(lambda: frame.FindVariable(target)) if frame is not None else None
        if value is not None and value.IsValid():
            address = safe(lambda: int(value.GetLoadAddress()), 0) or 0
            if address <= 0:
                address = safe(lambda: int(value.GetAddress().GetLoadAddress(self.target)), 0) or 0
            if address > 0:
                return address, None
        if frame is not None:
            evaluated = safe(lambda: frame.EvaluateExpression(target))
            if evaluated is not None and evaluated.IsValid() and is_pointer(evaluated):
                address = safe(lambda: int(evaluated.GetValueAsUnsigned()), 0) or 0
                if address > 0:
                    return address, None
            addressed = safe(lambda: frame.EvaluateExpression("&(" + target + ")"))
            if addressed is not None and addressed.IsValid():
                address = safe(lambda: int(addressed.GetValueAsUnsigned()), 0) or 0
                if address > 0:
                    return address, None
        return None, "cannot resolve an address for " + target

    def add_watchpoint(self, request):
        our_id = int(request.get("id", 0))
        target = str(request.get("target", ""))
        size = int(request.get("size", 4))
        process = self.process
        if process is None or not process.IsValid():
            self.fail("debuggee is not running")
            return
        state = safe(lambda: process.GetState(), lldb.eStateInvalid)
        if state != lldb.eStateStopped:
            self.fail("stop the debuggee before adding a watchpoint")
            return
        if size not in WATCH_SIZES:
            self.fail("watchpoint size must be 1, 2, 4 or 8 bytes")
            return
        _, frame = self.current_frame()
        address, error = self.resolve_address(frame, target)
        if address is None:
            self.fail(error or "cannot resolve watchpoint address")
            return
        if our_id in self.watchpoints:
            self.delete_watchpoint(our_id)
        error = lldb.SBError()
        watch = safe(lambda: self.target.WatchAddress(address, size, False, True, error))
        if error.Fail() or watch is None or not watch.IsValid():
            message = safe(lambda: error.GetCString(), "") or "cannot set watchpoint"
            self.fail("watchpoint failed: " + message)
            return
        lldb_id = int(watch.GetID())
        self.watchpoints[our_id] = {
            "lldb_id": lldb_id,
            "address": address,
            "size": size,
            "target": target,
        }
        self.watch_lldb[lldb_id] = our_id
        emit({"event": "watchpoint", "id": our_id, "address": address, "size": size})

    def delete_watchpoint(self, our_id):
        watch = self.watchpoints.pop(our_id, None)
        if watch is None:
            return False
        self.watch_lldb.pop(watch["lldb_id"], None)
        return bool(safe(lambda: self.target.DeleteWatchpoint(watch["lldb_id"]), False))

    def remove_watchpoint(self, request):
        our_id = int(request.get("id", 0))
        if our_id not in self.watchpoints:
            self.fail("watchpoint not found")
            return
        if not self.delete_watchpoint(our_id):
            self.fail("cannot remove watchpoint")
            return
        emit({"event": "watchpoint_removed", "id": our_id})

    def watch_value(self, our_id):
        watch = self.watchpoints.get(our_id)
        process = self.process
        if watch is None or process is None or not process.IsValid():
            return None
        error = lldb.SBError()
        data = safe(lambda: process.ReadMemory(watch["address"], watch["size"], error))
        if error.Fail() or data is None:
            return None
        raw = bytes(data)[: watch["size"]]
        if not raw:
            return None
        value = int.from_bytes(raw, "little")
        return f"{value} (0x{value:x})"

    def evaluate(self, request):
        expression = str(request.get("expression", "")).strip()
        process = self.process
        if process is None or not process.IsValid():
            self.fail("debuggee is not running")
            return
        state = safe(lambda: process.GetState(), lldb.eStateInvalid)
        if state != lldb.eStateStopped:
            self.fail("stop the debuggee before evaluating expressions")
            return
        _, frame = self.current_frame()
        if frame is None or not frame.IsValid():
            self.fail("no selected frame for expression evaluation")
            return
        value = safe(lambda: frame.EvaluateExpression(expression))
        if value is None or not value.IsValid():
            self.fail("expression evaluation failed")
            return
        error = safe(lambda: value.GetError())
        error_text = ""
        if error is not None and safe(lambda: error.Fail(), False):
            error_text = safe(lambda: error.GetCString(), "") or ""
        raw = safe(lambda: value.GetValue(), None)
        summary = safe(lambda: value.GetSummary(), None)
        if error_text or (raw is None and summary is None):
            self.fail("expression failed: " + (error_text or "no value"))
            return
        emit(
            {
                "event": "evaluation",
                "expression": clip(expression),
                "type": clip(safe(lambda: value.GetTypeName(), "") or ""),
                "value": clip(value_text(value)),
            }
        )

    def read_memory(self, request):
        target = str(request.get("target", "")).strip()
        count = int(request.get("bytes", 16))
        count = max(1, min(count, MAX_MEMORY))
        process = self.process
        if process is None or not process.IsValid():
            self.fail("debuggee is not running")
            return
        state = safe(lambda: process.GetState(), lldb.eStateInvalid)
        if state != lldb.eStateStopped:
            self.fail("stop the debuggee before reading memory")
            return
        _, frame = self.current_frame()
        address, error = self.resolve_address(frame, target)
        if address is None:
            self.fail(error or "cannot resolve memory address")
            return
        memory_error = lldb.SBError()
        data = safe(lambda: process.ReadMemory(address, count, memory_error))
        if memory_error.Fail() or data is None:
            message = safe(lambda: memory_error.GetCString(), "") or "cannot read memory"
            self.fail("memory read failed: " + message)
            return
        raw = bytes(data)[:count]
        emit(
            {
                "event": "memory",
                "target": clip(target),
                "address": address,
                "bytes": list(raw),
            }
        )

    def select(self, request):
        process = self.process
        if process is None or not process.IsValid():
            self.fail("debuggee is not running")
            return
        state = safe(lambda: process.GetState(), lldb.eStateInvalid)
        if state != lldb.eStateStopped:
            self.fail("stop the debuggee before selecting a thread or frame")
            return
        thread_id = int(request.get("thread", 0))
        frame_index = int(request.get("frame", 0))
        selected = None
        for index in range(safe(lambda: int(process.GetNumThreads()), 0)):
            thread = safe(lambda: process.GetThreadAtIndex(index))
            if thread is not None and thread.IsValid() and safe(lambda: int(thread.GetIndexID()), -1) == thread_id:
                selected = thread
                break
        if selected is None:
            self.fail("thread not found")
            return
        frame_count = safe(lambda: int(selected.GetNumFrames()), 0)
        if frame_index < 0 or (frame_count > 0 and frame_index >= frame_count):
            self.fail("frame index out of range")
            return
        safe(lambda: process.SetSelectedThread(selected))
        if frame_count > 0:
            safe(lambda: selected.SetSelectedFrame(frame_index))
        self.selected_thread_id = thread_id
        self.selected_frame = frame_index
        self.report_selected()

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
        before = self.stop_id(process)
        started = safe(lambda: process.Continue())
        if started is not None and safe(lambda: started.Fail(), False):
            self.clear_entry_breakpoint()
            return False
        self.emit_running()
        self.wait_for_stop("entry", before)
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
        if reason == lldb.eStopReasonWatchpoint:
            return "watchpoint"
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

    def threads_payload(self, process):
        threads = []
        truncated = False
        count = safe(lambda: int(process.GetNumThreads()), 0)
        for index in range(count):
            if index >= MAX_THREADS:
                truncated = True
                break
            thread = safe(lambda: process.GetThreadAtIndex(index))
            if thread is None or not thread.IsValid():
                continue
            threads.append(
                {
                    "id": safe(lambda: int(thread.GetIndexID()), 0),
                    "name": clip(safe(lambda: thread.GetName(), "") or "", 80),
                }
            )
        return threads, truncated

    def evaluate_breakpoint_condition(self, thread):
        """Returns (keep_stopped, error). A false condition auto-continues."""
        lldb_id = stop_reason_data(thread, 0)
        condition = self.bp_conditions.get(lldb_id) if lldb_id is not None else None
        if not condition:
            return True, None
        frame = safe(lambda: thread.GetFrameAtIndex(0))
        if frame is None or not frame.IsValid():
            return True, "error evaluating breakpoint condition: no frame available"
        value = safe(lambda: frame.EvaluateExpression(condition))
        if value is None or not value.IsValid():
            return True, "error evaluating breakpoint condition: expression failed"
        error = safe(lambda: value.GetError())
        if error is not None and safe(lambda: error.Fail(), False):
            message = safe(lambda: error.GetCString(), "") or "expression failed"
            return True, "error evaluating breakpoint condition: " + clip(message, 240)
        raw = safe(lambda: value.GetValue(), None)
        summary = safe(lambda: value.GetSummary(), None)
        text = str(
            summary if summary not in (None, "") else (raw if raw is not None else "")
        ).strip().lower()
        if text in ("true", "1"):
            return True, None
        if text in ("false", "0"):
            return False, None
        return (
            True,
            "error evaluating breakpoint condition: expected a bool, got "
            + clip(text or "no value", 80),
        )

    def report_payload(self, process, reason, thread, event, watch=None):
        if thread is None or not thread.IsValid():
            return None
        threads, threads_truncated = self.threads_payload(process)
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
        frame_index = min(max(self.selected_frame, 0), max(count - 1, 0))
        selected_frame = safe(lambda: thread.GetFrameAtIndex(frame_index))
        if selected_frame is not None and selected_frame.IsValid():
            for is_argument in (True, False):
                values = safe(
                    lambda: selected_frame.GetVariables(is_argument, not is_argument, False, False)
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
            "threads": threads,
            "threads_truncated": threads_truncated,
            "selected_frame": frame_index,
            "frames": frames,
            "locals": locals_list,
            "frames_truncated": frames_truncated,
            "locals_truncated": locals_truncated,
        }
        if reason == "breakpoint" and event in ("stopped", "crashed"):
            lldb_id = stop_reason_data(thread, 0)
            our_id = self.bp_lldb.get(lldb_id) if lldb_id is not None else None
            if our_id is not None:
                payload["breakpoint"] = our_id
        if watch is not None:
            payload["watchpoint"] = watch[0]
            payload["watch_value"] = clip(watch[1] or "", 120)
        return payload

    def empty_payload(self, event, reason, thread):
        thread_payload = {
            "id": safe(lambda: int(thread.GetIndexID()), 0) if thread is not None and thread.IsValid() else 0,
            "name": clip(safe(lambda: thread.GetName(), "") or "") if thread is not None and thread.IsValid() else "",
        }
        return {
            "event": event,
            "reason": reason,
            "thread": thread_payload,
            "threads": [thread_payload],
            "threads_truncated": False,
            "selected_frame": 0,
            "frames": [],
            "locals": [],
            "frames_truncated": False,
            "locals_truncated": False,
        }

    def report_stop(self, process, reason):
        thread = self.stopped_thread(process)
        self.selected_thread_id = safe(lambda: int(thread.GetIndexID()), 0) if thread is not None and thread.IsValid() else 0
        self.selected_frame = 0
        self.last_reason = reason
        self.last_watch = None
        watch = None
        if reason == "watchpoint":
            lldb_id = stop_reason_data(thread, 0)
            our_id = self.watch_lldb.get(lldb_id) if lldb_id is not None else None
            if our_id is not None:
                watch = (our_id, self.watch_value(our_id) or "")
                self.last_watch = watch
        payload = self.report_payload(process, reason, thread, "stopped", watch)
        if payload is None:
            payload = self.empty_payload("stopped", reason, thread)
        if self.pending_condition_error:
            payload["condition_error"] = clip(self.pending_condition_error, 240)
            self.pending_condition_error = None
        emit(payload)

    def report_selected(self):
        process = self.process
        thread = safe(lambda: process.GetSelectedThread()) if process is not None and process.IsValid() else None
        payload = self.report_payload(process, self.last_reason, thread, "selected", self.last_watch)
        if payload is None:
            self.fail("no selected thread")
        else:
            emit(payload)

    def report_crash(self, process):
        thread = self.stopped_thread(process)
        self.selected_thread_id = safe(lambda: int(thread.GetIndexID()), 0) if thread is not None and thread.IsValid() else 0
        self.selected_frame = 0
        self.last_reason = "signal"
        self.last_watch = None
        self.pending_condition_error = None
        payload = self.report_payload(process, "signal", thread, "crashed")
        emit(payload if payload is not None else self.empty_payload("crashed", "signal", thread))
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
            self.fail("LLDB target is not valid")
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
            self.fail(message)
            return
        self.process = process
        self.interrupt_requested = False
        # Launch synchronously to the entry stop, then switch LLDB to async so
        # continue/step return immediately and stdin commands (pause, watchpoint
        # edits, terminate) are serviced while the debuggee is running.
        safe(lambda: self.debugger.SetAsync(True))
        before = self.stop_id(process)
        emit({"event": "launched", "pid": safe(lambda: int(process.GetProcessID()), 0)})
        state = safe(lambda: process.GetState(), lldb.eStateInvalid)
        if stop_at_entry:
            if state == lldb.eStateStopped:
                if not self.continue_to_rust_main():
                    self.report_stop(process, "entry")
            else:
                self.emit_running()
                self.wait_for_stop("entry", before)
            return
        if state == lldb.eStateStopped:
            continued = process.Continue()
            if continued is not None and safe(lambda: continued.Fail(), False):
                message = safe(lambda: continued.GetCString(), "") or "cannot continue debuggee"
                self.fail(message)
                return
        self.emit_running()
        self.wait_for_stop(None, before)

    def resume(self, command):
        process = self.process
        if process is None or not process.IsValid():
            self.fail("debuggee is not running")
            return
        state = safe(lambda: process.GetState(), lldb.eStateInvalid)
        if state in (lldb.eStateExited, lldb.eStateCrashed, lldb.eStateDetached, lldb.eStateInvalid):
            self.fail("debuggee has already exited")
            return
        if state != lldb.eStateStopped:
            self.fail("debuggee is not stopped")
            return
        before = self.stop_id(process)
        if command == "continue":
            result = process.Continue()
            requested = None
        else:
            thread = safe(lambda: process.GetSelectedThread())
            if thread is None or not thread.IsValid():
                self.fail("no selected thread")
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
            self.fail(message)
            return
        self.interrupt_requested = False
        self.emit_running()
        self.wait_for_stop(requested, before)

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
        self.in_running_dispatch = True
        try:
            if command == "pause":
                self.request_interrupt()
            elif command == "terminate":
                self.terminate_process()
            elif command == "set_breakpoint":
                self.set_breakpoint(request)
            elif command == "clear_breakpoints":
                self.clear_breakpoints()
            elif command == "watch_add":
                self.add_watchpoint(request)
            elif command == "watch_remove":
                self.remove_watchpoint(request)
            elif command == "eval":
                self.evaluate(request)
            elif command == "memory":
                self.read_memory(request)
            elif command == "select":
                self.select(request)
            elif command in ("continue", "step_over", "step_into", "step_out"):
                # Already running; a second resume request is ignored.
                pass
            elif command == "quit":
                self.cleanup(kill=True)
                self.done = True
            else:
                self.notice("unknown debugger command while running")
        finally:
            self.in_running_dispatch = False

    def wait_for_stop(self, requested, before_stop_id=None):
        process = self.process
        if process is None:
            return
        while True:
            while True:
                if self.done:
                    return
                state = safe(lambda: process.GetState(), lldb.eStateInvalid)
                if state in (
                    lldb.eStateExited,
                    lldb.eStateCrashed,
                    lldb.eStateDetached,
                    lldb.eStateInvalid,
                ):
                    break
                if state == lldb.eStateStopped:
                    current = self.stop_id(process)
                    if before_stop_id is None or current is None or current != before_stop_id:
                        break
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
            state = safe(lambda: process.GetState(), lldb.eStateInvalid)
            if state == lldb.eStateStopped:
                thread = self.stopped_thread(process)
                reason = self.classified_reason(thread, requested)
                self.interrupt_requested = False
                if reason == "breakpoint":
                    keep_going, condition_error = self.evaluate_breakpoint_condition(thread)
                    if not keep_going and condition_error is None:
                        before_stop_id = self.stop_id(process)
                        continued = safe(lambda: process.Continue())
                        if continued is not None and safe(lambda: continued.Fail(), False):
                            self.fail("cannot continue after a false breakpoint condition")
                            return
                        continue
                    self.pending_condition_error = condition_error
                self.report_stop(process, reason)
                break
            if state == lldb.eStateCrashed:
                self.report_crash(process)
            else:
                self.report_exit(process)
            break
        if requested == "entry":
            self.clear_entry_breakpoint()


def main():
    try:
        Driver().run()
    except Exception as exc:
        emit({"event": "error", "message": clip("LLDB driver failed: " + str(exc), 400)})


if __name__ == "__main__":
    main()
