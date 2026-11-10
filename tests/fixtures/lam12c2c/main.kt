fun run0(f: () -> Unit) {
    f()
}

fun later() {
    run0 { println("late") }
}

fun main() {
    run0 { }
    later()
}
