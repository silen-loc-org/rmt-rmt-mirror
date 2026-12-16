fun fail(msg: String): Nothing = throw IllegalStateException(msg)

fun <T> orFail(x: T?, msg: String): T = x ?: fail(msg)

fun main() {
    println(orFail("one", "no value"))
}
