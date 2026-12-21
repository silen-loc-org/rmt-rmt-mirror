import kotlin.reflect.KProperty

// A class member delegated to another property of the class (row 15r44a1a3a): kotlinc writes no `name$delegate`
// field, the constructor reads the property and pops it, and a `private static getName$delegate(C)` returns it.
class Mapped(val data: MutableMap<String, String>) {
    var label: String by data
    val tag: String by data
}

class Store {
    var v: Int = 0
    operator fun getValue(thisRef: Any?, property: KProperty<*>): Int = v
    operator fun setValue(thisRef: Any?, property: KProperty<*>, value: Int) {
        v = value
    }
}

class Holder(seed: Int) {
    val st = Store()
    var top: Int by st
    val mid = seed * 2
    init {
        println("init $mid")
    }
    val ro: Int by st
    var named: Int by st
}

class Priv {
    private val data: MutableMap<String, String> = mutableMapOf("label" to "a")
    private var label: String by data
    val shown: String
        get() = label
    private val st = Store()
    private var top: Int by st
    fun bump() {
        top = top + 2
    }
}

object Obj {
    val data: MutableMap<String, String> = mutableMapOf("label" to "a")
    var label: String by data
}

fun main() {
    val m = Mapped(mutableMapOf("label" to "a", "tag" to "t"))
    println(m.label)
    m.label = "b"
    println(m.label + m.tag)
    println(m.data)
    val h = Holder(4)
    h.top = 5
    println("${h.top} ${h.ro} ${h.mid} ${h.named}")
    println(Obj.label)
    Obj.label = "c"
    println(Obj.label)
    println(Obj.data)
    val pv = Priv()
    pv.bump()
    println(pv.shown)
}
