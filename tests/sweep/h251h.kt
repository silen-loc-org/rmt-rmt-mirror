fun interface Listener<in T> {
    fun onEvent(event: T)
}

typealias Filter<T> = (T) -> Boolean

sealed class Event {
    data class Click(val x: Int, val y: Int) : Event()
    data class Key(val code: Char) : Event()
    data class Custom(val name: String, val payload: List<Int>) : Event()
}

class EventBus {
    private val listeners = mutableMapOf<String, MutableList<Pair<Filter<Event>?, Listener<Event>>>>()
    private var dispatched = 0

    fun subscribe(topic: String, filter: Filter<Event>? = null, listener: Listener<Event>): () -> Unit {
        val list = listeners.getOrPut(topic) { mutableListOf() }
        val entry = filter to listener
        list += entry
        return { list.remove(entry) }
    }

    fun publish(topic: String, event: Event): Int {
        val list = listeners[topic] ?: return 0
        var delivered = 0
        for ((filter, listener) in list.toList()) {
            if (filter == null || filter(event)) {
                listener.onEvent(event)
                delivered++
            }
        }
        dispatched += delivered
        return delivered
    }

    val total: Int get() = dispatched
}

class Recorder(private val name: String) {
    val seen = mutableListOf<String>()
    fun asListener(): Listener<Event> = Listener { e -> seen += "$name:${describe(e)}" }

    private fun describe(e: Event): String = when (e) {
        is Event.Click -> "click@${e.x},${e.y}"
        is Event.Key -> "key ${e.code}"
        is Event.Custom -> "custom ${e.name} sum=${e.payload.sum()}"
    }
}

fun counter(): () -> Int {
    var n = 0
    return { ++n }
}

fun main() {
    val bus = EventBus()
    val ui = Recorder("ui")
    val audit = Recorder("audit")
    val nextId = counter()

    val unsubUi = bus.subscribe("input", null, ui.asListener())
    bus.subscribe("input", { it is Event.Click && it.x > 10 }, audit.asListener())
    bus.subscribe("input", { it is Event.Key }) { e ->
        println("key handler #${nextId()}: $e")
    }
    val tally = IntArray(1)
    bus.subscribe("data") { tally[0] += (it as? Event.Custom)?.payload?.size ?: 0 }

    println("d1=" + bus.publish("input", Event.Click(5, 5)))
    println("d2=" + bus.publish("input", Event.Click(20, 1)))
    println("d3=" + bus.publish("input", Event.Key('q')))
    unsubUi()
    println("d4=" + bus.publish("input", Event.Key('w')))
    println("d5=" + bus.publish("missing", Event.Key('z')))
    println("d6=" + bus.publish("data", Event.Custom("batch", listOf(1, 2, 3))))
    println("d7=" + bus.publish("data", Event.Custom("empty", emptyList())))

    println("ui=${ui.seen}")
    println("audit=${audit.seen}")
    println("tally=${tally[0]} total=${bus.total}")

    val doubler: (Int) -> Int = { it * 2 }
    val plusOne: (Int) -> Int = { it + 1 }
    val pipeline = listOf(doubler, plusOne, doubler).fold({ x: Int -> x }) { acc, f -> { x -> f(acc(x)) } }
    println("pipeline(5)=${pipeline(5)}")

    val listeners = listOf<Listener<Int>>(
        Listener { println("got $it") },
        Listener { println("squared ${it * it}") },
    )
    listeners.forEach { it.onEvent(7) }
    val sumListener = object : Listener<Int> {
        var total = 0
        override fun onEvent(event: Int) {
            total += event
        }
    }
    listOf(1, 2, 3).forEach(sumListener::onEvent)
    println("sum=${sumListener.total}")
}
