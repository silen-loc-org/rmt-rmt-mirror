// vararg, default and named arguments, and spread of arrays and lists.
fun join(vararg parts: Int, sep: String = ","): String = parts.joinToString(sep)

fun describe(name: String, age: Int = 0, tags: List<String> = emptyList(), vararg extra: String): String =
    "$name/$age/${tags.size}/${extra.size}"

fun clampAll(lo: Int = 0, hi: Int = 10, vararg xs: Int): List<Int> = xs.map { it.coerceIn(lo, hi) }

class Config(
    val host: String = "localhost",
    val port: Int = 8080,
    val secure: Boolean = false,
) {
    override fun toString(): String = "$host:$port secure=$secure"
}

fun main() {
    println(join(1, 2, 3))
    println(join(sep = "; "))
    println(join(4, 5, sep = "|"))
    val arr = intArrayOf(7, 8, 9)
    println(join(*arr))
    println(join(0, *arr, 10, sep = "-"))
    println(describe("ann"))
    println(describe("bob", 42, listOf("a", "b")))
    println(describe("cy", tags = listOf("x"), extra = arrayOf("p", "q", "r")))
    println(describe(age = 3, name = "dee"))
    println(clampAll(xs = intArrayOf(-5, 3, 99).toList().toIntArray()))
    println(clampAll(1, 5, 0, 2, 9))
    println(clampAll(hi = 4))
    println(Config())
    println(Config(port = 443, secure = true))
    println(Config("example.org"))
    val list = listOf(1, 2)
    println(clampAll(0, 100, *list.toIntArray(), 500))
    println(join())
}
