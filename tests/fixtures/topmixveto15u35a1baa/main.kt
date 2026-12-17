import kotlin.properties.Delegates
import kotlin.reflect.KProperty

class D {
    operator fun getValue(thisRef: Any?, property: KProperty<*>): Int = 5
    operator fun setValue(thisRef: Any?, property: KProperty<*>, value: Int) {
        println("set $value")
    }
}

var topObs by Delegates.observable(1) { p, old, new -> println("obs $old $new") }

fun main() {
    val a by D()
    val m: Map<String, Int> = mapOf("n" to 4)
    val n by m
    var v by Delegates.vetoable(0) { p, old, new -> new >= 0 }
    val b by lazy { 7 }
    var c by D()
    c = 9
    v = 5
    topObs = 2
    println(a)
    println(n)
    println(v)
    println(b)
    println(c)
    println(topObs)
}
