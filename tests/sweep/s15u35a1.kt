class Store {
    var stored = 0
    operator fun getValue(thisRef: Any?, p: kotlin.reflect.KProperty<*>): Int = stored
    operator fun setValue(thisRef: Any?, p: kotlin.reflect.KProperty<*>, v: Int) {
        stored = v * 2
    }
}

class Name {
    var text = "a"
    operator fun getValue(thisRef: Any?, p: kotlin.reflect.KProperty<*>): String = text
    operator fun setValue(thisRef: Any?, p: kotlin.reflect.KProperty<*>, v: String) {
        text = v + "!"
    }
}

fun main() {
    var n by Store()
    n = 4
    println(n)
    n -= 3
    println(n)
    var s by Name()
    s = "x"
    println(s)
    val t by Name()
    println(t)
    var m by Store()
    m = n + 1
    println(m)
}
