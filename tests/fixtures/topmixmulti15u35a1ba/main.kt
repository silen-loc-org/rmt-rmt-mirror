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
    val x by D()
    println(x)
}

var topB by Delegates.observable(2) { p, old, new -> println("b $old $new") }

fun main() {
    val a by D()
    val b by lazy { 7 }
    var c by D()
    c = 9
    topB = 4
    topA = 3
    helper()
    println(a)
    println(b)
    println(c)
    println(topA)
    println(topB)
}
