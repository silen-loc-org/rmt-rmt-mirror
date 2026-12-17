import kotlin.reflect.KProperty

class D {
    operator fun getValue(thisRef: Any?, property: KProperty<*>): Int = 5
    operator fun setValue(thisRef: Any?, property: KProperty<*>, value: Int) {
        println("set ${property.name} $value")
    }
}

class Holder(val seed: Int) {
    operator fun getValue(thisRef: Any?, property: KProperty<*>): String = "h${property.name}"
}

fun main() {
    val a by D()
    val b by lazy { 7 }
    var c by D()
    val e by lazy { "s" }
    val f by Holder(1)
    c = 9
    println(a)
    println(b)
    println(c)
    println(e)
    println(f)
    val g by lazy { listOf(a, b) }
    println(g)
}
