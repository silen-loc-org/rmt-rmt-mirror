// Row 15u41e1: writes to user-delegated and observable `var`s of another class, from `main`: `=`, `+=`, `++`,
// an `Int` literal for a `Long` property. A safe-call store (`acc?.limit = 3`) is row 15u41e3, refused.
import kotlin.properties.Delegates
import kotlin.reflect.KProperty

class Bounded(var v: Int) {
    operator fun getValue(thisRef: Any?, p: KProperty<*>): Int = v
    operator fun setValue(thisRef: Any?, p: KProperty<*>, x: Int) {
        println("set ${p.name} $x")
        v = x
    }
}

class Gauge {
    var level: Int by Bounded(10)
    var mark: Long by Delegates.observable(1L) { _, o, n -> println("mark $o -> $n") }
    var name: String by Delegates.observable("a") { _, o, n -> println("name $o -> $n") }
}

fun main() {
    val g = Gauge()
    g.level = 20
    g.level += 3
    g.level++
    println(g.level)
    g.mark = 1000
    g.mark += 5
    g.mark++
    println(g.mark)
    g.name = "b"
    g.name += "c"
    println(g.name)
    g.level = 3
    println(g.level)
    println(g.mark)
    println("done")
}
