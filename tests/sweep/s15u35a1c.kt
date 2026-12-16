class Step {
    var stored = 10
    operator fun getValue(thisRef: Any?, p: kotlin.reflect.KProperty<*>): Int = stored
    operator fun setValue(thisRef: Any?, p: kotlin.reflect.KProperty<*>, v: Int) {
        stored = v * 2
    }
}

fun main() {
    var n by Step()
    n++
    println(n)
    val before = n++
    println(before)
    println(++n)
    n--
    println(n)
    val back = --n
    println(back + n)
    println(n--)
    println(n)
}
