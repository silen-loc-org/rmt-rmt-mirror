fun apply(n: Int, f: (Int) -> Int): Int {
    return f(n)
}

fun forward(n: Int, f: (Int) -> Int): Int {
    val r = apply(n, f)
    return f(r) + f(1)
}

fun run0(g: () -> Unit) {
    g()
}

fun main() {
    println(apply(2) { x -> x * x })
    println(forward(4) { it + 10 })
    run0 { println("done") }
}
