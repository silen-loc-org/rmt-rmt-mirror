import kotlin.properties.Delegates
import kotlin.reflect.KProperty

class D {
    operator fun getValue(thisRef: Any?, property: KProperty<*>): Int = 5
    operator fun setValue(thisRef: Any?, property: KProperty<*>, value: Int) {
        println("set $value")
    }
}

var topA by Delegates.observable(1) { p, old, new -> println("a $old $new") }

fun helper() {
    val q by mapOf("z" to 1)
    val x by D()
    println(q)
    println(x)
}

var topB by Delegates.vetoable(2) { p, old, new -> new >= 0 }

fun main() {
    val m: Map<String, Int> = mapOf("n" to 4)
    val n by m
    var x by Delegates.observable(0) { p, old, new -> println("x $old $new") }
    var v by Delegates.vetoable(0) { p, old, new -> new >= 0 }
    val a by D()
    val b by lazy { 7 }
    var c by D()
    x = 2
    v = -1
    c = 9
    topA = 3
    topB = -4
    helper()
    println(n)
    println(x)
    println(v)
    println(a)
    println(b)
    println(c)
    println(topA)
    println(topB)
}
