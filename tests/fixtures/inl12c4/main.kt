inline fun twice(f: () -> Unit) {
    f()
    f()
}

fun main() {
    twice { println("hi") }
}
