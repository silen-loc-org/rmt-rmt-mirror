// Row 15u37i3a: a lambda of an inline call whose body value is discarded (`Unit` lambda, `remove` result) ends
// its expansion with one `nop` less than a lambda whose body is `Unit`.
inline fun g(e: Any?, crossinline l: (Any) -> Unit) {
    if (e != null) l(e)
}

fun m7(e: Any?, set: MutableSet<Any>) {
    g(e) { set.remove(it) }
}

fun m8(e: Any?) {
    g(e) { println(it) }
}

fun main() {
    m7("x", mutableSetOf())
    m8("y")
}
