class D {
    var stored = 0
    operator fun getValue(thisRef: Any?, p: kotlin.reflect.KProperty<*>): Int = stored
    operator fun setValue(thisRef: Any?, p: kotlin.reflect.KProperty<*>, v: Int) { stored = v + 1 }
}

class R {
    operator fun getValue(thisRef: Any?, p: kotlin.reflect.KProperty<*>): String = "r"
}

fun main() {
    val a by R()
    var b by D()
    b = 3
    println(a)
    var c by D()
    c = b
    println(c)
}
