class B(val s: String, val n: Int) {
    constructor(k: Int) : this(listOf(k, k + 1).map { "v$it" }.joinToString(","), k.also { })
}

fun main() {
    println(B(5).s + "|" + B(5).n)
}
