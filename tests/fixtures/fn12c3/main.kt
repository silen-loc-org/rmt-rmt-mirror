fun apply(n: Int, f: (Int) -> Int): Int {
    return f(n)
}

fun main() {
    println(apply(3) { it + 1 })
}
