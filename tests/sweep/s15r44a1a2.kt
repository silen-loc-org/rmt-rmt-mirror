// Row 15r44a1a2: `Delegates.observable` and `vetoable` as class properties, mixed with a user delegate and
// `lazy`; a lambda that reads `this`, one that ignores its parameters, and a `String` value.
import kotlin.properties.Delegates
import kotlin.reflect.KProperty

class Counter {
    private var raw = 0
    operator fun getValue(thisRef: Any?, property: KProperty<*>): Int = raw
    operator fun setValue(thisRef: Any?, property: KProperty<*>, newValue: Int) {
        raw = newValue * 2
    }
}

class Gauge(start: Int) {
    var reading: Int by Delegates.observable(start) { prop, old, new ->
        println("${prop.name}: $old -> $new (of ${this.limit})")
    }
    var limit: Int = 100
    var clamp: Int by Delegates.vetoable(50) { _, _, new -> new <= limit }
    var label: String by Delegates.observable("idle") { _, old, new ->
        println("label $old -> $new")
    }
    var doubled: Int by Counter()
    val fixed: Int by lazy { 7 }
    fun total(): Int = reading + clamp + doubled + fixed + label.length
}

fun main() {
    val g = Gauge(10)
    g.reading = 12
    g.reading = 12
    g.clamp = 80
    g.clamp = 120
    g.label = "busy"
    g.doubled = 4
    println(g.total())
    println("${g.reading} ${g.clamp} ${g.label} ${g.doubled} ${g.fixed}")
}
