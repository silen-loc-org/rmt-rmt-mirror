fun main() {
    val lazyNull: String? by lazy { null }
    println(lazyNull ?: "null value")
    val n: Int? by lazy { null }
    println(n)
}
