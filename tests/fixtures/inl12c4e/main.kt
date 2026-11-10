inline fun twice(f: () -> Unit) {
    f()
    f()
}

fun run0(g: () -> Unit) {
    g()
}

fun main() {
    run0 { println("n") }
    twice { println("m") }
    run0 { println("k") }
}
