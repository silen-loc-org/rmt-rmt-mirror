class B(val s: String, val n: Int) {
    constructor(k: Int) : this(listOf(k, k + 1).map { "v$it" }.joinToString(","), k.also { })
}

class T(val s: String, val n: Int) {
    constructor(k: Int) : this("x", k.also { })
}

fun main() {
    println(B(5).s + "|" + B(5).n)
    println(T(7).s + "|" + T(7).n)
}
