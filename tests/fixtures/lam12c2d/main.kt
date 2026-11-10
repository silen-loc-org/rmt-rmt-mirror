fun run0(f: () -> Unit) {
    f()
}

fun twice(n: Int, f: () -> Unit) {
    run0(f)
    println(n)
}

fun main() {
    twice(3) { println("go") }
}
