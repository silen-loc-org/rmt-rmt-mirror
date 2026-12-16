import kotlin.reflect.KProperty

class Step {
    var v = 0
    operator fun getValue(t: Any?, p: KProperty<*>): Int = v
    operator fun setValue(t: Any?, p: KProperty<*>, x: Int) {
        v = x + 1
    }
}

fun counts(s: Int) {
    var c by Step()
    c = s
    println(c)
    c = c + 2
    println(c)
}

fun total(s: Int): Int {
    val t by Step()
    return t + s
}

fun main() {
    counts(5)
    var n by Step()
    val before = n
    println(before)
    n = 7
    println(n)
    println(total(3))
}
