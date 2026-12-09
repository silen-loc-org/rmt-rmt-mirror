import kotlin.reflect.KProperty

class Upper(private var stored: String) {
    operator fun getValue(thisRef: Any?, property: KProperty<*>): String = stored.uppercase()
    operator fun setValue(thisRef: Any?, property: KProperty<*>, newValue: String) {
        stored = newValue
    }
}

class Counter {
    var hits = 0
    operator fun getValue(thisRef: Any?, property: KProperty<*>): Int = hits
    operator fun setValue(thisRef: Any?, property: KProperty<*>, newValue: Int) {
        hits = newValue
    }
}

class Plain {
    operator fun getValue(thisRef: Any?, property: KProperty<*>): Int = 1
}

class Holder(val a: Int) {
    var shout: String by Upper("first")
    val count: Int by Plain()
    val lz: String by lazy { "x" }
    var n: Int by Counter()
    fun f() = a + n
}

fun main() {
    val h = Holder(2)
    println(h.shout)
    h.shout = "second"
    println(h.shout)
    println(h.count)
    println(h.lz)
    h.n = 5
    println(h.n + h.f())
}
