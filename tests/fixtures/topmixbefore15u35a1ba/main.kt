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
    var c by D()
    c = 9
    topObs = 3
    println(a)
    println(c)
    println(topObs)
}
