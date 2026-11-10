inline fun twice(f: () -> Unit) {
    f()
    f()
}

fun run0(g: () -> Unit) {
    g()
}

fun other() {
    twice { println("o") }
    twice { println("p") }
}

fun main() {
    twice { println("m") }
    run0 { println("n") }
    other()
}
