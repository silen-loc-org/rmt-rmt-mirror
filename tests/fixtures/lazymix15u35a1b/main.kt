import kotlin.reflect.KProperty

class D {
    operator fun getValue(thisRef: Any?, property: KProperty<*>): Int = 5
    operator fun setValue(thisRef: Any?, property: KProperty<*>, value: Int) {
        println("set $value")
    }
}

fun main() {
    val a by D()
    val b by lazy { 7 }
    var c by D()
    val e by lazy { "s" }
    c = 9
    println(a)
    println(b)
    println(c)
    println(e)
}
