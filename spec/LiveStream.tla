----------------------------- MODULE LiveStream -----------------------------
(***************************************************************************)
(* The live stream of PROTOCOL.md section 7 (gotoes-meta, branch           *)
(* ccr-db1906cb-kak5qg, a61a75a), with founder decisions 78, 80, 82 and    *)
(* 83. spec/README.md quotes the text this module models and says what it  *)
(* leaves out.                                                             *)
(*                                                                         *)
(* One store, one server and one client. The store takes sequences 1, 2,  *)
(* ... in order; each is held by an append until the append commits it or *)
(* rolls back, in any order, and a rolled-back sequence becomes a gap      *)
(* marker. The server's stream reads only up to the contiguous watermark   *)
(* (docs/design/event-storage.md, "Stream ordering invariant"). The client *)
(* holds at most one connection at a time; the server serves that one.     *)
(* Each event has a schema type; the client's query selects the events     *)
(* whose type is in Selected, after a start that its start selector and    *)
(* the store resolve.                                                      *)
(*                                                                         *)
(* Variables whose names begin with "g" are ghost variables: they record   *)
(* what the properties need and are not part of the protocol. A start     *)
(* frame carries the ghost field "after", the sequence the server's        *)
(* stream starts after, which the wire does not carry when the id is       *)
(* empty. A frame carries the ghost field "bad" when a broken server sent  *)
(* it against a rule of section 7.                                         *)
(***************************************************************************)
EXTENDS Integers, Sequences, FiniteSets, TLC

CONSTANTS
    MaxEvents,   \* the store appends at most this many events
    Types,       \* the schema types an appended event may have
    Selected,    \* the schema types the query's filter selects
    LatestType,  \* the schema type a from_latest_schema_type start names
    Modes,       \* the start selectors the query may use; see Resolve
    SinceSeq,    \* the since_sequence of a "since" start
    FromSeq,     \* the first sequence a "time" start selects
    ToSeqs,      \* the to_sequence values the query may use; 0 is none
    MaxDrops,    \* interruptions (drop, quiet, 5xx, no response) allowed
    MaxWait,     \* the index of the longest wait between attempts
    Faults,      \* the rules a broken server may break; see FaultKinds
    MaxFaults    \* how many frames a broken server may break them with

ASSUME /\ MaxEvents \in Nat
       /\ Selected \subseteq Types /\ LatestType \in Types
       /\ Modes \subseteq {"first", "since", "now", "time", "latest"}
       /\ SinceSeq \in Nat /\ FromSeq \in Nat /\ FromSeq > 0
       /\ ToSeqs \subseteq Nat
       /\ MaxDrops \in Nat /\ MaxWait \in Nat /\ MaxFaults \in Nat

\* What a broken server may do. "skip_event" is the one fault no rule of
\* section 7 lets a client see; spec/README.md records it.
FaultKinds == {"second_start", "event_first", "wrong_start_id",
               "repeat_event", "skip_event"}
ASSUME Faults \subseteq FaultKinds

\* No id: the empty id: line of a start frame, and no Last-Event-ID.
None == -1

VARIABLES
    log,        \* the store's rows: log[s] is [t |-> schema type, st |-> "pending",
                \* "committed" or "gap"] for sequence s
    storeOpen,  \* whether the store is open
    phase,      \* the server: "running", "draining" (shutting down), "stopped"
    mode,       \* the query's start selector, fixed at Init
    toSeq,      \* the query's to_sequence, 0 for none, fixed at Init
    sphase,     \* the server's side of the connection: "none", "resolving"
                \* (200 sent, start not yet resolved), "streaming", "done",
                \* "store_closed" (ended with gotoes.error store_closed)
    spos,       \* the last sequence the server's stream has passed
    slei,       \* the Last-Event-ID of the request the server is serving
    shb,        \* heartbeats sent on this connection (at most one, a bound)
    slast,      \* the last event sequence sent on this connection, or None
    net,        \* the frames written to the connection and not yet read
    closed,     \* whether the server has closed the connection
    cstate,     \* the client: "connecting", "open", "waiting", "ended", "stopped"
    req,        \* the Last-Event-ID of the client's latest request, or None
    lastId,     \* the last id received, from a start frame or an event frame
    cstarted,   \* whether the open connection has sent its start frame
    wait,       \* the index of the next wait between attempts: 0 is 100 ms
    yielded,    \* the sequences of the events the client has yielded
    cerr,       \* why the client stopped: "none", "malformed", "error",
                \* "store_closed", "refused"
    gStartWm,   \* the contiguous watermark when the server resolved the
                \* first start the client accepted (until it accepts one,
                \* the latest start resolved), or None
    gAfter,     \* where the first start frame the client accepted said the
                \* stream starts after, or None
    gDrops,     \* interruptions so far
    gFaults,    \* broken frames sent so far
    gDisrupted, \* a shutdown began, the server sent gotoes.error, or a
                \* request was refused: the stream need not complete
    gBad,       \* the client accepted a frame a broken server sent
    gEndSeen,   \* the client read gotoes.stream_end
    gMustStop   \* why the client must stop, or "none": "error" or
                \* "store_closed" (it read gotoes.error), "malformed" (it read
                \* a frame Malformed judges malformed), "refused" (a request
                \* was refused); the first such cause

storeVars == <<log, storeOpen, phase>>
cfgVars   == <<mode, toSeq>>
srvVars   == <<sphase, spos, slei, shb, slast>>
netVars   == <<net, closed>>
cliVars   == <<cstate, req, lastId, cstarted, wait, yielded, cerr>>
ghostVars == <<gAfter, gStartWm, gDrops, gFaults, gDisrupted, gBad, gEndSeen, gMustStop>>
vars == <<storeVars, cfgVars, srvVars, netVars, cliVars, ghostVars>>

-----------------------------------------------------------------------------
(* Frames. Every frame has the same fields, so that TLC compares them.    *)

Frame(k, id, after, kind, bad) ==
    [k |-> k, id |-> id, after |-> after, kind |-> kind, bad |-> bad]
StartFrame(id, after, bad) == Frame("start", id, after, "", bad)
EventFrame(s, bad)         == Frame("event", s, None, "", bad)
EndFrame                   == Frame("end", None, None, "", FALSE)
ErrorFrame(kind)           == Frame("error", None, None, kind, FALSE)
Heartbeat                  == Frame("hb", None, None, "", FALSE)

-----------------------------------------------------------------------------
(* Selection.                                                              *)

Min(a, b) == IF a < b THEN a ELSE b

\* Whether the query's filter selects the event at sequence s.
Sel(s) == log[s].st = "committed" /\ log[s].t \in Selected

\* The contiguous watermark: the highest W such that no sequence from 1 to W
\* is still held by an append that has not committed or rolled back.
Wm == CHOOSE w \in 0..Len(log) :
         /\ \A i \in 1..w : log[i].st # "pending"
         /\ (w = Len(log) \/ log[w + 1].st = "pending")

\* The latest committed sequence at or below the watermark whose type is t,
\* or 0.
LatestOf(t) ==
    LET hits == {s \in 1..Wm : log[s].st = "committed" /\ log[s].t = t}
    IN  IF hits = {} THEN 0 ELSE CHOOSE s \in hits : \A r \in hits : r <= s

\* Where the server's stream starts for a request whose Last-Event-ID is
\* lei: the sequence it starts after, and the id of its start frame.
\* Section 7, "Resuming": a Last-Event-ID replaces every start selector.
\* "first" is a query with no start selector (id: 0); "since" is
\* since_sequence; "now" is from_now, which starts after the contiguous
\* watermark when the stream opens ("Start positions"); "time" is from_time (and from_interval
\* resolved once), which starts before the first sequence and selects the
\* events from FromSeq on, with an empty id (decision 78); "latest" is
\* from_latest_schema_type, which starts at the latest event of LatestType,
\* with an empty id (decision 78).
Resolve(lei) ==
    IF lei # None THEN [after |-> lei, id |-> lei]
    ELSE CASE mode = "first"  -> [after |-> 0, id |-> 0]
           [] mode = "since"  -> [after |-> SinceSeq, id |-> SinceSeq]
           [] mode = "now"    -> [after |-> Wm, id |-> Wm]
           [] mode = "time"   -> [after |-> FromSeq - 1, id |-> None]
           [] mode = "latest" ->
                [after |-> IF LatestOf(LatestType) = 0 THEN 0
                           ELSE LatestOf(LatestType) - 1,
                 id |-> None]

\* The highest sequence the stream may deliver now.
Limit == IF toSeq = 0 THEN Wm ELSE Min(Wm, toSeq)

\* The sequences after a that the query selects, up to Limit, in order.
Expected(a) == SelectSeq([i \in 1..(Limit - a) |-> a + i], Sel)

IsPrefix(s, t) == Len(s) <= Len(t) /\ SubSeq(t, 1, Len(s)) = s

-----------------------------------------------------------------------------
Init ==
    /\ log = <<>> /\ storeOpen = TRUE /\ phase = "running"
    /\ mode \in Modes /\ toSeq \in ToSeqs
    /\ sphase = "none" /\ spos = 0 /\ slei = None /\ shb = 0 /\ slast = None
    /\ net = <<>> /\ closed = FALSE
    /\ cstate = "connecting" /\ req = None /\ lastId = None
    /\ cstarted = FALSE /\ wait = 0 /\ yielded = <<>> /\ cerr = "none"
    /\ gAfter = None /\ gStartWm = None /\ gDrops = 0 /\ gFaults = 0 /\ gDisrupted = FALSE
    /\ gBad = FALSE /\ gEndSeen = FALSE /\ gMustStop = "none"

-----------------------------------------------------------------------------
(* The store.                                                              *)

\* An append takes the next sequence, which it holds until it commits or
\* rolls back.
StoreAppend ==
    /\ storeOpen /\ Len(log) < MaxEvents
    /\ \E t \in Types : log' = Append(log, [t |-> t, st |-> "pending"])
    /\ UNCHANGED <<storeOpen, phase, cfgVars, srvVars, netVars, cliVars, ghostVars>>

\* An append commits its sequence, in any order with the others.
StoreCommit ==
    /\ storeOpen
    /\ \E i \in 1..Len(log) :
          /\ log[i].st = "pending"
          /\ log' = [log EXCEPT ![i].st = "committed"]
    /\ UNCHANGED <<storeOpen, phase, cfgVars, srvVars, netVars, cliVars, ghostVars>>

\* An append rolls back and leaves its sequence unused, which a reader fills
\* with a gap marker ("Stream ordering invariant", details 2 and 3): a row
\* that counts for contiguity and is never delivered.
StoreRollBack ==
    /\ storeOpen
    /\ \E i \in 1..Len(log) :
          /\ log[i].st = "pending"
          /\ log' = [log EXCEPT ![i].st = "gap"]
    /\ UNCHANGED <<storeOpen, phase, cfgVars, srvVars, netVars, cliVars, ghostVars>>

-----------------------------------------------------------------------------
(* The server: answering a request.                                        *)

\* 200 and the stream's headers. The store's start is resolved later.
Accept ==
    /\ cstate = "connecting" /\ phase = "running"
    /\ cstate' = "open" /\ cstarted' = FALSE
    /\ sphase' = "resolving" /\ slei' = req /\ spos' = 0 /\ shb' = 0
    /\ slast' = None
    /\ net' = <<>> /\ closed' = FALSE
    /\ UNCHANGED <<storeVars, cfgVars, req, lastId, wait, yielded, cerr, ghostVars>>

\* Section 7: "A stream that arrives at a server that is shutting down may
\* be answered 200 and closed the same way, before any frame."
AcceptWhileDraining ==
    /\ cstate = "connecting" /\ phase = "draining"
    /\ cstate' = "open" /\ cstarted' = FALSE
    /\ sphase' = "done" /\ slei' = req /\ spos' = 0 /\ shb' = 0 /\ slast' = None
    /\ net' = <<>> /\ closed' = TRUE
    /\ UNCHANGED <<storeVars, cfgVars, req, lastId, wait, yielded, cerr, ghostVars>>

\* A 5xx, or no response (server down, network): the client tries again.
\* After the server has stopped there is never a response; that loop
\* changes nothing but the wait, so it needs no bound.
NoStream ==
    /\ cstate = "connecting"
    /\ \/ phase # "stopped" /\ gDrops < MaxDrops /\ gDrops' = gDrops + 1
       \/ phase = "stopped" /\ UNCHANGED gDrops
    /\ cstate' = "waiting"
    /\ UNCHANGED <<storeVars, cfgVars, srvVars, netVars, req, lastId, cstarted,
                   wait, yielded, cerr, gAfter, gStartWm, gFaults, gDisrupted, gBad,
                   gEndSeen, gMustStop>>

\* An error response that is not 5xx (a revoked grant, for example): the
\* client gives up with that error.
Refuse ==
    /\ cstate = "connecting" /\ phase = "running"
    /\ cstate' = "stopped" /\ cerr' = "refused" /\ gDisrupted' = TRUE
    /\ gMustStop' = IF gMustStop = "none" THEN "refused" ELSE gMustStop
    /\ UNCHANGED <<storeVars, cfgVars, srvVars, netVars, req, lastId, cstarted,
                   wait, yielded, gAfter, gStartWm, gDrops, gFaults, gBad, gEndSeen>>

-----------------------------------------------------------------------------
(* The server: the frames of one connection.                               *)

Serving == sphase \in {"resolving", "streaming"}

\* The start frame, once the store has resolved where the stream starts.
StartStream ==
    /\ sphase = "resolving" /\ storeOpen
    /\ LET r == Resolve(slei)
       IN  /\ net' = Append(net, StartFrame(r.id, r.after, FALSE))
           /\ spos' = r.after
    /\ sphase' = "streaming"
    \* Until the client accepts a start frame, the latest start resolved is
    \* the one it will accept first: earlier connections' frames are gone.
    /\ gStartWm' = IF gAfter = None THEN Wm ELSE gStartWm
    /\ UNCHANGED <<storeVars, cfgVars, slei, shb, slast, closed, cliVars,
                   gAfter, gDrops, gFaults, gDisrupted, gBad, gEndSeen, gMustStop>>

\* The next sequence: an event frame when the query selects its event.
SendNext ==
    /\ sphase = "streaming" /\ storeOpen
    /\ spos < Wm /\ (toSeq = 0 \/ spos < toSeq)
    /\ LET s == spos + 1
       IN  /\ spos' = s
           /\ IF Sel(s) THEN net' = Append(net, EventFrame(s, FALSE)) /\ slast' = s
                        ELSE UNCHANGED <<net, slast>>
    /\ UNCHANGED <<storeVars, cfgVars, sphase, slei, shb, closed, cliVars, ghostVars>>

\* to_sequence reached: gotoes.stream_end, then the server closes.
SendEnd ==
    /\ sphase = "streaming" /\ toSeq # 0 /\ spos >= toSeq
    /\ net' = Append(net, EndFrame) /\ closed' = TRUE /\ sphase' = "done"
    /\ UNCHANGED <<storeVars, cfgVars, spos, slei, shb, slast, cliVars, ghostVars>>

\* A heartbeat comment, before or after the start frame.
SendHeartbeat ==
    /\ Serving /\ shb < 1
    /\ net' = Append(net, Heartbeat) /\ shb' = 1
    /\ UNCHANGED <<storeVars, cfgVars, sphase, spos, slei, slast, closed, cliVars, ghostVars>>

\* The store's stream returned an error after the 200, before or after the
\* start frame: gotoes.error, then the server closes.
SendError ==
    /\ Serving /\ storeOpen
    /\ net' = Append(net, ErrorFrame("other")) /\ closed' = TRUE
    /\ sphase' = "done" /\ gDisrupted' = TRUE
    /\ UNCHANGED <<storeVars, cfgVars, spos, slei, shb, slast, cliVars,
                   gAfter, gStartWm, gDrops, gFaults, gBad, gEndSeen, gMustStop>>

\* A stream whose store is closed under it ends with gotoes.error
\* store_closed. Under the shutdown order of section 7 this never happens.
SendStoreClosed ==
    /\ Serving /\ ~storeOpen
    /\ net' = Append(net, ErrorFrame("store_closed")) /\ closed' = TRUE
    /\ sphase' = "store_closed"
    /\ UNCHANGED <<storeVars, cfgVars, spos, slei, shb, slast, cliVars, ghostVars>>

\* The server closes the connection with no final frame: a write that did
\* not complete within the write timeout (the frames not yet written are
\* lost), or the maximum connection duration.
Drop ==
    /\ Serving /\ gDrops < MaxDrops
    /\ \E n \in 0..Len(net) : net' = SubSeq(net, 1, n)
    /\ closed' = TRUE /\ sphase' = "done" /\ gDrops' = gDrops + 1
    /\ UNCHANGED <<storeVars, cfgVars, spos, slei, shb, slast, cliVars,
                   gAfter, gStartWm, gFaults, gDisrupted, gBad, gEndSeen, gMustStop>>

-----------------------------------------------------------------------------
(* Shutdown (decision 82): the server closes each stream's connection     *)
(* with no final frame, then closes its store.                             *)

BeginShutdown ==
    /\ phase = "running"
    /\ phase' = "draining" /\ gDisrupted' = TRUE
    /\ UNCHANGED <<log, storeOpen, cfgVars, srvVars, netVars, cliVars,
                   gAfter, gStartWm, gDrops, gFaults, gBad, gEndSeen, gMustStop>>

EndStream ==
    /\ phase = "draining" /\ Serving
    /\ closed' = TRUE /\ sphase' = "done"
    /\ UNCHANGED <<storeVars, cfgVars, spos, slei, shb, slast, net, cliVars, ghostVars>>

CloseStore ==
    /\ phase = "draining" /\ ~Serving
    /\ storeOpen' = FALSE /\ phase' = "stopped"
    /\ UNCHANGED <<log, cfgVars, srvVars, netVars, cliVars, ghostVars>>

-----------------------------------------------------------------------------
(* A broken server: frames against the rules of section 7.                 *)

MayBreak(f) == f \in Faults /\ gFaults < MaxFaults

\* A second start frame on one connection.
SecondStart ==
    /\ MayBreak("second_start") /\ sphase = "streaming"
    /\ net' = Append(net, StartFrame(spos, spos, TRUE))
    /\ gFaults' = gFaults + 1
    /\ UNCHANGED <<storeVars, cfgVars, srvVars, closed, cliVars,
                   gAfter, gStartWm, gDrops, gDisrupted, gBad, gEndSeen, gMustStop>>

\* An event frame before the connection's start frame.
EventFirst ==
    /\ MayBreak("event_first") /\ sphase = "resolving"
    /\ \E s \in 1..Wm : Sel(s) /\ net' = Append(net, EventFrame(s, TRUE))
    /\ gFaults' = gFaults + 1
    /\ UNCHANGED <<storeVars, cfgVars, srvVars, closed, cliVars,
                   gAfter, gStartWm, gDrops, gDisrupted, gBad, gEndSeen, gMustStop>>

\* A resumed stream whose start frame names another sequence than the
\* Last-Event-ID sent, and which streams from there.
WrongStartId ==
    /\ MayBreak("wrong_start_id") /\ sphase = "resolving" /\ slei # None
    /\ \E i \in (0..Wm) \ {slei} :
          /\ net' = Append(net, StartFrame(i, i, TRUE))
          /\ spos' = i
    /\ sphase' = "streaming" /\ gFaults' = gFaults + 1
    /\ UNCHANGED <<storeVars, cfgVars, slei, shb, slast, closed, cliVars,
                   gAfter, gStartWm, gDrops, gDisrupted, gBad, gEndSeen, gMustStop>>

\* The last event frame of this connection sent again.
RepeatEvent ==
    /\ MayBreak("repeat_event") /\ sphase = "streaming" /\ slast # None
    /\ net' = Append(net, EventFrame(slast, TRUE))
    /\ gFaults' = gFaults + 1
    /\ UNCHANGED <<storeVars, cfgVars, srvVars, closed, cliVars,
                   gAfter, gStartWm, gDrops, gDisrupted, gBad, gEndSeen, gMustStop>>

\* A selected event passed over with no frame. Nothing on the wire shows
\* it, so no rule of section 7 can catch it (spec/README.md).
SkipEvent ==
    /\ MayBreak("skip_event") /\ sphase = "streaming" /\ storeOpen
    /\ spos < Wm /\ (toSeq = 0 \/ spos < toSeq) /\ Sel(spos + 1)
    /\ spos' = spos + 1 /\ gFaults' = gFaults + 1
    /\ UNCHANGED <<storeVars, cfgVars, sphase, slei, shb, slast, netVars, cliVars,
                   gAfter, gStartWm, gDrops, gDisrupted, gBad, gEndSeen, gMustStop>>

BrokenServer == SecondStart \/ EventFirst \/ WrongStartId \/ RepeatEvent \/ SkipEvent

-----------------------------------------------------------------------------
(* The client (section 7, "Client", and decisions 78, 80 and 83).          *)

\* Stops at error e: a malformed response, or gotoes.error. It does not
\* reconnect.
StopAt(e) ==
    /\ cstate' = "stopped" /\ cerr' = e
    /\ UNCHANGED <<req, lastId, cstarted, wait, yielded, gAfter, gStartWm, gBad>>

\* A start frame. A second one on a connection is malformed (decision 80);
\* so is one whose id is not the last id received, when there is one: the
\* Last-Event-ID sent. After a request with no Last-Event-ID any start frame
\* is accepted. It is not yielded, sets the last id (None for an empty id),
\* and resets the wait to the first.
OnStart(f) ==
    IF cstarted \/ (lastId # None /\ f.id # lastId)
    THEN StopAt("malformed")
    ELSE /\ cstarted' = TRUE /\ lastId' = f.id /\ wait' = 0
         /\ gAfter' = IF gAfter = None THEN f.after ELSE gAfter
         /\ gBad' = (gBad \/ f.bad)
         /\ UNCHANGED <<cstate, req, yielded, cerr, gStartWm>>

\* An event frame. One before the connection's start frame is malformed
\* (decision 83), as is one whose id is not above the last id received
\* (frames come "in strictly increasing sequence order").
OnEvent(f) ==
    IF ~cstarted \/ (lastId # None /\ f.id <= lastId)
    THEN StopAt("malformed")
    ELSE /\ yielded' = Append(yielded, f.id) /\ lastId' = f.id
         /\ gBad' = (gBad \/ f.bad)
         /\ UNCHANGED <<cstate, req, cstarted, wait, cerr, gAfter, gStartWm>>

\* A heartbeat is read and changes nothing.
OnHeartbeat == UNCHANGED <<cliVars, gAfter, gStartWm, gBad, gEndSeen>>

\* gotoes.stream_end: the client ends the stream.
OnEnd ==
    /\ cstate' = "ended" /\ gEndSeen' = TRUE
    /\ UNCHANGED <<req, lastId, cstarted, wait, yielded, cerr, gAfter, gStartWm, gBad>>

\* gotoes.error: the client returns that error and does not reconnect.
OnError(f) ==
    /\ StopAt(IF f.kind = "store_closed" THEN "store_closed" ELSE "error")
    /\ UNCHANGED gEndSeen

\* Whether frame f is malformed, read now: an event frame before the
\* connection's start frame (decision 83), a second start frame, or a start
\* frame whose id is not the last id received (decision 80), which section
\* 7 lists; and an event frame whose id is not above the last id received,
\* which the Rust client refuses and section 7 does not list
\* (spec/README.md, "Findings", 2). Written apart from OnStart and OnEvent,
\* for the ghost gMustStop.
Malformed(f) ==
    \/ f.k = "start" /\ (cstarted \/ (lastId # None /\ f.id # lastId))
    \/ f.k = "event" /\ (~cstarted \/ (lastId # None /\ f.id <= lastId))

Receive ==
    /\ cstate = "open" /\ net # <<>>
    /\ LET f == Head(net)
       IN  /\ net' = Tail(net)
           /\ CASE f.k = "hb"    -> OnHeartbeat
                [] f.k = "start" -> OnStart(f) /\ UNCHANGED gEndSeen
                [] f.k = "event" -> OnEvent(f) /\ UNCHANGED gEndSeen
                [] f.k = "end"   -> OnEnd
                [] f.k = "error" -> OnError(f)
           /\ gMustStop' =
                 CASE gMustStop # "none"                     -> gMustStop
                   [] f.k = "error" /\ f.kind = "store_closed" -> "store_closed"
                   [] f.k = "error"                           -> "error"
                   [] Malformed(f)                            -> "malformed"
                   [] OTHER                                   -> "none"
    /\ UNCHANGED <<storeVars, cfgVars, srvVars, closed, gDrops, gFaults, gDisrupted>>

\* The connection closed with no final frame: reconnect after a wait.
OnClosed ==
    /\ cstate = "open" /\ net = <<>> /\ closed
    /\ cstate' = "waiting" /\ cstarted' = FALSE
    /\ UNCHANGED <<storeVars, cfgVars, srvVars, netVars, req, lastId, wait,
                   yielded, cerr, ghostVars>>

\* No frame for three heartbeat intervals: the client treats the
\* connection as closed. The model lets it do so at any time, within the
\* bound on interruptions; the server's side ends with it.
GiveUpQuiet ==
    /\ cstate = "open" /\ gDrops < MaxDrops
    /\ cstate' = "waiting" /\ cstarted' = FALSE /\ gDrops' = gDrops + 1
    /\ net' = <<>> /\ closed' = TRUE
    /\ sphase' = IF Serving THEN "done" ELSE sphase
    /\ UNCHANGED <<storeVars, cfgVars, spos, slei, shb, slast, req, lastId,
                   wait, yielded, cerr, gAfter, gStartWm, gFaults, gDisrupted, gBad,
                   gEndSeen, gMustStop>>

\* After the wait, a new request with the last id received as
\* Last-Event-ID (none when there is none); the next wait doubles, to at
\* most the longest.
Reconnect ==
    /\ cstate = "waiting"
    /\ cstate' = "connecting" /\ req' = lastId /\ wait' = Min(wait + 1, MaxWait)
    /\ UNCHANGED <<storeVars, cfgVars, srvVars, netVars, lastId, cstarted,
                   yielded, cerr, ghostVars>>

-----------------------------------------------------------------------------
Next ==
    \/ StoreAppend \/ StoreCommit \/ StoreRollBack
    \/ Accept \/ AcceptWhileDraining \/ NoStream \/ Refuse
    \/ StartStream \/ SendNext \/ SendEnd \/ SendHeartbeat \/ SendError
    \/ SendStoreClosed \/ Drop
    \/ BeginShutdown \/ EndStream \/ CloseStore
    \/ BrokenServer
    \/ Receive \/ OnClosed \/ GiveUpQuiet \/ Reconnect

\* Fairness: the store keeps appending up to its bound and committing what
\* it holds (a rollback is never forced), the server keeps
\* serving, and the client keeps reading and reconnecting. Interruptions,
\* errors, refusals, shutdown and broken frames are never forced.
Fairness ==
    /\ WF_vars(StoreAppend) /\ WF_vars(StoreCommit) /\ WF_vars(Accept) /\ WF_vars(StartStream)
    /\ WF_vars(SendNext) /\ WF_vars(SendEnd) /\ WF_vars(Receive)
    /\ WF_vars(OnClosed) /\ WF_vars(Reconnect)

Spec == Init /\ [][Next]_vars /\ Fairness

-----------------------------------------------------------------------------
(* Properties.                                                             *)

TypeOK ==
    /\ log \in Seq([t : Types, st : {"pending", "committed", "gap"}])
    /\ Len(log) <= MaxEvents
    /\ cstate \in {"connecting", "open", "waiting", "ended", "stopped"}
    /\ sphase \in {"none", "resolving", "streaming", "done", "store_closed"}
    /\ phase \in {"running", "draining", "stopped"}
    /\ wait \in 0..MaxWait
    /\ cerr \in {"none", "malformed", "error", "store_closed", "refused"}

\* The client yields the events its start selects, each once, in sequence
\* order, with no gap, and no other event: what it has yielded is a prefix
\* of the selected events after the start its first start frame reported.
YieldsSelected ==
    IF gAfter = None THEN yielded = <<>> ELSE IsPrefix(yielded, Expected(gAfter))

\* A stream that ended at gotoes.stream_end yielded every event up to
\* to_sequence that its start selects.
EndedComplete ==
    cstate = "ended" => gAfter # None /\ yielded = Expected(gAfter)

\* After gotoes.stream_end the client has ended.
EndEnds == gEndSeen => cstate = "ended"

\* After gotoes.error, a malformed frame or a refusal, the client has
\* stopped, and recorded that cause as its error. gMustStop is set apart
\* from the client's own handling, so a client that reconnects, records no
\* error, or records another error is refused too.
ErrorStops == gMustStop # "none" => cstate = "stopped" /\ cerr = gMustStop

\* The client yields only committed events its filter selects, read from
\* the store apart from Sel.
YieldsCommitted ==
    \A i \in 1..Len(yielded) :
        /\ yielded[i] \in 1..Len(log)
        /\ log[yielded[i]].st = "committed"
        /\ log[yielded[i]].t \in Selected

\* A frame a broken server sent is never accepted: the client stops at a
\* malformed response instead.
NoBadAccepted == ~gBad

\* A from_now stream starts where no lower sequence can still commit: every
\* event appended after it opened is above its start, so it misses none
\* ("Start positions": "Streaming must never have a gap").
NowStartsAtWatermark ==
    (mode = "now" /\ gAfter # None) =>
        \A i \in 1..Min(gAfter, Len(log)) : log[i].st # "pending"

\* No stream ends with gotoes.error store_closed because of the shutdown:
\* the server never sends it (in the model only a shutdown closes the store).
NoStoreClosed == sphase # "store_closed"

\* A client with an error (a refusal, gotoes.error, a malformed response) has
\* stopped: it does not reconnect.
StoppedAtError == cerr # "none" => cstate = "stopped"

\* The first start the client accepted is the one its selector names
\* (section 6, and "Start positions"), written here apart from Resolve:
\* no selector starts before sequence 1; since_sequence after it; from_now
\* after the contiguous watermark when the stream opened; from_time before
\* the first event it selects; from_latest_schema_type at the latest event of
\* the type at or below that watermark, or from the beginning when none.
StartIsSelector ==
    gAfter # None =>
        LET latest == {i \in 1..gStartWm :
                         log[i].st = "committed" /\ log[i].t = LatestType}
        IN  CASE mode = "first"  -> gAfter = 0
              [] mode = "since"  -> gAfter = SinceSeq
              [] mode = "now"    -> gAfter = gStartWm
              [] mode = "time"   -> gAfter + 1 = FromSeq
              [] mode = "latest" ->
                   IF latest = {} THEN gAfter = 0
                   ELSE /\ gAfter + 1 \in latest
                        /\ \A i \in latest : i <= gAfter + 1

\* Once ended or stopped, the client yields nothing more and does not
\* reconnect.
FinalIsFinal ==
    [][(cstate \in {"ended", "stopped"}) =>
         (cstate' = cstate /\ yielded' = yielded /\ req' = req)]_vars

\* The wait between attempts: each reconnect waits and doubles the next wait,
\* to at most the longest; a start frame, with or without a sequence, resets
\* it to the first; nothing else changes it.
WaitRule ==
    [][IF cstate = "waiting" /\ cstate' = "connecting"
       THEN wait' = Min(wait + 1, MaxWait)
       ELSE IF cstate = "open" /\ cstate' = "open" /\ ~cstarted /\ cstarted'
            THEN wait' = 0
            ELSE wait' = wait]_vars

\* A client waiting to reconnect reconnects.
WaitingReconnects == cstate = "waiting" ~> cstate # "waiting"

\* With fairness, a client whose server keeps serving yields every event
\* the store appends that its start selects (up to to_sequence, where it
\* ends), unless the stream was disrupted or the server broke a rule.
Complete ==
    IF toSeq = 0
    THEN /\ Len(log) = MaxEvents /\ Wm = MaxEvents
         /\ gAfter # None /\ yielded = Expected(gAfter)
    ELSE cstate = "ended"

Liveness == <>(gDisrupted \/ gFaults > 0 \/ Complete)

=============================================================================
