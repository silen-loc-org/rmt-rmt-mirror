// Event bus: a generic listener interface with a contravariant parameter, a typed subscription map, and a lambda registry.
fun interface Listener<in E> {
    fun on(event: E)
}

data class Click(val x: Int, val y: Int)
data class Key(val code: Char)

class Bus {
    private val subs = LinkedHashMap<String, MutableList<Listener<Any>>>()
    private val sent = ArrayList<String>()

    fun <E : Any> subscribe(topic: String, listener: Listener<E>) {
        @Suppress("UNCHECKED_CAST")
        subs.getOrPut(topic) { mutableListOf() }.add(listener as Listener<Any>)
    }

    fun publish(topic: String, event: Any): Int {
        val list = subs[topic] ?: return 0
        sent += "$topic:${event::class.simpleName}"
        list.forEach { it.on(event) }
        return list.size
    }

    fun sent(): List<String> = sent
}

class Counter {
    var count = 0
        private set

    val listener: Listener<Any> = Listener { count++ }
}

fun main() {
    val bus = Bus()
    val clicks = mutableListOf<Click>()
    val counter = Counter()
    val printer = Listener<Key> { println("key ${it.code}") }

    bus.subscribe("ui", Listener<Click> { clicks += it })
    bus.subscribe("ui", counter.listener)
    bus.subscribe("keys", printer)
    bus.subscribe("keys", counter.listener)

    println(bus.publish("ui", Click(3, 4)))
    println(bus.publish("ui", Click(-1, 0)))
    println(bus.publish("keys", Key('q')))
    println(bus.publish("none", Key('z')))
    println(bus.publish("keys", "text"))
    println(clicks)
    println("counter=${counter.count}")
    println(bus.sent())

    val any: Listener<Any> = Listener { println("any: $it") }
    val specific: Listener<String> = any
    specific.on("hello")
    bus.subscribe("misc", any)
    bus.publish("misc", 42)
    bus.publish("misc", listOf(1, 2))

    val handlers = listOf<Listener<Click>>(
        Listener { println("h1 ${it.x}") },
        Listener { println("h2 ${it.y}") },
    )
    val c = Click(7, 8)
    handlers.forEach { it.on(c) }
    val total = handlers.size + clicks.size
    println("total=$total")
    println(clicks.map { it.x + it.y }.sum())
    println(clicks.maxByOrNull { it.x }?.let { "max x at ${it.x}" })
    println(Click(1, 2) == Click(1, 2))
    println(Key('a').code.code)
    println(bus.publish("ui", Key('w')))
}
