// An event bus: a fun interface listener, a Map of topic to listener lists, a generic Event class with
// variance, unsubscribe through an id, exceptions in handlers caught per listener, and sorted output.
fun interface Listener<in E> {
    fun onEvent(event: E): Boolean
}

open class Event(val topic: String, val payload: Any?) {
    override fun toString(): String = "Event($topic, $payload)"
}

class Subscription(val id: Int, val topic: String)

class BusError(val listenerId: Int, cause: Throwable) : RuntimeException("listener $listenerId failed: ${cause.message}")

class Bus {
    private class Entry(val id: Int, val listener: Listener<Event>)

    private val topics = sortedMapOf<String, MutableList<Entry>>()
    private var nextId = 1
    val delivered = mutableListOf<String>()
    var failures = 0

    fun subscribe(topic: String, listener: Listener<Event>): Subscription {
        val id = nextId++
        topics.getOrPut(topic) { mutableListOf() }.add(Entry(id, listener))
        return Subscription(id, topic)
    }

    fun unsubscribe(sub: Subscription): Boolean {
        val list = topics[sub.topic] ?: return false
        val removed = list.removeIf { it.id == sub.id }
        if (list.isEmpty()) topics.remove(sub.topic)
        return removed
    }

    fun publish(event: Event): Int {
        var accepted = 0
        val listeners = topics[event.topic]?.toList().orEmpty()
        for (entry in listeners) {
            try {
                if (entry.listener.onEvent(event)) accepted++
                delivered.add("${event.topic}#${entry.id}")
            } catch (e: Exception) {
                failures++
                val err = BusError(entry.id, e)
                delivered.add("error:${err.message}")
            }
        }
        return accepted
    }

    fun topicNames(): List<String> = topics.keys.toList()
}

fun main() {
    val bus = Bus()
    val seen = mutableListOf<String>()
    val logger = Listener<Event> { e ->
        seen.add(e.toString())
        true
    }
    val picky = Listener<Event> { e -> e.payload is Int && (e.payload as Int) > 3 }
    val broken = Listener<Event> { e ->
        val n = e.payload as String
        n.length > 0
    }
    val a = bus.subscribe("orders", logger)
    val b = bus.subscribe("orders", picky)
    bus.subscribe("alerts", broken)
    bus.subscribe("alerts", logger)
    println(bus.topicNames())
    println(bus.publish(Event("orders", 5)))
    println(bus.publish(Event("orders", 2)))
    println(bus.publish(Event("alerts", 9)))
    println(bus.publish(Event("alerts", "fire")))
    println(bus.publish(Event("none", 0)))
    println(bus.unsubscribe(b))
    println(bus.unsubscribe(b))
    println(bus.publish(Event("orders", 7)))
    println(bus.unsubscribe(a))
    println(bus.topicNames())
    println(seen.size)
    seen.forEach { println(it) }
    println(bus.delivered)
    println("failures=${bus.failures}")
    val wide: Listener<Any> = Listener { x -> x.toString().isNotEmpty() }
    val narrow: Listener<Event> = wide
    println(narrow.onEvent(Event("t", null)))
    println(Subscription(3, "x").topic + Subscription(4, "y").id)
}
