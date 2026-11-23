fun a(c: Boolean) {
    println(if (c) "x" else "y")
}

fun b(c: Boolean) {
    println(if (c) 1 else 2)
}

fun d(c: Boolean, s: String) {
}

fun main() {
    a(true)
    b(false)
    d(true, "q")
}
