inline fun twice(f: () -> Unit) {
    f()
    f()
}

inline fun around(f: () -> Unit) {
    println("before")
    f()
    println("after")
}

fun main() {
    val x = 3
    around { println("body") }
    twice { println("twice") }
    println(x)
}
