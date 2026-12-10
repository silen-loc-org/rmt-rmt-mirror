// A connection state machine: an enum with a property and a method, sealed events as data objects and
// data classes, when expressions with a null result, listeners as lambdas, and labelled loops.
enum class State(val open: Boolean) {
    CLOSED(false), LISTEN(false), SYN_SENT(false), ESTABLISHED(true), CLOSE_WAIT(true), DONE(false);

    fun canSend(): Boolean = open && this != CLOSE_WAIT
}

sealed interface Event {
    data object Open : Event
    data class Ack(val seq: Int) : Event
    data class Data(val bytes: Int) : Event
    data object Close : Event
}

class Machine(val name: String) {
    private val listeners = mutableListOf<(State, State) -> Unit>()
    var state: State = State.CLOSED
        private set
    var sent = 0
        private set
    var received = 0
        private set

    fun onChange(f: (State, State) -> Unit) {
        listeners.add(f)
    }

    fun handle(e: Event): Boolean {
        val before = state
        val next: State? = when (before) {
            State.CLOSED -> if (e is Event.Open) State.SYN_SENT else null
            State.SYN_SENT -> when (e) {
                is Event.Ack -> if (e.seq == 1) State.ESTABLISHED else null
                else -> null
            }
            State.ESTABLISHED -> when (e) {
                is Event.Data -> {
                    received += e.bytes
                    null
                }
                is Event.Close -> State.CLOSE_WAIT
                else -> null
            }
            State.CLOSE_WAIT -> if (e is Event.Ack) State.DONE else null
            else -> null
        }
        if (next == null) return false
        state = next
        for (l in listeners) l(before, next)
        return true
    }

    fun send(bytes: Int): String =
        if (state.canSend()) {
            sent += bytes
            "sent $bytes"
        } else {
            "refused in ${state.name}"
        }
}

fun main() {
    val log = mutableListOf<String>()
    val m = Machine("alpha")
    m.onChange { a, b -> log.add("${a.name}->${b.name}") }
    val script = listOf(
        listOf(Event.Data(4), Event.Open, Event.Ack(2), Event.Ack(1), Event.Data(10), Event.Data(5)),
        listOf(Event.Close, Event.Ack(9), Event.Ack(3)),
        listOf(Event.Open, Event.Ack(1)),
    )
    outer@ for ((round, events) in script.withIndex()) {
        for (e in events) {
            val ok = m.handle(e)
            println("round $round ${e::class.simpleName} ok=$ok state=${m.state}")
            if (m.state == State.DONE) break@outer
        }
    }
    println(m.send(3))
    println(log)
    println("received=${m.received} sent=${m.sent}")

    val beta = Machine("beta")
    val hits = IntArray(State.entries.size)
    beta.onChange { _, b -> hits[b.ordinal]++ }
    listOf(Event.Open, Event.Ack(1), Event.Close, Event.Ack(4)).forEach { beta.handle(it) }
    println(hits.toList())
    println(State.entries.filter { it.open }.map { it.name })
    println(State.valueOf("LISTEN").canSend())
    val counts = State.entries.groupingBy { if (it.open) "open" else "shut" }.eachCount()
    println(counts)
    val events: List<Event> = listOf(Event.Open, Event.Ack(7), Event.Data(2), Event.Close)
    for (e in events) {
        val label = when (e) {
            Event.Open -> "open!"
            is Event.Ack -> "ack ${e.seq}"
            is Event.Data -> "data ${e.bytes}"
            Event.Close -> "close!"
        }
        println(label)
    }
    println(Event.Ack(7) == Event.Ack(7))
}
