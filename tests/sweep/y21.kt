// Delegated properties: a custom delegate, Delegates.observable and vetoable, and a map delegate.
import kotlin.properties.Delegates
import kotlin.reflect.KProperty

class Trimmed {
    private var raw: String = ""
    var value: String
        get() = raw
        set(v) {
            raw = v.trim()
        }
}

class Upper(private var stored: String) {
    operator fun getValue(thisRef: Any?, property: KProperty<*>): String = stored.uppercase()
    operator fun setValue(thisRef: Any?, property: KProperty<*>, newValue: String) {
        println("set ${property.name} to $newValue")
        stored = newValue
    }
}

class Settings(map: Map<String, Any?>) {
    val theme: String by map
    val volume: Int by map
}

class Thermostat {
    var target: Int by Delegates.observable(20) { prop, old, new ->
        println("${prop.name}: $old -> $new")
    }
    var limit: Int by Delegates.vetoable(50) { _, _, new -> new <= 90 }
}

class Holder {
    var shout: String by Upper("first")
}

fun main() {
    val t = Trimmed()
    t.value = "   spaced out   "
    println("[${t.value}]")
    val h = Holder()
    println(h.shout)
    h.shout = "second"
    println(h.shout)
    val s = Settings(mapOf("theme" to "dark", "volume" to 7))
    println("${s.theme} ${s.volume + 1}")
    val th = Thermostat()
    th.target = 22
    th.target = 22
    th.target = 25
    println(th.target)
    th.limit = 80
    th.limit = 120
    println(th.limit)
    val counts = mutableMapOf<String, Int>()
    val byKey: MutableMap<String, Int> by lazy { counts }
    byKey["x"] = 1
    println(counts)
}
