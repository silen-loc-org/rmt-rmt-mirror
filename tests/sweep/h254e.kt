import kotlin.reflect.KProperty

class Observed<T>(private var value: T, private val onChange: (String, T, T) -> Unit) {
    operator fun getValue(thisRef: Any?, property: KProperty<*>): T = value

    operator fun setValue(thisRef: Any?, property: KProperty<*>, newValue: T) {
        val old = value
        value = newValue
        if (old != newValue) onChange(property.name, old, newValue)
    }
}

class Bounded(private val lo: Int, private val hi: Int, private var v: Int) {
    operator fun getValue(thisRef: Any, prop: KProperty<*>): Int = v

    operator fun setValue(thisRef: Any, prop: KProperty<*>, value: Int) {
        v = value.coerceIn(lo, hi)
    }
}

class Registry {
    val entries = LinkedHashMap<String, Any?>()

    inner class Slot<T>(private val default: T) {
        operator fun provideDelegate(thisRef: Registry, prop: KProperty<*>): Slot<T> {
            entries[prop.name] = default
            return this
        }

        operator fun getValue(thisRef: Registry, prop: KProperty<*>): T {
            @Suppress("UNCHECKED_CAST")
            return (entries[prop.name] ?: default) as T
        }

        operator fun setValue(thisRef: Registry, prop: KProperty<*>, value: T) {
            entries[prop.name] = value
        }
    }

    fun <T> slot(default: T) = Slot(default)

    var size by slot(0)
    var label by slot("none")
}

class Thermostat {
    val changes = mutableListOf<String>()
    var target: Int by Observed(20) { name, old, new -> changes += "$name $old->$new" }
    var mode: String by Observed("eco") { n, o, nw -> changes += "$n:$o>$nw" }
    var level: Int by Bounded(0, 10, 5)
}

class Scaler(val factor: Int) {
    operator fun invoke(x: Int): Int = x * factor
    operator fun invoke(x: Int, y: Int): Int = invoke(x + y)
}

class Lazyish<T>(private val make: () -> T) {
    private var cell: T? = null
    private var makes = 0
    operator fun getValue(thisRef: Any?, prop: KProperty<*>): T {
        val c = cell
        if (c != null) return c
        makes++
        val fresh = make()
        cell = fresh
        return fresh
    }
    fun makes(): Int = makes
}

class Config {
    val lazyName: String by Lazyish { "cfg-" + (1 + 2) }
    val another: List<Int> by Lazyish { (1..3).map { it * it } }
}

fun main() {
    val t = Thermostat()
    t.target = 21
    t.target = 21
    t.mode = "boost"
    t.mode = "eco"
    t.level = 14
    println(t.level)
    t.level = -3
    println(t.level)
    println(t.changes)

    val r = Registry()
    r.size = 4
    r.label = "box"
    println(r.size + 1)
    println(r.label.uppercase())
    println(r.entries)

    val s = Scaler(3)
    println(s(2) + s(1, 2))
    val scalers = listOf(Scaler(2), Scaler(-1), s)
    println(scalers.map { it(5) })
    println(scalers.sumOf { it(1, 1) })

    val c = Config()
    println(c.lazyName)
    println(c.lazyName.length)
    println(c.another)
    println(c.another.sum())

    val counter = object {
        var hits = 0
        val get: () -> Int = { hits++ }
    }
    counter.get()
    counter.get()
    println("hits=${counter.hits}")
}
