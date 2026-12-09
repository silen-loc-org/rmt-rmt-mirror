fun g(y: Int) { if (y > 5) { if (y < 3) println("no") else println("yes") } }

fun h(y: Int) {
    if (y < 3) println("no") else println("yes")
}

fun k(y: Int) {
    if (y < 3) { println("no") } else { println("yes") }
}

fun main() {
    g(9)
    h(1)
    k(4)
}
