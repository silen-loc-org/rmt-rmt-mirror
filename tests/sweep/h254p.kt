class Bus<E : Any> {
    private val handlers = ArrayList<(E) -> Boolean>()

    operator fun plusAssign(h: (E) -> Boolean) {
        handlers += h
    }

    operator fun minusAssign(h: (E) -> Boolean) {
        handlers.remove(h)
    }

    fun publish(e: E): Int {
        var handled = 0
        for (h in handlers.toList()) if (h(e)) handled++
        return handled
    }

    fun size(): Int = handlers.size
}

sealed interface Event {
    val ts: Int
}

data class Click(override val ts: Int, val x: Int, val y: Int) : Event
data class Key(override val ts: Int, val code: Char) : Event
data class Tick(override val ts: Int) : Event

fun wire(bus: Bus<Event>): () -> String {
    var clicks = 0
    val keys = StringBuilder()
    val firstTs = arrayOfNulls<Int>(1)
    bus += { e ->
        if (firstTs[0] == null) firstTs[0] = e.ts
        when (e) {
            is Click -> {
                clicks++
                e.x > 10
            }
            is Key -> {
                keys.append(e.code)
                true
            }
            is Tick -> false
        }
    }
    val tickCounter = object {
        var n = 0
    }
    val evenTicks: (Event) -> Boolean = { e ->
        if (e is Tick) {
            tickCounter.n++
            tickCounter.n % 2 == 0
        } else {
            false
        }
    }
    bus += evenTicks
    val drag: (Event) -> Boolean = { e -> (e as? Click)?.let { c -> c.y > 5 } ?: false }
    bus += drag
    return { "clicks=$clicks keys=$keys first=${firstTs[0]} ticks=${tickCounter.n}" }
}

fun main() {
    val bus = Bus<Event>()
    val report = wire(bus)
    val events = listOf(
        Click(1, 5, 2),
        Key(2, 'h'),
        Click(3, 20, 9),
        Tick(4),
        Key(5, 'i'),
        Tick(6),
        Click(7, 12, 1),
    )
    val handled = events.map { bus.publish(it) }
    println(handled)
    println(report())
    println("handlers=${bus.size()}")

    var extra = 0
    val counter: (Event) -> Boolean = { extra++; true }
    bus += counter
    println(bus.publish(Tick(8)))
    bus -= counter
    println(bus.publish(Tick(9)))
    println("extra=$extra size=${bus.size()}")

    val ints = Bus<Int>()
    val seen = mutableListOf<String>()
    ints += { n ->
        seen += "a$n"
        n > 2
    }
    ints += { n ->
        seen += "b$n"
        n % 2 == 0
    }
    val res = (1..4).map { ints.publish(it) }
    println(res)
    println(seen.joinToString(" "))
    println(report())
}
