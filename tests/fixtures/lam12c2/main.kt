fun run0(f: () -> Unit) {
    f()
}

fun main() {
    run0 { println("hi") }
}
