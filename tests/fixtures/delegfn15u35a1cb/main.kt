import kotlin.reflect.KProperty

class Step {
    var v = 0
    operator fun getValue(t: Any?, p: KProperty<*>): Int = v
    operator fun setValue(t: Any?, p: KProperty<*>, x: Int) { v = x }
}

fun counts(s: Int) {
    var c by Step()
    c = s
    println(c)
}

fun main() {
    var n by Step()
    val before = n
    println(before)
}
