// A thermostat: Delegates.observable and vetoable properties, a class delegating a property to a
// lazily computed value, an enum with a when over it, and a log kept in a LinkedHashMap.
import kotlin.properties.Delegates
import kotlin.reflect.KProperty

enum class Mode(val symbol: Char) {
    HEAT('H'),
    COOL('C'),
    OFF('-') {
        override fun allowed(temp: Int): Boolean = true
    };

    open fun allowed(temp: Int): Boolean = when (this) {
        HEAT -> temp < 30
        COOL -> temp > 10
        OFF -> true
    }
}

class Trace<T>(private var value: T) {
    operator fun getValue(owner: Any?, property: KProperty<*>): T {
        println("read ${property.name}")
        return value
    }

    operator fun setValue(owner: Any?, property: KProperty<*>, v: T) {
        println("write ${property.name}: $value -> $v")
        value = v
    }
}

class Thermostat(initial: Int) {
    val changes = LinkedHashMap<String, Int>()

    var target: Int by Delegates.vetoable(initial) { prop, old, new ->
        val ok = new in 5..35
        if (!ok) println("veto ${prop.name} $old -> $new")
        ok
    }

    var mode: Mode by Delegates.observable(Mode.OFF) { _, old, new ->
        changes["mode:${old.symbol}->${new.symbol}"] = (changes["mode:${old.symbol}->${new.symbol}"] ?: 0) + 1
    }

    private var reading: Int = initial
    var label: String by Trace("idle")

    val summary: String by lazy {
        println("computing summary")
        "target=$target mode=${mode.symbol}"
    }

    fun retarget(t: Int) {
        target = t
        label = if (t > reading) "warming" else "cooling"
    }

    fun tick(): String {
        reading += if (mode.allowed(reading)) 1 else -1
        return "reading=$reading ok=${mode.allowed(reading)}"
    }
}

fun main() {
    val t = Thermostat(20)
    println(t.target)
    t.retarget(25)
    println(t.target)
    t.retarget(99)
    println(t.target)
    t.retarget(3)
    println(t.target)
    println(t.summary)
    println(t.summary)
    t.mode = Mode.HEAT
    t.mode = Mode.HEAT
    t.mode = Mode.COOL
    t.mode = Mode.OFF
    println(t.changes)
    repeat(3) { println(t.tick()) }
    t.mode = Mode.COOL
    println(t.label)
    println(t.label)
    t.label = "manual"
    println(Mode.values().map { it.allowed(40) })
    println(Mode.HEAT.allowed(40) to Mode.COOL.allowed(40))
    println(Mode.valueOf("COOL").symbol)
    println(t.changes.keys.sorted())
}
