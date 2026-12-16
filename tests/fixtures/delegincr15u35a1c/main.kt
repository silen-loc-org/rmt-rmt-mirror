class D {
    var stored = 0
    operator fun getValue(thisRef: Any?, p: kotlin.reflect.KProperty<*>): Int = stored
    operator fun setValue(thisRef: Any?, p: kotlin.reflect.KProperty<*>, v: Int) { stored = v + 1 }
}

fun main() {
    var x by D()
    x++
    ++x
    println(x++)
    println(x)
    val y = x++
    val z = ++x
    println(x--)
    println(--x)
    x--
    println(y + z)
    println(x)
}
