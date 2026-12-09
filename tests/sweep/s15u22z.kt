fun h(): Result<Int> = Result.failure(IllegalStateException("h"))

fun main() {
    val a = runCatching { "x".toInt() }.exceptionOrNull()
    println(a?.message)
    val b = runCatching { 5 }.exceptionOrNull()
    println(b)
    val c = runCatching { 5 }
    println(c.exceptionOrNull())
    println(runCatching { "7".toInt() }.exceptionOrNull())
    println(runCatching { h() }.exceptionOrNull())
    val e = h().exceptionOrNull()
    println(e?.message)
    println(run { h() }.isSuccess)
}
