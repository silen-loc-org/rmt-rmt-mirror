fun fail(msg: String): Nothing = throw IllegalStateException(msg)

fun <T> orFail(x: T?, msg: String): T = x ?: fail(msg)

fun <T> orFailBlock(x: T?): T {
    val y = x ?: fail("block")
    return y
}

fun main() {
    println(orFail("one", "no value"))
    println(orFail(3, "unused"))
    println(orFailBlock("two"))
    println(runCatching { orFail<String>(null, "missing a") }.exceptionOrNull()?.message)
    println(runCatching { orFailBlock<Int>(null) }.exceptionOrNull()?.message)
}
