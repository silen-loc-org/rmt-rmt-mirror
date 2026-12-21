import kotlin.properties.Delegates

typealias Listener = (String, Int) -> Unit

interface EventSource {
    fun subscribe(listener: Listener)
    fun publish(name: String, value: Int)
}

class Bus : EventSource {
    private val listeners = mutableListOf<Listener>()
    var published = 0
        private set

    override fun subscribe(listener: Listener) {
        listeners += listener
    }

    override fun publish(name: String, value: Int) {
        published++
        for (l in listeners) l(name, value)
    }
}

class Thermostat(private val bus: Bus) {
    var target: Int by Delegates.observable(20) { prop, old, new ->
        println("${prop.name}: $old -> $new")
        bus.publish("target", new)
    }

    var current: Int = 18
        set(value) {
            field = value
            if (value > target) bus.publish("overheat", value - target)
        }
}

class Stats {
    var max = Int.MIN_VALUE
    var min = Int.MAX_VALUE
    var count = 0

    fun record(v: Int) {
        count++
        if (v > max) max = v
        if (v < min) min = v
    }
}

fun main() {
    val bus = Bus()
    val stats = Stats()
    val seen = mutableListOf<String>()
    bus.subscribe { name, value -> seen.add("$name=$value") }
    bus.subscribe { _, value -> stats.record(value) }
    val alarms = mutableListOf<Int>()
    bus.subscribe { name, value -> if (name == "overheat") alarms += value }

    val t = Thermostat(bus)
    t.target = 22
    t.target = 22
    t.current = 21
    t.current = 25
    t.target = 19
    t.current = 30

    println(seen)
    println("count=${stats.count} min=${stats.min} max=${stats.max}")
    println("alarms=$alarms published=${bus.published}")
    println("target=${t.target} current=${t.current}")

    var counter = 0
    val tick: () -> Unit = { counter++ }
    repeat(4) { tick() }
    println("ticks=$counter")
}
