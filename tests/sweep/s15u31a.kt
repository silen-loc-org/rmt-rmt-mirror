fun main() {
    val k = 3
    fun f(n: Int): Int = if (n < 2) n + k else f(n - 1) + f(n - 2)
    println(f(12))
}
